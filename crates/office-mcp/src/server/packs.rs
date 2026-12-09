use super::{Request, Server, failure, problem, store_error};
use crate::{read, workspace::Workspace};
use office_core::{
    Document, Extra, Sheet,
    operations::{self, Problem},
    pack::{self, Bindings, Registered, Registry},
    snapshot::{self, OperationRecord, Receipt, TemplateCreation, digest},
};
use serde_json::{Value, json};
use std::path::Path;

type Result<T> = std::result::Result<T, Value>;
pub(crate) fn pack_error(e: pack::Error) -> Value {
    problem(Problem::invalid(&e.path, e.reason))
}
pub(super) fn template_selector(id: &str) -> bool {
    id.strip_prefix("pack:")
        .and_then(|s| s.split_once('/'))
        .is_some_and(|(id, key)| id.parse::<office_core::Id>().is_ok() && !key.contains(['.', '/']))
}
pub(crate) fn registered<'a>(root: &Path, id: &'a str) -> Result<(Registered, &'a str)> {
    let (pack, key) = id
        .strip_prefix("pack:")
        .and_then(|s| s.split_once('/'))
        .ok_or_else(|| problem(Problem::invalid("/template_id", "様式 ID が不正です。")))?;
    let r = Registry::new(root).get(pack).map_err(pack_error)?;
    r.pack.template(key).map_err(pack_error)?;
    Ok((r, key))
}

// Master records are ordinary, explicitly selected workspace table rows.
// Only the public string columns are copied into the document being created.
fn master(ws: &Workspace, selection: Option<&Value>, properties: &[&str]) -> Result<Extra> {
    let Some(selection) = selection else {
        return Ok(Extra::new());
    };
    let path = ws.identify(selection).map_err(problem)?;
    let invalid = || {
        problem(Problem::invalid(
            "/masters",
            "選択したマスタの表・行を読み取れません。",
        ))
    };
    let Document::Sheet(book) = crate::workspace::read(&path).ok_or_else(invalid)? else {
        return Err(invalid());
    };
    if selection["document_id"]
        .as_str()
        .is_some_and(|id| id != book.id.to_string())
    {
        return Err(invalid());
    }
    let Sheet::Table(table) =
        operations::find_sheet(&book, selection["sheet"].as_str().unwrap()).map_err(problem)?
    else {
        return Err(invalid());
    };
    let row = table
        .rows
        .iter()
        .find(|r| selection["row_id"] == r.id.to_string())
        .ok_or_else(invalid)?;
    let mut out = Extra::new();
    let mut evaluator = operations::Evaluator::new(&book);
    for &prop in properties {
        if table.columns.iter().any(|c| c.name == prop) {
            let column = operations::column(table, prop).map_err(problem)?;
            let value = evaluator.table_cell(table, row, column).map_err(problem)?;
            if !value.is_null() {
                out.insert(prop.into(), value);
            }
        }
    }
    Ok(out)
}
impl Server {
    pub(super) fn pack_templates(&self, args: &Value) -> Result<Value> {
        let root = self
            .workspace
            .path(args["path"].as_str().unwrap_or("."))
            .map_err(problem)?;
        if root != self.workspace.root {
            return Err(problem(Problem::invalid(
                "/path",
                "登録先はワークスペースのルートです。",
            )));
        }
        let packs = Registry::new(&root).list().map_err(pack_error)?;
        let stamp = digest(json!(packs).to_string().as_bytes());
        let (entries, cursor) =
            read::page(packs, args, &format!("templates:{stamp}")).map_err(problem)?;
        Ok(json!({"ok":true,"entries":entries,"next_cursor":cursor}))
    }

    pub(super) fn registered_form(&self, name: &str, args: &Value) -> Result<Value> {
        let id = args["template_id"].as_str().unwrap();
        let root = &self.workspace.root;
        let key = args["idempotency_key"].as_str();
        let fingerprint = digest(json!([self.actor.id, name, args]).to_string().as_bytes());
        let session = if name == "generate_from_template" {
            let session = TemplateCreation::open(root, id).map_err(store_error)?;
            if let Some((before, reply)) = session
                .replay(&self.actor.id, key.unwrap())
                .map_err(store_error)?
            {
                if before != fingerprint {
                    return Err(problem(Problem::invalid(
                        "/idempotency_key",
                        "再送キーの引数が異なります。",
                    )));
                }
                return Ok(reply);
            }
            Some(session)
        } else {
            None
        };
        let (r, form) = registered(root, id)?;
        if session.is_some() && args["base_revision"].as_u64() != Some(r.revision) {
            return Err(failure(
                "revision_conflict",
                "登録済みの様式を再取得してください。",
                json!({"current_revision":r.revision}),
            ));
        }
        let data = &args["data"];
        let number = if r
            .pack
            .template(form)
            .map_err(pack_error)?
            .needs_number(data)
        {
            Some(
                match &session {
                    Some(s) => s.next_number(),
                    None => TemplateCreation::preview_number(root),
                }
                .map_err(store_error)?,
            )
        } else {
            None
        };
        let masters = &args["masters"];
        let bindings = Bindings {
            company: master(
                &self.workspace,
                masters.get("company"),
                &["name", "representative_name"],
            )?,
            partner: master(&self.workspace, masters.get("partner"), &["name"])?,
            document_number: number.map(|n| n.to_string()),
            ..Default::default()
        };
        let (doc, resolved) = r
            .pack
            .generate(
                form,
                data.clone(),
                args["title"].as_str().unwrap_or("入力検証"),
                &self.actor.id,
                &bindings,
            )
            .map_err(pack_error)?;
        let Some(session) = session else {
            return Ok(
                json!({"ok":true,"fields":resolved.fields,"issues":[],"warnings":resolved.warnings}),
            );
        };
        let hash =
            snapshot::saved_content_hash(&doc.bytes, doc.format).map_err(|e| problem(e.into()))?;
        let origin = json!({"template_id":id,"pack_id":r.pack.id(),"version":r.pack.version(),"revision":r.revision});
        let reply = json!({"ok":true,"path":format!("{}.{}",doc.id,doc.format.name()),"document_id":doc.id,"content_hash":hash,
            "revision":1,"template_id":id,"pack_origin":origin,"warnings":resolved.warnings,"document_number":number});
        let req = Request {
            actor: &self.actor.id,
            name,
            args,
            fingerprint: fingerprint.clone(),
        };
        let mut audit = req.audit_entry(None, "applied", false);
        audit["document_id"] = json!(doc.id);
        audit["before_revision"] = json!(0);
        audit["after_revision"] = json!(1);
        audit["after_content_hash"] = json!(hash);
        let form_data = json!({"document_id":doc.id,"origin":origin,"contract":r.pack.template(form).map_err(pack_error)?.submission_data(&resolved).map_err(pack_error)?});
        audit["pack_origin"] = origin;
        let receipt = Receipt {
            actor: self.actor.id.clone(),
            key: key.unwrap().into(),
            fingerprint,
            result: reply.clone(),
        };
        session
            .create(
                &doc,
                number,
                form_data,
                OperationRecord {
                    audit: Some(audit),
                    receipt: Some(receipt),
                    ..Default::default()
                },
            )
            .map_err(store_error)?;
        Ok(reply)
    }
}

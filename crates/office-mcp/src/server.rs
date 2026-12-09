use crate::{
    actor::{Actor, DocumentAccess},
    plugins::{self, InstalledTool, Plugins},
    read,
    registry::TOOLS,
    workflow,
    workspace::Workspace,
};
use office_core::{
    operations::{self, Problem},
    snapshot::{self, OperationRecord, Receipt, Snapshot, digest},
};
use serde_json::{Map, Value, json};
use std::borrow::Cow;
use std::{path::Path, time::SystemTime};
use uuid::Uuid;

pub(crate) mod packs;
#[cfg(test)]
mod tests;

pub struct Server {
    workspace: Workspace,
    actor: Actor,
}
pub(super) fn failure(code: &str, message: impl ToString, details: Value) -> Value {
    json!({"ok":false,"error":{"code":code,"message":message.to_string(),
        "retryable":matches!(code,"revision_conflict"|"confirmation_required"|"pdf_generation_failed"),"details":details}})
}
pub(super) fn problem(p: Problem) -> Value {
    failure(
        p.code,
        &p.message,
        json!({"issues":[{"code":p.kind.unwrap_or(p.code),"location":p.location,"reason":p.message}]}),
    )
}
pub(super) fn store_error(e: snapshot::Error) -> Value {
    match e {
        snapshot::Error::ReadOnly => failure("permission_denied", e, json!({})),
        snapshot::Error::Conflict { current_revision } => failure(
            "revision_conflict",
            e,
            json!({"current_revision":current_revision,"summary":"保存直前にファイルが更新されました。"}),
        ),
        snapshot::Error::Invalid(e) => failure(
            "validation_failed",
            &e,
            json!({"issues":[{
                "location":e.location,"line":e.line,"column":e.column,"reason":e.message
            }]}),
        ),
        snapshot::Error::Other(message) => problem(Problem::invalid("/path", message)),
    }
}
pub(super) fn success(s: &Snapshot, extra: Value) -> Value {
    let mut result = json!({"ok":true,"document_id":s.document.id(),"revision":s.revision,"content_hash":s.content_hash});
    if let Some(v) = extra.as_object() {
        result.as_object_mut().unwrap().extend(v.clone());
    }
    result
}
struct Request<'a> {
    actor: &'a str,
    name: &'a str,
    args: &'a Value,
    fingerprint: String,
}
impl Request<'_> {
    fn audit(&self, s: &Snapshot, status: &str, after: u64, hash: &str, confirmed: bool) -> Value {
        self.audit_entry(Some((s, after, hash)), status, confirmed)
    }
    fn audit_entry(
        &self,
        state: Option<(&Snapshot, u64, &str)>,
        status: &str,
        confirmed: bool,
    ) -> Value {
        let fields = self.args.as_object().map_or(0, Map::len);
        let count = ["rows", "updates", "row_ids"]
            .iter()
            .find_map(|k| self.args[k].as_array().map(Vec::len));
        let time: chrono::DateTime<chrono::Utc> = SystemTime::now().into();
        let mut arguments = json!({"field_count":fields,"count":count,"sha256":self.fingerprint});
        if self.name == "generate_from_template" {
            arguments["field_count"] =
                json!(self.args["data"]["fields"].as_object().map_or(0, Map::len));
            arguments["row_count"] = json!(
                self.args["data"]["tables"]
                    .as_object()
                    .into_iter()
                    .flat_map(Map::values)
                    .filter_map(|t| t["rows"].as_array())
                    .map(Vec::len)
                    .sum::<usize>()
            );
        }
        json!({"timestamp":time.to_rfc3339(),"actor":{"kind":crate::actor::kind(self.actor),"id":self.actor},"tool":self.name,
            "document_id":state.map(|(s,_,_)|s.document.id()),"status":status,
            "before_revision":state.map(|(s,_,_)|s.revision),"after_revision":state.map(|(_,after,_)|after),
            "before_content_hash":state.map(|(s,_,_)|&s.content_hash),"after_content_hash":state.map(|(_,_,hash)|hash),"arguments":arguments,
            "confirmed":confirmed,"confirmed_by":confirmed.then_some(self.actor)})
    }
}

impl Server {
    pub fn new(path: &Path) -> std::io::Result<Self> {
        let workspace = Workspace::new(path)?;
        let actor = Actor::connect(&workspace.root)?;
        // Establish snapshot one for existing documents before serving calls.
        // Read-only directories remain available for queries.
        if actor.document_access == DocumentAccess::Edit {
            for file in workspace.startup_files()? {
                let _ = Snapshot::open(&file, true);
            }
        }
        if let Err(e) = workflow::recover(&workspace) {
            eprintln!("確定処理の復旧: {}", e["error"]["message"]);
        }
        plugins::load_bundled(&workspace.root, &actor);
        Ok(Self { workspace, actor })
    }
    pub fn plugins(&self) -> Result<Plugins, Value> {
        plugins::published(&self.workspace.root)
    }
    pub fn manage_plugins(&self, method: &str, args: Value) -> Value {
        plugins::manage(&self.workspace.root, &self.actor, method, args).unwrap_or_else(|e| e)
    }
    fn document_access(&self, read_only: bool) -> Result<(), Value> {
        if self.actor.document_access == DocumentAccess::None
            || (!read_only && self.actor.document_access != DocumentAccess::Edit)
        {
            return Err(workflow::denied(
                "この接続には指定した文書操作の権限がありません。",
            ));
        }
        Ok(())
    }
    fn document_snapshot(&self, selector: &Value, read_only: bool) -> Result<Snapshot, Value> {
        let path = self.workspace.identify(selector).map_err(problem)?;
        let s = if read_only {
            Snapshot::observe(&path)
        } else {
            Snapshot::open(&path, true)
        }
        .map_err(store_error)?;
        if let Some(id) = selector["document_id"].as_str()
            && !s.document.id().to_string().eq_ignore_ascii_case(id)
        {
            return Err(problem(Problem::missing("/document_id", id)));
        }
        Ok(s)
    }
    fn call_plugin(&self, tool: &InstalledTool, name: &str, args: &Value) -> Value {
        let req = Request {
            actor: &self.actor.id,
            name,
            args,
            fingerprint: digest(args.to_string().as_bytes()),
        };
        let (result, mut entry) = if tool.definition_only() {
            let entry = req.audit_entry(None, "unsupported", false);
            (
                failure(
                    "unsupported",
                    "定義のみ公開しているツールです。",
                    json!({"plugin_id":tool.plugin_id,"tool":name,"implemented":false}),
                ),
                entry,
            )
        } else {
            let snapshot = tool
                .validate_input(args)
                .and_then(|()| self.document_access(true))
                .and_then(|()| self.document_snapshot(args, true));
            match snapshot {
                Ok(s) => {
                    let result = tool.run(&s).unwrap_or_else(|e| e);
                    let status = result["error"]["code"].as_str().unwrap_or("success");
                    let entry = req.audit(&s, status, s.revision, &s.content_hash, false);
                    (result, entry)
                }
                Err(error) => {
                    let status = error["error"]["code"]
                        .as_str()
                        .unwrap_or("validation_failed");
                    let entry = req.audit_entry(None, status, false);
                    (error, entry)
                }
            }
        }; // Release the document lock before locking the workspace audit.
        let plugin_actor = format!("plugin:{}", tool.plugin_id);
        entry["plugin_actor"] = json!(plugin_actor);
        entry["ok"] = result["ok"].clone();
        if let Err(e) = snapshot::audit_workspace(&self.workspace.root, &plugin_actor, &entry) {
            let error = store_error(e);
            // The call fails closed. Keep an audit record on stderr even if
            // the workspace store has become read-only or unavailable.
            entry["ok"] = json!(false);
            entry["status"] = error["error"]["code"].clone();
            eprintln!(
                "{}",
                json!({"event":"plugin_audit_unavailable","entry":entry,"message":error["error"]["message"]})
            );
            return error;
        }
        result
    }
    fn audit_rejected_document(
        &self,
        name: &str,
        args: &Value,
        selector: &Value,
        error: Value,
    ) -> Value {
        if let Ok(path) = self.workspace.identify(selector)
            && let Ok(s) = Snapshot::open(&path, true)
        {
            let req = Request {
                actor: &self.actor.id,
                name,
                args,
                fingerprint: digest(args.to_string().as_bytes()),
            };
            let status = error["error"]["code"]
                .as_str()
                .unwrap_or("validation_failed");
            if let Err(e) = s.audit(&req.audit(&s, status, s.revision, &s.content_hash, false)) {
                return store_error(e);
            }
        }
        error
    }
    pub fn call(&self, name: &str, args: Value) -> Value {
        let Some(entry) = TOOLS.get(name) else {
            if name.starts_with("plugin.") {
                match self.plugins() {
                    Ok(plugins) => {
                        if let Some(tool) = plugins.tools.get(name) {
                            return self.call_plugin(tool, name, &args);
                        }
                    }
                    Err(e) => return e,
                }
            }
            return problem(Problem::unsupported("未対応ツールです。"));
        };
        let selector = if name == "generate_from_template" {
            let template = args["template_id"].as_str().unwrap_or("");
            Cow::Owned(if template.parse::<office_core::Id>().is_ok() {
                json!({"document_id":template})
            } else {
                json!({"path":template})
            })
        } else {
            Cow::Borrowed(&args)
        };
        if let Err(e) = entry.validator.validate(&args) {
            let result = problem(Problem::invalid(
                &format!("/{}", e.instance_path.as_str().trim_start_matches('/')),
                e.to_string(),
            ));
            if (name.starts_with("signing_")
                || (name == "workflow_start" && args["workflow"] == "signing"))
                && entry.access != "read"
            {
                return crate::signing::audit_error(
                    &self.workspace,
                    &self.actor,
                    name,
                    &args,
                    "validation_failed",
                )
                .map_or_else(|e| e, |()| result);
            }
            // A routed write with an identifiable document is auditable even if
            // schema validation fails. Only digests and counts are stored.
            if name.starts_with("workflow_") && entry.access != "read" {
                match workflow::audit_error(
                    &self.workspace,
                    &self.actor,
                    name,
                    &args,
                    "validation_failed",
                ) {
                    Ok(true) => return result,
                    Err(e) => return e,
                    Ok(false) => {}
                }
            }
            if entry.access != "read" {
                return self.audit_rejected_document(name, &args, &selector, result);
            }
            return result;
        }
        if name == "office_get_capabilities" {
            let mut v = read::capabilities();
            v["actor"] = json!({"id":self.actor.id,"kind":crate::actor::kind(&self.actor.id)});
            match self.plugins() {
                Ok(plugins) => {
                    if !plugins.installed.is_empty() {
                        v["plugins"] = json!(plugins.installed);
                    }
                    if crate::actor::human_id(&self.actor.id) && !plugins.quarantined.is_empty() {
                        v["plugins_quarantined"] = json!(plugins.quarantined);
                    }
                }
                Err(e) => return e,
            }
            return v;
        }
        if name.starts_with("signing_")
            || (name == "workflow_start" && args["workflow"] == "signing")
        {
            let reply = if name == "workflow_start" {
                crate::signing::prepare(&self.workspace, &self.actor, name, &args)
            } else {
                crate::signing::call(&self.workspace, &self.actor, name, &args)
            };
            return match reply {
                Err(e) if entry.access != "read" => crate::signing::audit_error(
                    &self.workspace,
                    &self.actor,
                    name,
                    &args,
                    e["error"]["code"].as_str().unwrap_or("validation_failed"),
                )
                .map_or_else(|err| err, |()| e),
                other => other.unwrap_or_else(|e| e),
            };
        }
        if name.starts_with("workflow_") {
            return match workflow::call(&self.workspace, &self.actor, name, &args) {
                Ok(reply) => reply,
                Err(e) if name == "workflow_start" && args.get("workflow_id").is_none() => {
                    self.audit_rejected_document(name, &args, &selector, e)
                }
                Err(e) => e,
            };
        }
        let read_only = entry.access == "read";
        if let Err(error) = self.document_access(read_only) {
            return error;
        }
        if matches!(name, "generate_from_template" | "validate_form")
            && args["template_id"]
                .as_str()
                .is_some_and(packs::template_selector)
        {
            return self.registered_form(name, &args).unwrap_or_else(|e| e);
        }
        if args.get("masters").is_some() {
            return problem(Problem::invalid(
                "/masters",
                "マスタは登録済み様式の生成で指定してください。",
            ));
        }
        if name == "file_list" {
            if args["kind"] == "templates" {
                return self.pack_templates(&args).unwrap_or_else(|e| e);
            }
            return read::files(&self.workspace, &args).unwrap_or_else(problem);
        }
        let mut s = match self.document_snapshot(&selector, read_only) {
            Ok(s) => s,
            Err(e) => return e,
        };
        if read_only {
            return read::document(name, &s, &args)
                .map(|v| success(&s, v))
                .unwrap_or_else(problem);
        }
        let mut fields = args.as_object().unwrap().clone();
        fields.remove("confirmation_token");
        let fingerprint = digest(
            json!([self.actor.id, name, s.document.id(), fields])
                .to_string()
                .as_bytes(),
        );
        let req = Request {
            actor: &self.actor.id,
            name,
            args: &args,
            fingerprint,
        };
        let result = self.mutate(&mut s, &req, fields, entry.access == "confirm");
        match result {
            Ok(v) => v,
            Err(v) => {
                let status = v["error"]["code"].as_str().unwrap_or("validation_failed");
                if let Err(e) = s.audit(&req.audit(&s, status, s.revision, &s.content_hash, false))
                {
                    return store_error(e);
                }
                v
            }
        }
    }
    fn mutate(
        &self,
        s: &mut Snapshot,
        req: &Request<'_>,
        mut fields: Map<String, Value>,
        destructive: bool,
    ) -> Result<Value, Value> {
        let args = req.args;
        let key = args["idempotency_key"].as_str();
        if let Some(key) = key
            && let Some((fp, first)) = s.replay(&self.actor.id, key).map_err(store_error)?
        {
            if fp != req.fingerprint {
                return Err(problem(Problem::invalid(
                    "/idempotency_key",
                    "このキーは別の引数ですでに使われています。",
                )));
            }
            s.audit(&req.audit(s, "replayed", s.revision, &s.content_hash, false))
                .map_err(store_error)?;
            return Ok(first);
        }
        let token = args["confirmation_token"].as_str();
        let now = chrono::DateTime::<chrono::Utc>::from(SystemTime::now()).timestamp_millis();
        // The request fingerprint binds the caller, tool, document selector,
        // base revision, optional replay key, and all operation arguments.
        if let Some(token) = token
            && !s
                .matches_confirmation(&req.fingerprint, token, now)
                .map_err(store_error)?
        {
            return Err(failure(
                "confirmation_mismatch",
                "確認トークンが期限切れか引数が一致しません。",
                json!({}),
            ));
        }
        if args["base_revision"].as_u64() != Some(s.revision) {
            return Err(failure(
                "revision_conflict",
                "文書を再取得してから変更してください。",
                json!({
                "current_revision":s.revision,"current_content_hash":s.content_hash,"summary":"保存済みスナップショットが更新されています。"}),
            ));
        }
        if req.name == "generate_from_template" {
            return self.generate(s, req);
        }
        for k in ["base_revision", "idempotency_key", "document_id", "path"] {
            fields.remove(k);
        }
        fields.insert("operation".into(), json!(req.name));
        let change = serde_json::from_slice(&serde_json::to_vec(&fields).unwrap())
            .map_err(|e| problem(Problem::invalid("/arguments", e)))?;
        let prepared = operations::prepare(&s.bytes, &s.document, change).map_err(problem)?;
        if destructive && token.is_none() {
            let (token, expires) = s
                .issue_confirmation(&req.fingerprint, &Uuid::new_v4().to_string(), now)
                .map_err(store_error)?;
            let count = args["row_ids"].as_array().map_or(1, Vec::len);
            let summary = format!(
                "{} の対象 {count} 件を削除し、復旧用の保管領域に残します。",
                s.document.meta().title
            );
            let mut v = failure(
                "confirmation_required",
                &summary,
                json!({"current_revision":s.revision}),
            );
            v.as_object_mut().unwrap().extend(json!({"status":"confirmation_required","document_id":s.document.id(),
                "revision":s.revision,"content_hash":s.content_hash,"confirmation_token":token,"expires_in":(expires - now + 999) / 1000,
                "summary":summary,"diff":prepared.removed}).as_object().unwrap().clone());
            return Err(v);
        }
        let changed = prepared.bytes.as_deref().filter(|b| *b != s.bytes);
        let rev = s.revision + u64::from(changed.is_some());
        let hash = changed
            .map(|b| snapshot::saved_content_hash(b, s.document.format()))
            .transpose()
            .map_err(|e| problem(e.into()))?
            .unwrap_or_else(|| s.content_hash.clone());
        let mut result = success(s, prepared.result);
        result["revision"] = json!(rev);
        result["content_hash"] = json!(hash);
        let audit = req.audit(s, "applied", rev, &hash, token.is_some());
        let receipt = key.map(|k| Receipt {
            actor: self.actor.id.clone(),
            key: k.into(),
            fingerprint: req.fingerprint.clone(),
            result: result.clone(),
        });
        s.commit(
            changed,
            OperationRecord {
                audit: Some(audit),
                receipt,
                trash: prepared.removed,
                confirmed_request: token.map(|_| req.fingerprint.clone()),
            },
        )
        .map_err(store_error)?;
        Ok(result)
    }
    fn generate(&self, s: &mut Snapshot, req: &Request<'_>) -> Result<Value, Value> {
        let key = req.args["idempotency_key"].as_str().ok_or_else(|| {
            problem(Problem::invalid(
                "/idempotency_key",
                "生成には再送キーが必要です。",
            ))
        })?;
        let generated = office_core::forms::generate_from_template(
            &s.bytes,
            &s.document,
            req.args["data"].clone(),
            req.args["title"].as_str().unwrap(),
            &self.actor.id,
        )
        .map_err(problem)?;
        let filename = format!("{}.{}", generated.id, generated.format.name());
        let path = s.path().with_file_name(filename);
        let relative = path
            .strip_prefix(&self.workspace.root)
            .expect("workspace template");
        let hash = snapshot::saved_content_hash(&generated.bytes, generated.format)
            .map_err(|e| problem(e.into()))?;
        let result = json!({"ok":true,"document_id":generated.id,"revision":1,"content_hash":hash,"path":relative,"template_id":s.document.id()});
        let mut audit = req.audit(s, "applied", 1, &hash, false);
        audit["template_id"] = json!(s.document.id());
        audit["template_revision"] = json!(s.revision);
        audit["document_id"] = json!(generated.id);
        audit["before_revision"] = json!(0);
        audit["before_content_hash"] = Value::Null;
        let receipt = Receipt {
            actor: self.actor.id.clone(),
            key: key.into(),
            fingerprint: req.fingerprint.clone(),
            result: result.clone(),
        };
        s.create_sibling(
            generated.id,
            generated.format,
            &generated.bytes,
            OperationRecord {
                audit: Some(audit),
                receipt: Some(receipt),
                ..Default::default()
            },
        )
        .map_err(store_error)?;
        Ok(result)
    }
}

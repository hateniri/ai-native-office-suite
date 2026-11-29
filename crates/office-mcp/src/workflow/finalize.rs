//! The final vote and the PDF action have separate durable checkpoints. Always
//! reopen the source between them, including after a crash or an MCP retry.
use super::{
    Result, composite, conflict, expire, invalid, now, open_source, response,
    state::{Events, Graph, NOTIFY, PDF, State, Status, VERIFY},
    store::{self, Location, db_error},
};
use crate::{
    server::{failure, problem, store_error},
    workspace::Workspace,
};
use office_core::{
    Document, Id, Sheet, forms,
    snapshot::{self, Snapshot, digest},
};
use rusqlite::{TransactionBehavior, params};
use serde_json::{Value, json};
use std::{
    fs,
    io::{self, Read, Write},
};

const SERVICE: &str = "service:workflow";

pub(super) fn validate(document: &Document, requested: Option<&str>) -> Result<Option<String>> {
    // Reader diagnostics such as NFC normalization do not invalidate the canonical document.
    let structural: Vec<_> = office_core::validate(document)
        .into_iter()
        .filter(|i| !document.warnings().contains(i))
        .map(|i| json!({"code":i.code,"location":i.location,"message":i.message}))
        .collect();
    if !structural.is_empty() {
        return Err(failure(
            "validation_failed",
            "原稿の構造を修正してください。",
            json!({"issues":structural}),
        ));
    }
    let invoice = matches!(document, Document::Sheet(b) if
        b.sheets.iter().any(|s| matches!(s, Sheet::Layout(l) if l.name == "請求書"))
        || b.named_ranges.iter().any(|r| matches!(r.name.as_str(), "登録番号" | "請求合計")));
    let rule = requested.or(invoice.then_some("invoice-jp"));
    if let Some(rule) = rule {
        let report = forms::validate_form(document, rule).map_err(problem)?;
        if !report.issues.is_empty() {
            return Err(failure(
                "validation_failed",
                "帳票を修正してから確定してください。",
                json!({"rule_set":rule, "issues":report.issues}),
            ));
        }
    }
    Ok(rule.map(str::to_owned))
}

pub(super) fn restart_review(
    st: &mut State,
    snap: &Snapshot,
    submitted: bool,
    ev: &mut Events<'_>,
) -> Option<Value> {
    let mut error = None;
    if st.graph_id.finalizes() {
        match validate(&snap.document, st.payload.rule_set.as_deref()) {
            Ok(rule) => st.payload.rule_set = rule,
            Err(e) => error = Some(e),
        }
    }
    st.restart_review(
        snap.revision,
        &snap.content_hash,
        submitted,
        error.is_none(),
        ev,
    );
    if st.graph_id == Graph::ApprovalToSigning
        && let Some(reply) = &error
    {
        st.error = Some(reply["error"].clone());
        st.stop_reason("validation_failed", ev.actor, reply["error"].clone());
    }
    error
}

fn existing_output(path: &std::path::Path, hash: &str) -> Result<bool> {
    let meta = match fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(db_error(e)),
    };
    if !meta.is_file() {
        return Err(invalid(
            "/result/path",
            "確定先が通常ファイルではありません。",
        ));
    }
    let mut options = fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(rustix::fs::OFlags::NOFOLLOW.bits() as i32);
    }
    let mut bytes = Vec::new();
    options
        .open(path)
        .and_then(|mut f| f.read_to_end(&mut bytes))
        .map_err(db_error)?;
    if format!("sha256:{}", digest(&bytes)) != hash {
        return Err(invalid(
            "/result/pdf_hash",
            "確定先にハッシュが異なるファイルがあります。",
        ));
    }
    Ok(true)
}

/// The BLOB is the immutable original. Publish a no-clobber, byte-identical file
/// next to the source, including when the process died just after the SQL commit.
pub(super) fn publish(loc: &Location) -> Result<()> {
    let db = store::open(&loc.db, false)?;
    let (id, hash, published): (String, String, bool) = db
        .query_row(
            "SELECT finalized_id,pdf_hash,published FROM finalized_pdfs WHERE workflow_id=?1",
            [loc.id.to_string()],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .map_err(db_error)?;
    let id = id.parse::<Id>().map_err(db_error)?;
    let path = loc.source.with_file_name(format!("{id}.pdf"));
    if !existing_output(&path, &hash)? {
        let bytes: Vec<u8> = db
            .query_row(
                "SELECT bytes FROM finalized_pdfs WHERE workflow_id=?1",
                [loc.id.to_string()],
                |r| r.get(0),
            )
            .map_err(db_error)?;
        if format!("sha256:{}", digest(&bytes)) != hash {
            return Err(invalid(
                "/result/pdf_hash",
                "保存済み PDF のハッシュが一致しません。",
            ));
        }
        let directory = loc.db.parent().expect("workspace directory");
        let mut file = tempfile::NamedTempFile::new_in(directory).map_err(db_error)?;
        file.write_all(&bytes).map_err(db_error)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            file.as_file()
                .set_permissions(fs::Permissions::from_mode(0o400))
                .map_err(db_error)?;
        }
        file.as_file().sync_all().map_err(db_error)?;
        match file.persist_noclobber(&path) {
            Ok(_) => {}
            Err(e)
                if e.error.kind() == io::ErrorKind::AlreadyExists
                    && existing_output(&path, &hash)? => {}
            Err(e) => return Err(db_error(e)),
        }
        #[cfg(unix)]
        fs::File::open(directory)
            .and_then(|d| d.sync_all())
            .map_err(db_error)?;
    }
    if !published {
        store::open(&loc.db, true)?
            .execute(
                "UPDATE finalized_pdfs SET published=1 WHERE workflow_id=?1",
                [loc.id.to_string()],
            )
            .map_err(db_error)?;
    }
    Ok(())
}

pub(super) fn advance(ws: &Workspace, loc: &Location, round: Option<u64>) -> Result<Value> {
    let result = run(ws, loc, round);
    if let Err(error) = &result {
        composite::record_retry(loc, round, error)?;
    }
    result
}
fn run(ws: &Workspace, loc: &Location, round: Option<u64>) -> Result<Value> {
    // On a change during rendering the action rolls back. A fresh transaction
    // can then persist the new review round or the deadline event.
    for _ in 0..2 {
        if let Some(reply) = attempt(ws, loc, round)? {
            if reply["graph_id"] == "approval_to_signing" {
                if reply["result"]["finalized_id"].is_string() {
                    publish(loc)?;
                    if reply["current_stage"] == "finalize" && reply["status"] == "running" {
                        if let Some(parent) = composite::handoff(ws, loc)? {
                            return Ok(parent);
                        }
                        continue;
                    }
                }
            } else if reply["status"] == "completed" {
                publish(loc)?;
            }
            return Ok(reply);
        }
    }
    Err(failure(
        "revision_conflict",
        "保存中に原稿が更新されました。",
        json!({"workflow_id":loc.id}),
    ))
}

fn attempt(ws: &Workspace, loc: &Location, round: Option<u64>) -> Result<Option<Value>> {
    let prior = store::load(&store::open(&loc.db, false)?, loc.id)?;
    if prior.status != Status::Running || composite::has_pdf(&prior) {
        return settled(&prior, round).map(Some);
    }
    let source = open_source(ws, loc, prior.document_id)?;
    let mut db = store::open(&loc.db, true)?;
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(db_error)?;
    let mut st = store::load(&tx, loc.id)?;
    let at = now();
    expire(&tx, &loc.source, &mut st, at)?;
    if st.status != Status::Running
        || composite::has_pdf(&st)
        || round.is_some_and(|r| r != st.payload.round)
    {
        tx.commit().map_err(db_error)?;
        return settled(&st, round).map(Some);
    }
    let approver = st
        .approved_by()
        .filter(|_| st.graph_id.finalizes() && st.steps[st.current_step].spec.step_id == VERIFY)
        .ok_or_else(|| {
            invalid(
                "/approved_hash",
                "確定に必要な人間の承認が成立していません。",
            )
        })?
        .to_owned();
    let mut ev = Events::new(SERVICE, at);
    st.begin_node(VERIFY, &mut ev);
    let snap = match source {
        Ok(s) => s,
        Err((code, message)) => {
            st.error = Some(json!({"code":code,"message":message,"retryable":false}));
            st.finish(
                Status::Failed,
                "failed",
                json!({"outcome":"failed"}),
                &mut ev,
            );
            store::save(&tx, &loc.source, &mut st, ev, VERIFY, false)?;
            tx.commit().map_err(db_error)?;
            return Err(failure(
                code,
                message,
                json!({"workflow_id":loc.id,"status":"failed"}),
            ));
        }
    };
    if st.approved_hash.as_deref() != Some(&snap.content_hash)
        || st.payload.revision != snap.revision
    {
        ev.add(
            &st,
            "verify_hash_conflict",
            json!({"approved_hash":st.approved_hash, "current_content_hash":snap.content_hash}),
        );
        restart_review(&mut st, &snap, false, &mut ev);
        if let Some(pending) = &mut st.pending {
            pending.diff_summary = "承認後に変更あり。新しい版を確認してください。".into();
        }
        store::save(&tx, &loc.source, &mut st, ev, VERIFY, false)?;
        tx.commit().map_err(db_error)?;
        return Err(conflict(
            snap.revision,
            &snap.content_hash,
            json!(st.pending),
        ));
    }
    st.complete_node(VERIFY, json!({"approved_hash":snap.content_hash}), &mut ev);
    st.begin_node(PDF, &mut ev);
    let id = Id::generate().map_err(db_error)?;
    let when = at.to_rfc3339();
    let key = format!("{}:{PDF}", loc.id);
    let archive = office_pdf::render_archive(
        &snap.document,
        &office_pdf::ArchiveSource {
            revision: snap.revision,
            content_hash: &snap.content_hash,
            finalized_id: id,
            finalized_at: &when,
        },
    );
    let (pdf, pages) = match archive {
        Ok(archive) => archive,
        Err(e) => {
            let code = "pdf_generation_failed";
            ev.add(&st, "pdf_finalize_failed", json!({"code":code,"retryable":true,
                "idempotency_key":key,"confirmation_method":"workflow_approval","confirmed_by":approver}));
            // The failed attempt is auditable. Retry from verify_hash so a
            // repaired renderer cannot finalize a document that subsequently changed.
            let mut retry = store::load(&tx, loc.id)?;
            retry.error = Some(
                json!({"code":code,"message":"PDF/A を生成できません。実行環境を確認して再送してください。",
                "retryable":true,"details":{"step_id":PDF}}),
            );
            retry.stop_reason(code, SERVICE, json!({"step_id":PDF,"retryable":true}));
            store::save(&tx, &loc.source, &mut retry, ev, "workflow_finalize", false)?;
            tx.commit().map_err(db_error)?;
            return Err(failure(
                code,
                e,
                json!({"workflow_id":loc.id,"step_id":PDF}),
            ));
        }
    };
    let hash = format!("sha256:{}", digest(&pdf));
    let dest = loc.source.with_file_name(format!("{id}.pdf"));
    let path = dest.strip_prefix(&ws.root).map_err(db_error)?;
    let result = json!({"outcome":"finalized","finalized_id":id,"pdf_hash":hash,"finalized_at":when,
        "document_id":st.document_id,"revision":snap.revision,"content_hash":snap.content_hash,
        "path":path,"pages":pages});
    tx.execute("INSERT INTO finalized_pdfs(workflow_id,finalized_id,action_key,pdf_hash,bytes) VALUES(?1,?2,?3,?4,?5)",
        params![loc.id.to_string(),id.to_string(),key,hash,pdf]).map_err(db_error)?;
    st.complete_node(
        PDF,
        json!({"finalized_id":id,"pdf_hash":hash,"idempotency_key":key,
        "confirmation_method":"workflow_approval","confirmed_by":approver}),
        &mut ev,
    );
    st.begin_node(NOTIFY, &mut ev);
    st.complete_node(
        NOTIFY,
        json!({"finalized_id":id,"recipient":st.initiator}),
        &mut ev,
    );
    if st.graph_id == Graph::ApprovalToSigning {
        let mut receipt = result;
        receipt["approved_hash"] = json!(st.approved_hash);
        st.result = Some(receipt);
        st.error = None;
        st.stopped = None;
        ev.add(&st, "finalized", json!({"finalized_id":id,"pdf_hash":hash}));
    } else {
        st.finish(Status::Completed, "completed", result, &mut ev);
    }
    store::save(&tx, &loc.source, &mut st, ev, "workflow_finalize", false)?;
    match snap.ensure_current() {
        Ok(()) => {}
        Err(snapshot::Error::Conflict { .. }) => return Ok(None),
        Err(e) => return Err(store_error(e)),
    }
    if st.deadline.is_some_and(|deadline| deadline <= now()) {
        return Ok(None);
    }
    tx.commit().map_err(db_error)?;
    Ok(Some(response(&st, None)))
}

fn settled(st: &State, round: Option<u64>) -> Result<Value> {
    if round.is_some_and(|r| r != st.payload.round) {
        return Err(conflict(
            st.payload.revision,
            &st.payload.content_hash,
            json!(st.pending),
        ));
    }
    if st.graph_id == Graph::ApprovalToSigning
        && st.status == Status::Failed
        && let Some(error) = &st.error
    {
        return Err(json!({"ok":false,"error":error}));
    }
    if composite::has_pdf(st) || (st.graph_id == Graph::Finalize && st.status == Status::Completed)
    {
        return Ok(response(st, None));
    }
    if st.status == Status::Expired {
        return Err(failure(
            "validation_failed",
            "確定依頼の期限を過ぎています。",
            json!({"workflow_id":st.workflow_id,"status":"expired"}),
        ));
    }
    Err(invalid(
        "/workflow_id",
        "この依頼には実行待ちの確定処理がありません。",
    ))
}

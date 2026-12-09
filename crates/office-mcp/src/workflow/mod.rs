//! Local approval, finalization and composite graphs. Checkpoints and their event stream are independent of document contents.
pub(crate) mod composite;
mod finalize;
mod state;
pub(crate) mod store;
#[cfg(test)]
mod tests;

use crate::{
    actor::{Actor, human_id, kind},
    now, read,
    server::{failure, problem, store_error},
    workspace::Workspace,
};
use office_core::{
    Id,
    operations::Problem,
    snapshot::{self, Receipt, Snapshot, digest},
};
use rusqlite::{Connection, Transaction, TransactionBehavior, params};
use serde_json::{Value, json};
use state::{Decision, Events, Graph, State, Status, Time};
use std::path::Path;
use store::{Location, db_error};
use uuid::Uuid;

type Result<T> = std::result::Result<T, Value>;
fn invalid(loc: &str, msg: impl ToString) -> Value {
    problem(Problem::invalid(loc, msg))
}
fn unsupported(msg: &str) -> Value {
    problem(Problem::unsupported(msg))
}
fn missing(id: &str) -> Value {
    problem(Problem::missing("/workflow_id", id))
}
pub(super) fn denied(msg: &str) -> Value {
    failure("permission_denied", msg, json!({}))
}
fn conflict(rev: u64, hash: &str, pending: Value) -> Value {
    failure(
        "revision_conflict",
        "対象の版を読み直してください。",
        json!({"current_revision":rev,"current_content_hash":hash,"pending":pending}),
    )
}
fn response(st: &State, history: Option<Vec<Value>>) -> Value {
    let mut v = json!(st);
    v["ok"] = json!(true);
    v["revision"] = json!(st.payload.revision);
    v["content_hash"] = json!(st.payload.content_hash);
    if let Some(history) = history {
        v["history"] = json!(history);
    }
    v
}
fn identifier(v: &Value) -> Result<Id> {
    v.as_str()
        .unwrap_or("")
        .parse()
        .map_err(|e| invalid("/workflow_id", e))
}
fn expire(tx: &Transaction<'_>, source: &Path, st: &mut State, at: Time) -> Result<()> {
    let mut ev = Events::new("service:workflow", at);
    if st.expire_if_due(&mut ev) {
        store::save(tx, source, st, ev, "workflow_expire", false)?;
    }
    Ok(())
}

fn status(ws: &Workspace, loc: &Location, actor: &Actor, history: bool) -> Result<Value> {
    let mut db = store::open(&loc.db, false)?;
    let tx = db.transaction().map_err(db_error)?;
    let mut state = store::load(&tx, loc.id)?;
    if !state.participant(&actor.id) && !actor.admin {
        return Err(denied("この承認記録の参加者ではありません。"));
    }
    if let Some(id) = state.signing_id() {
        if !state.terminal()
            && state
                .payload
                .signing_plan
                .as_ref()
                .and_then(|p| p.expires_at)
                .is_some_and(|d| d <= now())
        {
            drop(tx);
            crate::signing::refresh_expiry(ws, id)?;
            return status(ws, loc, actor, history);
        }
    } else if !state.terminal() && state.deadline.is_some_and(|d| d <= now()) {
        drop(tx);
        let mut writer = store::open(&loc.db, true)?;
        let tx = writer
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(db_error)?;
        state = store::load(&tx, loc.id)?;
        expire(&tx, &loc.source, &mut state, now())?;
        let result = response(
            &state,
            if history {
                Some(store::history(&tx, loc.id)?)
            } else {
                None
            },
        );
        tx.commit().map_err(db_error)?;
        return Ok(result);
    }
    Ok(response(
        &state,
        if history {
            Some(store::history(&tx, loc.id)?)
        } else {
            None
        },
    ))
}

fn list(ws: &Workspace, actor: &Actor, args: &Value) -> Result<Value> {
    if args["actor"].as_str().is_some_and(|a| a != actor.id) {
        return Err(denied(
            "承認待ち一覧は接続した本人のものを取得してください。",
        ));
    }
    let mut items = crate::signing::pending(ws, actor)?;
    for loc in store::locations(ws, store::Lookup::Assignee(&actor.id))? {
        let state = status(ws, &loc, actor, false)?;
        if state["status"] == "waiting"
            && state["pending"]["assignees"]
                .as_array()
                .is_some_and(|a| a.iter().any(|v| v == &actor.id))
        {
            let mut item = state["pending"].clone();
            item["workflow_id"] = json!(loc.id);
            items.push(item);
        }
    }
    items.sort_by(|a, b| a["workflow_id"].as_str().cmp(&b["workflow_id"].as_str()));
    let binding = digest(json!([actor.id, items]).to_string().as_bytes());
    let (pending, cursor) = read::page(items, args, &binding).map_err(problem)?;
    Ok(json!({"ok":true,"pending":pending,"next_cursor":cursor}))
}

pub(crate) struct Request<'a> {
    name: &'a str,
    actor: &'a Actor,
    args: &'a Value,
    file: String,
    pub(crate) fingerprint: String,
}
impl<'a> Request<'a> {
    fn new(name: &'a str, actor: &'a Actor, args: &'a Value, source: &Path, resource: Id) -> Self {
        Self::bound(name, actor, args, store::file_key(source), resource)
    }
    pub(crate) fn bound(
        name: &'a str,
        actor: &'a Actor,
        args: &'a Value,
        file: String,
        resource: Id,
    ) -> Self {
        let mut fields = args.clone();
        fields.as_object_mut().unwrap().remove("confirmation_token");
        let fingerprint = digest(
            json!([actor.id, name, resource, fields])
                .to_string()
                .as_bytes(),
        );
        Self {
            name,
            actor,
            args,
            file,
            fingerprint,
        }
    }
    pub(crate) fn replay(&self, db: &Connection) -> Result<Option<Value>> {
        let Some(k) = self.args["idempotency_key"].as_str() else {
            return Ok(None);
        };
        let Some((fp, v)) =
            snapshot::read_receipt(db, &self.file, &self.actor.id, k).map_err(store_error)?
        else {
            return Ok(None);
        };
        if fp != self.fingerprint {
            return Err(invalid(
                "/idempotency_key",
                "このキーは異なる要求に使用済みです。",
            ));
        }
        Ok(Some(v))
    }
    pub(crate) fn receipt(&self, db: &Connection, v: &Value) -> Result<()> {
        if let Some(k) = self.args["idempotency_key"].as_str() {
            snapshot::save_receipt(
                db,
                &self.file,
                &Receipt {
                    actor: self.actor.id.clone(),
                    key: k.into(),
                    fingerprint: self.fingerprint.clone(),
                    result: v.clone(),
                },
            )
            .map_err(store_error)?;
        }
        Ok(())
    }
    fn audit_attempt(&self, db: &Connection, st: &State, status: &str) -> Result<()> {
        let entry = json!({"timestamp":now(),"actor":{"id":self.actor.id,"kind":kind(&self.actor.id)},"tool":self.name,
            "status":status,"document_id":st.document_id,"workflow_id":st.workflow_id,
            "before_revision":st.payload.revision,"after_revision":st.payload.revision,
            "before_content_hash":st.payload.content_hash,"after_content_hash":st.payload.content_hash,
            "arguments":{"sha256":self.fingerprint},"confirmed":false,"confirmed_by":null});
        snapshot::append_audit(db, &self.file, &entry).map_err(store_error)
    }
}

fn validate_inputs(snap: &Snapshot, saved: Option<&Value>) -> Result<Vec<Value>> {
    let Some(saved) = saved else {
        return Ok(Vec::new());
    };
    let resolved = office_core::pack::validate_saved(&snap.document, saved["contract"].clone())
        .map_err(crate::server::packs::pack_error)?;
    Ok(resolved.warnings.into_iter().map(|w| json!(w)).collect())
}

fn start(ws: &Workspace, actor: &Actor, args: &Value, graph: Graph) -> Result<Value> {
    let path = ws.identify(args).map_err(problem)?;
    let snap = Snapshot::open(&path, true).map_err(store_error)?;
    if args["document_id"]
        .as_str()
        .is_some_and(|id| !snap.document.id().to_string().eq_ignore_ascii_case(id))
    {
        return Err(problem(Problem::missing(
            "/document_id",
            "対象文書が変わっています。",
        )));
    }
    let req = Request::new("workflow_start", actor, args, &path, snap.document.id());
    let mut db = store::open(&path.with_file_name(snapshot::STATE_FILE), true)?;
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(db_error)?;
    store::initialize(&tx)?;
    if let Some(first) = req.replay(&tx)? {
        let st = store::load(&tx, identifier(&first["workflow_id"])?)?;
        req.audit_attempt(&tx, &st, "replayed")?;
        tx.commit().map_err(db_error)?;
        return Ok(first);
    }
    if args["base_revision"].as_u64() != Some(snap.revision) {
        return Err(conflict(snap.revision, &snap.content_hash, Value::Null));
    }
    let saved_form = snap.pack_form().map_err(store_error)?;
    let warnings = validate_inputs(&snap, saved_form.as_ref())?;
    let at = now();
    let mut pack_preset = None;
    let bound;
    let raw = &args["params"];
    let raw = if let Some(id) = raw["template_id"].as_str() {
        if graph != Graph::Approval {
            return Err(invalid("/workflow", "プリセットは approval 専用です。"));
        }
        let (r, key) = crate::server::packs::registered(&ws.root, id)?;
        let origin = saved_form.as_ref().map(|f| &f["origin"]).ok_or_else(|| {
            invalid(
                "/params/template_id",
                "この様式で生成された文書を指定してください。",
            )
        })?;
        if origin["template_id"] != id {
            return Err(invalid(
                "/params/template_id",
                "文書の生成元とプリセットの様式が一致しません。",
            ));
        }
        let form = r
            .pack
            .template(key)
            .map_err(crate::server::packs::pack_error)?;
        let preset = form
            .preset(raw["preset_id"].as_str().unwrap())
            .map_err(crate::server::packs::pack_error)?;
        let roles = serde_json::from_value(raw["roles"].clone())
            .map_err(|e| invalid("/params/roles", e))?;
        let reviewers = actor
            .reviewers(&ws.root)
            .map_err(|e| denied(&e.to_string()))?;
        bound = preset
            .bind(&roles, at, |a| reviewers.contains(a))
            .map_err(crate::server::packs::pack_error)?;
        let mut selected = json!({"template_id":id, "pack_id":r.pack.id(),"version":r.pack.version(),"revision":r.revision});
        selected["preset_id"] = json!(preset.id);
        pack_preset = Some(selected);
        &bound
    } else {
        raw
    };
    let (mut params, signing) = composite::params(graph, raw)?;
    if graph.finalizes() {
        store::initialize_finalizations(&tx)?;
        params.rule_set = finalize::validate(&snap.document, params.rule_set.as_deref())?;
    } else if params.rule_set.is_some() {
        return Err(invalid(
            "/params/rule_set",
            "帳票検証の指定は finalize に適用できます。",
        ));
    }
    let mut events = Events::new(&actor.id, at);
    let mut st = State::start(
        graph,
        snap.document.id(),
        snap.revision,
        &snap.content_hash,
        params,
        &mut events,
    )?;
    st.payload.pack_preset = pack_preset;
    st.payload.form_warnings = warnings;
    st.payload.signing_plan = signing;
    store::save(&tx, &path, &mut st, events, req.name, false)?;
    expire(&tx, &path, &mut st, now())?;
    let reply = response(&st, None);
    req.receipt(&tx, &reply)?;
    snap.ensure_current().map_err(store_error)?;
    tx.commit().map_err(db_error)?;
    Ok(reply)
}

fn cancel(
    req: &Request<'_>,
    tx: &Transaction<'_>,
    st: &mut State,
    ev: &mut Events<'_>,
    revision: u64,
    hash: &str,
) -> Result<Option<Value>> {
    let binding = digest(
        json!([
            req.fingerprint,
            st.workflow_id,
            store::sequence(tx, st.workflow_id)?,
            revision,
            hash
        ])
        .to_string()
        .as_bytes(),
    );
    let time = ev.at.timestamp_millis();
    if let Some(token) = req.args["confirmation_token"].as_str() {
        if !snapshot::matches_confirmation(tx, &req.file, &binding, token, time)
            .map_err(store_error)?
        {
            return Err(failure(
                "confirmation_mismatch",
                "確認対象または期限が変わりました。",
                json!({}),
            ));
        }
        tx.execute(
            "DELETE FROM confirmations WHERE file=?1 AND binding=?2",
            params![req.file, binding],
        )
        .map_err(db_error)?;
        st.finish(
            Status::Cancelled,
            "cancelled",
            json!({"outcome":"cancelled"}),
            ev,
        );
        return Ok(None);
    }
    let (token, expires) =
        snapshot::issue_confirmation(tx, &req.file, &binding, &Uuid::new_v4().to_string(), time)
            .map_err(store_error)?;
    let mut reply = failure(
        "confirmation_required",
        "この承認依頼を取り消します。",
        json!({"current_revision":revision}),
    );
    reply.as_object_mut().unwrap().extend(json!({"status":"confirmation_required","workflow_id":st.workflow_id,
        "document_id":st.document_id,"revision":revision,"content_hash":hash,"confirmation_token":token,
        "expires_in":(expires-time+999)/1000,"summary":"承認依頼を取り消し、判断履歴を保存します。",
        "diff":{"before":st.status,"after":"cancelled"}}).as_object().unwrap().clone());
    Ok(Some(reply))
}

fn authorize(req: &Request<'_>, st: &State) -> Result<()> {
    match req.name {
        "workflow_cancel"
            if req.actor.id == st.initiator
                || (req.actor.admin && st.graph_id != Graph::ApprovalToSigning) =>
        {
            Ok(())
        }
        "workflow_cancel" if st.graph_id == Graph::ApprovalToSigning => {
            Err(denied("複合依頼を取り消せるのは開始者だけです。"))
        }
        "workflow_cancel" => Err(denied("開始者または管理者だけが取り消せます。")),
        "workflow_start" if st.initiator != req.actor.id => {
            Err(denied("再提出できるのは開始者です。"))
        }
        "workflow_start"
            if !st
                .pending
                .as_ref()
                .is_some_and(|p| p.kind == "changes_requested") =>
        {
            Err(invalid(
                "/workflow_id",
                "修正待ちの依頼だけ再提出できます。",
            ))
        }
        "workflow_start" => Ok(()),
        _ => st.ensure_reviewer(&req.actor.id, req.args["step_id"].as_str()),
    }
}

// A logical conflict can persist a new review round. Storage errors return Err
// and roll back every checkpoint, vote, event, receipt and confirmation change.
fn apply(
    req: &Request<'_>,
    tx: &Transaction<'_>,
    st: &mut State,
    source: std::result::Result<&Snapshot, (&str, &str)>,
    ev: &mut Events<'_>,
) -> Result<Option<Value>> {
    if req.name == "workflow_start" && req.args["workflow"] != json!(st.graph_id) {
        return Err(invalid("/workflow", "開始時のグラフを指定してください。"));
    }
    if st.terminal() {
        return Err(invalid("/workflow_id", "終端状態のワークフローです。"));
    }
    if st.graph_id.finalizes() && st.status == Status::Running && req.name == "workflow_approve" {
        if st.approved_by() != Some(&req.actor.id) {
            return Err(denied("この確定の再送には最後の承認者の資格が必要です。"));
        }
        if req.args["base_revision"].as_u64() != Some(st.payload.revision)
            || req.args["content_hash_seen"]
                .as_str()
                .is_some_and(|seen| Some(seen) != st.approved_hash.as_deref())
            || req.args["step_id"].as_str().is_some_and(|id| {
                st.steps
                    .iter()
                    .rposition(|step| step.spec.step_id == state::VERIFY)
                    .and_then(|i| i.checked_sub(1))
                    .is_none_or(|i| st.steps[i].spec.step_id != id)
            })
        {
            return Err(conflict(
                st.payload.revision,
                &st.payload.content_hash,
                json!(st.pending),
            ));
        }
        return Ok(None);
    }
    authorize(req, st)?;
    let (revision, hash) = match source {
        Ok(s) => (s.revision, s.content_hash.clone()),
        Err(_) if req.name == "workflow_cancel" => {
            (st.payload.revision, st.payload.content_hash.clone())
        }
        Err((code, message)) => {
            st.error = Some(json!({"code":code,"message":message,"retryable":false}));
            st.finish(Status::Failed, "failed", json!({"outcome":"failed"}), ev);
            return Ok(Some(failure(
                code,
                message,
                json!({"workflow_id":st.workflow_id,"status":"failed"}),
            )));
        }
    };
    let reviewing = matches!(req.name, "workflow_approve" | "workflow_reject");
    if reviewing && (hash != st.payload.content_hash || revision != st.payload.revision) {
        finalize::restart_review(st, source.expect("available source"), false, ev);
        return Ok(Some(conflict(revision, &hash, json!(st.pending))));
    }
    if req.args["base_revision"].as_u64() != Some(revision)
        || (reviewing
            && req.args["content_hash_seen"]
                .as_str()
                .is_some_and(|seen| seen != hash))
    {
        return Err(conflict(revision, &hash, json!(st.pending)));
    }
    match req.name {
        "workflow_cancel" => return cancel(req, tx, st, ev, revision, &hash),
        "workflow_start" => {
            let snap = source.expect("available source");
            st.payload.form_warnings =
                validate_inputs(snap, snap.pack_form().map_err(store_error)?.as_ref())?;
            if let Some(err) =
                finalize::restart_review(st, source.expect("available source"), true, ev)
            {
                return Ok(Some(err));
            }
        }
        "workflow_approve" => st.decide(Decision::Approved, req.args["comment"].as_str(), ev),
        "workflow_reject" => {
            let reason = req.args["reason"]
                .as_str()
                .filter(|s| !s.trim().is_empty())
                .ok_or_else(|| invalid("/reason", "理由を指定してください。"))?;
            let decision = if req.args["decision"] == "request_changes" {
                Decision::ChangesRequested
            } else {
                Decision::Rejected
            };
            st.decide(decision, Some(reason), ev);
        }
        _ => unreachable!(),
    }
    Ok(None)
}
type SourceIssue = (&'static str, &'static str);
fn open_source(
    ws: &Workspace,
    loc: &Location,
    id: Id,
) -> Result<std::result::Result<Snapshot, SourceIssue>> {
    // Only follow visible, workspace-relative paths. An inaccessible directory
    // or a symlink is a permission error, not a missing original document.
    let relative = loc
        .source
        .strip_prefix(&ws.root)
        .map_err(db_error)?
        .to_str()
        .ok_or_else(|| db_error("文書名が不正です。"))?;
    let missing_source = ("not_found", "元の位置に対象文書の ID を確認できません。");
    Ok(match ws.path(relative) {
        Ok(path) => match Snapshot::open(&path, true) {
            Ok(s) if s.document.id() == id => Ok(s),
            Ok(_) => Err(missing_source),
            Err(snapshot::Error::Invalid(_)) => {
                Err(("validation_failed", "承認対象の文書が破損しています。"))
            }
            Err(e) => return Err(store_error(e)),
        },
        Err(p) if p.code == "not_found" && !loc.source.try_exists().map_err(db_error)? => {
            Err(missing_source)
        }
        Err(p) => return Err(problem(p)),
    })
}
fn change(ws: &Workspace, loc: &Location, req: Request<'_>) -> Result<Value> {
    let document_id = {
        let db = store::open(&loc.db, false)?;
        let st = store::load(&db, loc.id)?;
        if !st.participant(&req.actor.id) && !req.actor.admin {
            req.audit_attempt(&store::open(&loc.db, true)?, &st, "permission_denied")?;
            return Err(denied("この承認依頼の参加者ではありません。"));
        }
        if req.name == "workflow_cancel"
            && let Some(id) = st.signing_id()
        {
            return composite::cancel(ws, loc, &req, id);
        }
        st.document_id
    };
    let snap = open_source(ws, loc, document_id)?;
    let mut db = store::open(&loc.db, true)?;
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(db_error)?;
    let mut st = store::load(&tx, loc.id)?;
    if req.name == "workflow_cancel"
        && let Some(id) = st.signing_id()
    {
        drop(tx);
        return composite::cancel(ws, loc, &req, id);
    }
    if let Some(first) = req.replay(&tx)? {
        req.audit_attempt(&tx, &st, "replayed")?;
        tx.commit().map_err(db_error)?;
        return Ok(first);
    }
    let at = now();
    expire(&tx, &loc.source, &mut st, at)?;
    let mut ev = Events::new(&req.actor.id, at);
    let source = snap.as_ref().map_err(|&issue| issue);
    // Validation errors leave the workflow untouched. A cancellation token
    // and a refreshed pending hash are deliberate, committable responses.
    let reply = match apply(&req, &tx, &mut st, source, &mut ev) {
        Ok(reply) => {
            store::save(
                &tx,
                &loc.source,
                &mut st,
                ev,
                req.name,
                req.name == "workflow_cancel" && reply.is_none(),
            )?;
            let value = reply.unwrap_or_else(|| response(&st, None));
            if value["ok"] == true {
                req.receipt(&tx, &value)?;
            } else {
                req.audit_attempt(&tx, &st, value["error"]["code"].as_str().unwrap())?;
            }
            if let Ok(snapshot) = &snap {
                snapshot.ensure_current().map_err(store_error)?;
            }
            value
        }
        Err(err) => {
            req.audit_attempt(
                &tx,
                &st,
                err["error"]["code"].as_str().unwrap_or("validation_failed"),
            )?;
            err
        }
    };
    tx.commit().map_err(db_error)?;
    Ok(reply)
}

/// Record a denied/invalid workflow call without opening the document body.
pub(super) fn audit_error(
    ws: &Workspace,
    actor: &Actor,
    name: &str,
    args: &Value,
    code: &str,
) -> Result<bool> {
    let Ok(id) = identifier(&args["workflow_id"]) else {
        return Ok(false);
    };
    let loc = match store::locate(ws, id) {
        Ok(loc) => loc,
        Err(e) if e["error"]["code"] == "not_found" => return Ok(false),
        Err(e) => return Err(e),
    };
    let db = store::open(&loc.db, true)?;
    let st = store::load(&db, id)?;
    Request::new(name, actor, args, &loc.source, id).audit_attempt(&db, &st, code)?;
    Ok(true)
}

pub fn call(ws: &Workspace, actor: &Actor, name: &str, args: &Value) -> Result<Value> {
    if name == "workflow_list_pending" {
        return list(ws, actor, args);
    }
    if name == "workflow_get_status" {
        if let Some(state) = crate::signing::workflow_status(ws, actor, args)? {
            return Ok(state);
        }
        let loc = store::locate(ws, identifier(&args["workflow_id"])?)?;
        return status(ws, &loc, actor, true);
    }
    if !human_id(&actor.id) {
        audit_error(ws, actor, name, args, "permission_denied")?;
        return Err(denied("この承認操作には人間の接続資格が必要です。"));
    }
    if name == "workflow_start" {
        if actor.document_access != crate::actor::DocumentAccess::Edit {
            audit_error(ws, actor, name, args, "permission_denied")?;
            return Err(denied(
                "承認依頼の開始・再提出には文書の編集権限が必要です。",
            ));
        }
        let graph = match args["workflow"].as_str() {
            Some("approval") => Graph::Approval,
            Some("finalize") => Graph::Finalize,
            Some("approval_to_signing") => Graph::ApprovalToSigning,
            _ => {
                return Err(unsupported("指定されたワークフローには対応していません。"));
            }
        };
        if args.get("workflow_id").is_none() {
            return start(ws, actor, args, graph);
        }
    }
    let loc = store::locate(ws, identifier(&args["workflow_id"])?)?;
    if name == "workflow_start" {
        if args.get("params").is_some() {
            return Err(invalid(
                "/params",
                "再提出には開始時の承認手順を使用します。",
            ));
        }
        if ws.identify(args).map_err(problem)? != loc.source {
            return Err(invalid("/workflow_id", "文書と承認依頼が一致しません。"));
        }
    }
    let reply = change(
        ws,
        &loc,
        Request::new(name, actor, args, &loc.source, loc.id),
    )?;
    if matches!(
        reply["graph_id"].as_str(),
        Some("finalize" | "approval_to_signing")
    ) && reply["status"] == "running"
    {
        return finalize::advance(ws, &loc, reply["payload"]["round"].as_u64());
    }
    Ok(reply)
}

pub(super) fn recover(ws: &Workspace) -> Result<()> {
    for loc in store::locations(ws, store::Lookup::FinalizationsToResume)? {
        // A transient failure leaves the durable action available for a retry.
        if let Err(e) = finalize::advance(ws, &loc, None) {
            eprintln!("finalize {}: {}", loc.id, e["error"]["code"]);
        }
    }
    Ok(())
}

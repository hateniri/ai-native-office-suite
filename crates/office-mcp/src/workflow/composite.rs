//! The parent checkpoints the winning vote, the immutable PDF receipt and the
//! signing envelope in order. Signing writes enlist the checkpoint database so
//! the parent and the evidence chain advance in one SQLite transaction.
use super::{
    Request, Result, invalid, now, open_source, response,
    state::{Events, Graph, Params, SIGNING, Stage, State, Status},
    store::{self, Location, db_error},
};
use crate::{
    server::{failure, store_error},
    signing::{self, Envelope, Plan},
    workspace::Workspace,
};
use office_core::Id;
use rusqlite::{Connection, TransactionBehavior};
use serde_json::{Value, json};
use std::path::Path;

const SERVICE: &str = "service:workflow";

pub(super) fn params(graph: Graph, raw: &Value) -> Result<(Params, Option<Plan>)> {
    let mut approval = raw.clone();
    let mut signing = None;
    if graph == Graph::ApprovalToSigning {
        let fields = approval
            .as_object_mut()
            .ok_or_else(|| invalid("/params", "承認手順と署名者を指定してください。"))?;
        let plan = if let Some(plan) = fields.remove("signing") {
            plan
        } else {
            let mut plan = serde_json::Map::new();
            for key in [
                "signers",
                "mode",
                "level_default",
                "expires_at",
                "message",
                "fields",
            ] {
                if let Some(value) = fields.remove(key) {
                    plan.insert(key.into(), value);
                }
            }
            Value::Object(plan)
        };
        signing = Some(Plan::parse(&plan)?);
    }
    let params: Params = serde_json::from_value(approval).map_err(|e| invalid("/params", e))?;
    if let Some(plan) = &mut signing
        && let Some(deadline) = params.deadline
    {
        let deadline = deadline.to_utc();
        plan.expires_at = Some(plan.expires_at.map_or(deadline, |t| t.min(deadline)));
    }
    Ok((params, signing))
}

pub(super) fn has_pdf(st: &State) -> bool {
    st.graph_id == Graph::ApprovalToSigning
        && st
            .result
            .as_ref()
            .is_some_and(|r| r["finalized_id"].is_string())
}

/// Render/publish/storage failures leave the last committed stage retryable.
pub(super) fn record_retry(loc: &Location, round: Option<u64>, err: &Value) -> Result<()> {
    let mut db = store::open(&loc.db, true)?;
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(db_error)?;
    let mut st = store::load(&tx, loc.id)?;
    if st.current_stage == Some(Stage::Finalize)
        && st.status == Status::Running
        && round.is_none_or(|r| r == st.payload.round)
        && st
            .error
            .as_ref()
            .is_none_or(|e| e["code"] != err["error"]["code"])
    {
        let mut error = err["error"].clone();
        error["retryable"] = json!(true);
        let mut ev = Events::new(SERVICE, now());
        st.stop_reason(
            error["code"].as_str().unwrap_or("validation_failed"),
            SERVICE,
            error.clone(),
        );
        st.error = Some(error);
        ev.add(&st, "stage_failed", json!({"stopped":st.stopped}));
        store::save(&tx, &loc.source, &mut st, ev, "workflow_finalize", false)?;
    }
    tx.commit().map_err(db_error)
}

pub(super) fn handoff(ws: &Workspace, loc: &Location) -> Result<Option<Value>> {
    let prior = store::load(&store::open(&loc.db, false)?, loc.id)?;
    if prior.status != Status::Running || prior.current_stage != Some(Stage::Finalize) {
        return Ok(Some(response(&prior, None)));
    }
    let source = open_source(ws, loc, prior.document_id)?;
    let mut db = signing::parent_store(ws, loc)?;
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(db_error)?;
    let mut st = store::load(&tx, loc.id)?;
    super::expire(&tx, &loc.source, &mut st, now())?;
    if st.status != Status::Running || st.current_stage != Some(Stage::Finalize) {
        tx.commit().map_err(db_error)?;
        return Ok(Some(response(&st, None)));
    }
    let receipt = st
        .result
        .as_ref()
        .ok_or_else(|| invalid("/result", "確定結果がありません。"))?;
    let fid: Id = serde_json::from_value(receipt["finalized_id"].clone())
        .map_err(|e| invalid("/result/finalized_id", e))?;
    let target = signing::parent_target(ws, fid, loc.id)?;
    let hash = st
        .approved_hash
        .as_deref()
        .ok_or_else(|| invalid("/approved_hash", "確定の承認記録がありません。"))?;
    let at = now();
    let preparation = (|| {
        let snap = source
            .as_ref()
            .map_err(|(code, msg)| failure(code, msg, json!({"workflow_id":loc.id})))?;
        if snap.document.id() != target.document_id
            || st.document_id != target.document_id
            || snap.revision != target.revision
            || st.payload.revision != target.revision
            || snap.content_hash != hash
            || receipt["content_hash"] != hash
            || receipt["pdf_hash"] != target.document_hash
            || receipt["finalized_id"] != target.finalized_id.to_string()
        {
            return Err(super::conflict(
                snap.revision,
                &snap.content_hash,
                Value::Null,
            ));
        }
        snap.ensure_current().map_err(store_error)?;
        st.current_stage = Some(Stage::Signing);
        let plan = st
            .payload
            .signing_plan
            .as_ref()
            .ok_or_else(|| invalid("/params", "署名計画がありません。"))?;
        Envelope::prepare(target, plan, &st.initiator, at, Some((loc.id, hash)))
    })();
    let mut envelope = match preparation {
        Ok(e) => e,
        Err(mut err) => {
            err["error"]["retryable"] = json!(false);
            err["error"]["details"]["workflow_id"] = json!(loc.id);
            err["error"]["details"]["stage"] = json!(st.current_stage);
            let mut ev = Events::new(SERVICE, at);
            st.error = Some(err["error"].clone());
            st.finish(
                Status::Failed,
                "failed",
                json!({"outcome":"failed","step_id":"signing_prepare"}),
                &mut ev,
            );
            store::save(&tx, &loc.source, &mut st, ev, "signing_prepare", false)?;
            tx.commit().map_err(db_error)?;
            return Err(err);
        }
    };
    signing::record_creation(&tx, &mut envelope, SERVICE, "internal_service")?;
    sync(&tx, &envelope, SERVICE, "signing_prepare")?;
    signing::expire(&tx, ws, &mut envelope, now())?;
    // Catch an external file writer as well as edits made through MCP. A failed
    // check rolls back the envelope, its created event and the parent together.
    if let Ok(snap) = source
        && snap.ensure_current().is_err()
    {
        return Ok(None);
    }
    let st = store::load(&tx, loc.id)?;
    tx.commit().map_err(db_error)?;
    Ok(Some(response(&st, None)))
}

/// Called on the signing connection with the source database attached. The
/// workflow tables and document audit belong to that database. Receipts and
/// signer evidence belong to the main signing database.
pub(crate) fn sync(db: &Connection, e: &Envelope, actor: &str, tool: &str) -> Result<()> {
    let mut st = store::load(db, e.workflow_id)?;
    let result = st
        .result
        .as_ref()
        .ok_or_else(|| invalid("/result", "確定結果がありません。"))?;
    if st.graph_id != Graph::ApprovalToSigning
        || e.approved_hash.is_none()
        || st.approved_hash != e.approved_hash
        || st.document_id != e.target.document_id
        || st.payload.revision != e.target.revision
        || result["finalized_id"] != e.target.finalized_id.to_string()
        || result["pdf_hash"] != e.target.document_hash
        || (result["signing_id"].is_string() && result["signing_id"] != e.signing_id.to_string())
    {
        return Err(invalid(
            "/signing_id",
            "親の確定結果と署名対象が一致しません。",
        ));
    }
    if result["evidence"]["chain_hash"] == e.evidence.chain_hash {
        return Ok(());
    }
    let first = result["signing_id"].is_null();
    if st.terminal() {
        return Err(invalid("/workflow_id", "親ワークフローが終了しています。"));
    }
    let mut ev = Events::new(actor, e.updated_at);
    st.current_stage = Some(Stage::Signing);
    st.signing_status = Some(e.status);
    st.error = None;
    st.stopped = None;
    if first {
        st.begin_node(SIGNING, &mut ev);
    }
    let result = st.result.as_mut().unwrap();
    result["signing_id"] = json!(e.signing_id);
    result["evidence"] = json!(e.evidence);
    let view = e.workflow(None);
    ev.add(
        &st,
        if first {
            "signing_prepared"
        } else {
            "signing_updated"
        },
        json!({"signing_id":e.signing_id,"signing_status":e.status,"evidence":e.evidence}),
    );
    if e.terminal() {
        let status = serde_json::from_value(view["status"].clone()).map_err(db_error)?;
        if status == Status::Completed {
            st.complete_node(
                SIGNING,
                json!({"final_hash":view["result"]["final_hash"]}),
                &mut ev,
            );
        }
        let event = if status == Status::Rejected {
            "declined"
        } else {
            view["status"].as_str().unwrap()
        };
        st.finish(status, event, view["result"].clone(), &mut ev);
    } else {
        st.wait_for_signing(serde_json::from_value(view["pending"].clone()).map_err(db_error)?);
    }
    store::save(
        db,
        Path::new(&e.target.source_name),
        &mut st,
        ev,
        tool,
        matches!(
            tool,
            "workflow_cancel" | "signing_cancel" | "signing_request"
        ),
    )
}

pub(super) fn cancel(ws: &Workspace, loc: &Location, req: &Request<'_>, id: Id) -> Result<Value> {
    let mut reply = signing::cancel_parent(ws, req.actor, req.args, id)?;
    if reply["ok"] == true {
        return super::status(ws, loc, req.actor, false);
    }
    reply["workflow_id"] = json!(loc.id);
    Ok(reply)
}

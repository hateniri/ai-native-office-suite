//! L1 consent to a finalized PDF. The signing graph projects the envelope's
//! transactional state, so graph and signer clients always see the same facts.
mod backend;
mod flow;
mod model;
mod reports;
mod source;
mod store;
mod verify;

use crate::{
    actor::{Actor, DocumentAccess, human_id},
    now,
    server::{failure, problem},
    workflow::{Request, denied},
    workspace::Workspace,
};
pub(crate) use flow::expire;
pub(crate) use model::{Envelope, Plan, Status};
use office_core::{Id, operations::Problem, snapshot::digest};
use rusqlite::{Connection, TransactionBehavior, params};
use serde_json::{Value, json};
pub(crate) use source::for_parent as parent_target;
use store::By;

pub const LEVELS: [&str; 1] = ["L1"];
type Time = chrono::DateTime<chrono::Utc>;
type Result<T> = std::result::Result<T, Value>;
fn invalid(path: &str, e: impl ToString) -> Value {
    problem(Problem::invalid(path, e))
}
fn missing(path: &str, id: &str) -> Value {
    problem(Problem::missing(path, id))
}
fn db_error(e: impl std::fmt::Display) -> Value {
    invalid("/signing_id", format!("署名記録を読み書きできません。 {e}"))
}
fn parse_id(s: &str, path: &str) -> Result<Id> {
    s.parse().map_err(|e| invalid(path, e))
}
fn new_id() -> Result<Id> {
    Id::generate().map_err(db_error)
}
fn sha(bytes: &[u8]) -> String {
    format!("sha256:{}", digest(bytes))
}
fn unsupported_level(level: &str) -> Value {
    failure(
        "unsupported",
        "この接続で利用できる署名水準は L1 です。",
        json!({"requested_level":level,"supported_levels":LEVELS}),
    )
}
fn check_revision(args: &Value, rev: u64, hash: &str) -> Result<()> {
    if args["base_revision"] == rev {
        Ok(())
    } else {
        Err(failure(
            "revision_conflict",
            "確定 PDF の版を確認してください。",
            json!({"current_revision":rev,"current_content_hash":hash}),
        ))
    }
}
fn audit(
    db: &Connection,
    actor: &Actor,
    name: &str,
    args: &Value,
    target: &source::Target,
    resource: Id,
    status: &str,
) -> Result<()> {
    let mut fields = args.clone();
    if let Some(map) = fields.as_object_mut() {
        map.remove("confirmation_token");
    }
    let confirmed = status == "applied"
        && matches!(
            name,
            "signing_request" | "signing_cancel" | "workflow_cancel"
        );
    let at = now();
    let entry = json!({"timestamp":at,"actor":{"id":actor.id,"kind":crate::actor::kind(&actor.id)},"tool":name,
        "document_id":target.document_id,"finalized_id":target.finalized_id,"resource":resource,"status":status,
        "before_revision":target.revision,"after_revision":target.revision,"before_content_hash":target.document_hash,"after_content_hash":target.document_hash,
        "arguments":{"field_count":fields.as_object().map_or(0,|m|m.len()),"sha256":digest(fields.to_string().as_bytes())},
        "confirmed":confirmed,"confirmed_by":confirmed.then_some(&actor.id)});
    db.execute(
        "INSERT INTO signing_audit(at,actor,tool,resource,status,entry) VALUES(?1,?2,?3,?4,?5,?6)",
        params![
            at.to_rfc3339(),
            actor.id,
            name,
            resource.to_string(),
            status,
            entry.to_string()
        ],
    )
    .map_err(db_error)?;
    Ok(())
}
pub fn audit_error(
    ws: &Workspace,
    actor: &Actor,
    name: &str,
    args: &Value,
    code: &str,
) -> Result<()> {
    if let Some(id) = args["signing_id"]
        .as_str()
        .and_then(|s| s.parse::<Id>().ok())
    {
        if let Some(db) = store::open(ws, true, false)?
            && let Some(e) = store::find(&db, By::Signing, id)?.pop()
        {
            audit(&db, actor, name, args, &e.target, id, code)?;
        }
    } else if matches!(name, "signing_prepare" | "workflow_start") {
        let plan = if name == "workflow_start" {
            &args["params"]
        } else {
            args
        };
        if let Ok(t) = source::resolve(ws, args, plan)
            && let Some(db) = store::open(ws, true, true)?
        {
            audit(&db, actor, name, args, &t, t.finalized_id, code)?;
        }
    }
    Ok(())
}
fn find_one(db: &Connection, by: By, id: Id) -> Result<Envelope> {
    store::find(db, by, id)?
        .pop()
        .ok_or_else(|| missing("/signing_id", &id.to_string()))
}
fn visible(db: &Connection, id: &str, actor: &Actor) -> Result<()> {
    if !human_id(&actor.id) || !(actor.admin || store::participant(db, id, &actor.id)?) {
        return Err(denied("この署名依頼を参照する権限がありません。"));
    }
    Ok(())
}
pub fn prepare(ws: &Workspace, actor: &Actor, name: &str, args: &Value) -> Result<Value> {
    if !human_id(&actor.id) || actor.document_access != DocumentAccess::Edit {
        return Err(denied("署名依頼の準備には本人の文書編集権限が必要です。"));
    }
    if args.get("workflow_id").is_some() {
        return Err(invalid(
            "/workflow_id",
            "署名の再依頼には新しいエンベロープを作成してください。",
        ));
    }
    let graph = name == "workflow_start";
    let plan = if graph { &args["params"] } else { args };
    if graph && plan.get("steps").is_some() {
        return Err(invalid(
            "/params/steps",
            "承認手順は承認を含むグラフに指定してください。",
        ));
    }
    if plan.get("signers").is_none() {
        return Err(invalid("/signers", "署名者を指定してください。"));
    }
    let target = source::resolve(ws, args, plan)?;
    check_revision(args, target.revision, &target.document_hash)?;
    let resource = target.finalized_id;
    let req = Request::bound(name, actor, args, format!("finalized:{resource}"), resource);
    #[cfg(all(feature = "stress-hooks", debug_assertions))]
    office_core::stress_hooks::reach("signing-enter");
    let mut db =
        store::open(ws, true, true)?.ok_or_else(|| db_error("署名保管先がありません。"))?;
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(db_error)?;
    if let Some(v) = req.replay(&tx)? {
        audit(&tx, actor, name, args, &target, resource, "replayed")?;
        tx.commit().map_err(db_error)?;
        return Ok(v);
    }
    let at = now();
    let mut e = Envelope::prepare(target, &Plan::parse(plan)?, &actor.id, at, None)?;
    record_creation(&tx, &mut e, &actor.id, actor.auth_method())?;
    expire(&tx, ws, &mut e, at)?;
    let reply = if graph { e.workflow(None) } else { e.reply() };
    req.receipt(&tx, &reply)?;
    audit(&tx, actor, name, args, &e.target, e.signing_id, "applied")?;
    tx.commit().map_err(db_error)?;
    Ok(reply)
}
pub(crate) fn parent_store(
    ws: &Workspace,
    loc: &crate::workflow::store::Location,
) -> Result<Connection> {
    let db = store::open(ws, true, true)?.ok_or_else(|| db_error("署名保管先がありません。"))?;
    source::attach(&db, &loc.db)?;
    Ok(db)
}
pub(crate) fn record_creation(
    db: &Connection,
    e: &mut Envelope,
    actor: &str,
    auth: &str,
) -> Result<()> {
    store::enroll(db, e)?;
    let mut details = json!({"signers":e.signers,"mode":e.mode,"level_default":e.level_default,"finalized_id":e.target.finalized_id,
        "expires_at":e.expires_at,"message":e.message,"fields":e.fields,"consent_version":model::CONSENT_VERSION});
    if e.approved_hash.is_some() {
        details["approved_hash"] = json!(e.approved_hash);
        details["idempotency_key"] = json!(format!("{}:signing_prepare", e.workflow_id));
    }
    store::append(db, e, e.created_at, actor, auth, "created", details)?;
    store::save(db, e)
}
fn sync_parent(
    db: &Connection,
    ws: &Workspace,
    e: &Envelope,
    actor: &str,
    name: &str,
) -> Result<()> {
    if e.approved_hash.is_some() {
        source::attach_target(db, ws, &e.target)?;
        crate::workflow::composite::sync(db, e, actor, name)?;
    }
    Ok(())
}
pub(crate) fn refresh_expiry(ws: &Workspace, id: Id) -> Result<()> {
    let mut db =
        store::open(ws, true, false)?.ok_or_else(|| missing("/signing_id", &id.to_string()))?;
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(db_error)?;
    let mut e = find_one(&tx, By::Signing, id)?;
    expire(&tx, ws, &mut e, now())?;
    tx.commit().map_err(db_error)
}
fn due(e: &Envelope) -> bool {
    !e.terminal() && e.expires_at.is_some_and(|t| t <= now())
}
/// Expiration is the only status read that persists a transition. Verification
/// never calls this path, even after the deadline.
fn status(ws: &Workspace, actor: &Actor, by: By, id: Id, args: &Value) -> Result<Option<Value>> {
    let Some(mut db) = store::open(ws, false, false)? else {
        return Ok(None);
    };
    let tx = db.transaction().map_err(db_error)?;
    let Some(e) = store::find(&tx, by, id)?.pop() else {
        return Ok(None);
    };
    if matches!(by, By::Workflow) && e.approved_hash.is_some() {
        return Ok(None); // The composite checkpoint owns this workflow ID.
    }
    visible(&tx, &e.signing_id.to_string(), actor)?;
    if due(&e) {
        drop(tx);
        refresh_expiry(ws, e.signing_id)?;
        return status(ws, actor, by, id, args);
    }
    let history = store::history(&tx, e.signing_id)?;
    if matches!(by, By::Workflow) {
        return Ok(Some(e.workflow(Some(&history))));
    }
    let mut v = e.reply();
    v["audit_log"] = json!(history);
    if args["include_pdf"] == true || args["include_reports"] == true {
        let invited = history
            .iter()
            .any(|event| event["type"] == "notified" && event["details"]["recipient"] == actor.id);
        if actor.id != e.created_by
            && !invited
            && !(actor.admin && actor.document_access != DocumentAccess::None)
        {
            return Err(denied("対象 PDF と証跡レポートの閲覧権限がありません。"));
        }
        if args["include_pdf"] == true {
            v["pdf"] = reports::encoded("application/pdf", &source::current(ws, &e.target)?);
        }
        if args["include_reports"] == true {
            v["reports"] = json!(reports::read(&tx, &e)?);
        }
    }
    Ok(Some(v))
}
pub fn pending(ws: &Workspace, actor: &Actor) -> Result<Vec<Value>> {
    let Some(db) = store::open(ws, false, false)? else {
        return Ok(Vec::new());
    };
    let mut stmt=db.prepare("SELECT e.workflow_id FROM signing_envelopes e JOIN signing_participants p ON p.signing_id=e.id
        WHERE p.actor=?1 AND json_extract(e.state,'$.approved_hash') IS NULL AND json_extract(e.state,'$.status') IN ('draft','sent','partially_signed')").map_err(db_error)?;
    let ids = stmt
        .query_map([&actor.id], |r| r.get::<_, String>(0))
        .map_err(db_error)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(db_error)?;
    drop(stmt);
    drop(db);
    let mut items = Vec::new();
    for id in ids {
        if let Some(v) = status(
            ws,
            actor,
            By::Workflow,
            parse_id(&id, "/workflow_id")?,
            &Value::Null,
        )? && v["pending"]["assignees"]
            .as_array()
            .is_some_and(|list| list.iter().any(|a| a == &actor.id))
        {
            let mut item = v["pending"].clone();
            item["workflow_id"] = json!(id);
            items.push(item);
        }
    }
    Ok(items)
}
pub fn workflow_status(ws: &Workspace, actor: &Actor, args: &Value) -> Result<Option<Value>> {
    status(
        ws,
        actor,
        By::Workflow,
        parse_id(args["workflow_id"].as_str().unwrap_or(""), "/workflow_id")?,
        args,
    )
}
fn change(ws: &Workspace, actor: &Actor, name: &str, args: &Value, id: Id) -> Result<Value> {
    let mut db =
        store::open(ws, true, false)?.ok_or_else(|| missing("/signing_id", &id.to_string()))?;
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(db_error)?;
    let mut e = find_one(&tx, By::Signing, id)?;
    let authorized = human_id(&actor.id)
        && store::participant(&tx, &id.to_string(), &actor.id)?
        && if name == "signing_sign" {
            e.signers.iter().any(|s| s.actor == actor.id)
        } else {
            actor.id == e.created_by
        };
    if !authorized {
        tx.commit().map_err(db_error)?;
        return Err(denied("この署名操作を実行する権限がありません。"));
    }
    let req = Request::bound(name, actor, args, format!("signing:{id}"), id);
    let at = now();
    if !verify::chain(&tx, &e)?.is_empty() {
        return Err(invalid("/evidence", "証跡と署名状態が一致しません。"));
    }
    expire(&tx, ws, &mut e, at)?;
    if let Some(first) = req.replay(&tx)? {
        audit(&tx, actor, name, args, &e.target, id, "replayed")?;
        tx.commit().map_err(db_error)?;
        return Ok(first);
    }
    if e.status == model::Status::Expired {
        tx.commit().map_err(db_error)?;
        return Err(invalid("/expires_at", "署名期限を過ぎています。"));
    }
    check_revision(args, e.target.revision, &e.target.document_hash)?;
    let result = if name == "signing_sign" {
        flow::respond(&tx, ws, &mut e, actor, args, at)
    } else {
        if name == "signing_request" {
            source::current(ws, &e.target)?;
        }
        flow::send_or_cancel(&tx, &mut e, actor, name, args, &req.fingerprint, at)
    };
    let reply = match result {
        Ok(v) => v,
        Err(err) => {
            drop(tx);
            let tx = db
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(db_error)?;
            let mut latest = find_one(&tx, By::Signing, id)?;
            expire(&tx, ws, &mut latest, now())?;
            tx.commit().map_err(db_error)?;
            return Err(err);
        }
    };
    if reply["ok"] == true {
        store::save(&tx, &e)?;
        sync_parent(&tx, ws, &e, &actor.id, name)?;
        req.receipt(&tx, &reply)?;
        audit(&tx, actor, name, args, &e.target, id, "applied")?;
    } else {
        audit(
            &tx,
            actor,
            name,
            args,
            &e.target,
            id,
            "confirmation_required",
        )?;
    }
    tx.commit().map_err(db_error)?;
    Ok(reply)
}
pub(crate) fn cancel_parent(ws: &Workspace, actor: &Actor, args: &Value, id: Id) -> Result<Value> {
    change(ws, actor, "workflow_cancel", args, id)
}
pub fn call(ws: &Workspace, actor: &Actor, name: &str, args: &Value) -> Result<Value> {
    if name == "signing_prepare" {
        return prepare(ws, actor, name, args);
    }
    let (by, key) = if args.get("signing_id").is_some() {
        (By::Signing, "signing_id")
    } else {
        (By::Finalized, "finalized_id")
    };
    let id = parse_id(args[key].as_str().unwrap_or_default(), key)?;
    if name == "signing_get_status" {
        return status(ws, actor, by, id, args)?
            .ok_or_else(|| missing("/signing_id", &id.to_string()));
    }
    if name == "signing_verify" {
        let mut db = store::open(ws, false, false)?.ok_or_else(|| missing(key, &id.to_string()))?;
        let tx = db.transaction().map_err(db_error)?;
        let items = store::records(&tx, by, id)?;
        if items.is_empty() {
            return Err(missing(key, &id.to_string()));
        }
        let mut results = Vec::new();
        for (key, raw) in items {
            if visible(&tx, &key, actor).is_ok() {
                results.push(verify::record(&tx, ws, &key, &raw)?);
            }
        }
        return match results.len() {
            0 => Err(denied("この署名証跡を参照する権限がありません。")),
            1 => Ok(results.remove(0)),
            _ => Ok(
                json!({"ok":true,"finalized_id":id,"valid":results.iter().all(|v|v["valid"]==true),"details":{"envelopes":results,"supported_levels":LEVELS}}),
            ),
        };
    }
    change(ws, actor, name, args, id)
}

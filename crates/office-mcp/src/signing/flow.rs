use super::{
    Result, Time, backend, db_error, invalid,
    model::{CONSENT_TEXT, CONSENT_VERSION, Envelope, Progress, Status},
    reports, source, store, verify,
};
use crate::{
    actor::Actor,
    server::{failure, store_error},
    workflow::denied,
    workspace::Workspace,
};
use office_core::snapshot;
use rusqlite::{Connection, params};
use serde_json::{Value, json};

pub(crate) fn expire(db: &Connection, ws: &Workspace, e: &mut Envelope, at: Time) -> Result<()> {
    if !e.terminal() && e.expires_at.is_some_and(|deadline| deadline <= at) {
        for signer in &mut e.signers {
            if matches!(
                signer.status,
                Progress::Pending | Progress::Notified | Progress::Viewed
            ) {
                signer.status = Progress::Expired;
            }
        }
        e.status = Status::Expired;
        e.result = Some(json!({"outcome":"expired"}));
        store::append(
            db,
            e,
            at,
            "service:workflow",
            "internal_service",
            "expired",
            json!({"expires_at":e.expires_at}),
        )?;
        store::save(db, e)?;
        super::sync_parent(db, ws, e, "service:workflow", "signing_expire")?;
    }
    Ok(())
}
fn notify(db: &Connection, e: &mut Envelope, at: Time, resend: bool) -> Result<Vec<String>> {
    let mut to = Vec::new();
    for i in 0..e.signers.len() {
        let signer = &mut e.signers[i];
        if if resend {
            !signer.status.eligible()
        } else {
            signer.status != Progress::Pending
        } {
            continue;
        }
        if !resend {
            signer.status = Progress::Notified;
        }
        let recipient = signer.actor.clone();
        store::append(
            db,
            e,
            at,
            "service:workflow",
            "internal_service",
            "notified",
            json!({"recipient":recipient,"channel":"in_app","resend":resend}),
        )?;
        to.push(recipient);
        if e.mode == "sequential" {
            break;
        }
    }
    Ok(to)
}
pub fn send_or_cancel(
    db: &Connection,
    e: &mut Envelope,
    actor: &Actor,
    name: &str,
    args: &Value,
    fingerprint: &str,
    at: Time,
) -> Result<Value> {
    if actor.id != e.created_by {
        return Err(denied("送信と取り消しは依頼者本人の操作です。"));
    }
    let cancel = matches!(name, "signing_cancel" | "workflow_cancel");
    let resend = args["resend"] == true;
    if e.terminal()
        || (!cancel
            && (if resend {
                e.status == Status::Draft
            } else {
                e.status != Status::Draft
            }))
    {
        return Err(invalid(
            "/status",
            "この状態で送信・再通知・取り消しはできません。",
        ));
    }
    let signed: Vec<_> = e
        .signers
        .iter()
        .filter(|s| s.status == Progress::Signed)
        .map(|s| s.actor.clone())
        .collect();
    let recipients: Vec<_> = if cancel {
        vec![]
    } else if resend {
        e.active().into_iter().map(str::to_owned).collect()
    } else {
        e.signers
            .iter()
            .take(if e.mode == "sequential" {
                1
            } else {
                e.signers.len()
            })
            .map(|s| s.actor.clone())
            .collect()
    };
    let file = e.signing_id.to_string();
    let binding = super::sha(
        json!([fingerprint, e.evidence.chain_hash])
            .to_string()
            .as_bytes(),
    );
    let now = at.timestamp_millis();
    let Some(token) = args["confirmation_token"].as_str() else {
        let (token, until) = snapshot::issue_confirmation(
            db,
            &file,
            &binding,
            &uuid::Uuid::new_v4().to_string(),
            now,
        )
        .map_err(store_error)?;
        let summary = if cancel {
            "署名依頼を取り消し、署名済みの記録を保存します。"
        } else {
            "指定された署名者にアプリ内通知を送ります。"
        };
        let mut v = failure("confirmation_required", summary, json!({"signing_id":file}));
        v.as_object_mut().unwrap().extend(json!({"status":"confirmation_required","confirmation_token":token,"expires_in":(until-now+999)/1000,
            "summary":summary,"diff":{"before":e.status,"action":name,"sent_to":recipients,"already_signed":signed,"reason":args["reason"]}}).as_object().unwrap().clone());
        return Ok(v);
    };
    if !snapshot::matches_confirmation(db, &file, &binding, token, now).map_err(store_error)? {
        return Err(failure(
            "confirmation_mismatch",
            "署名依頼、進捗またはトークンの期限が変わりました。",
            json!({}),
        ));
    }
    db.execute(
        "DELETE FROM confirmations WHERE file=?1 AND binding=?2",
        params![file, binding],
    )
    .map_err(db_error)?;
    if cancel {
        e.status = Status::Cancelled;
        e.result =
            Some(json!({"outcome":"cancelled","reason":args["reason"],"already_signed":signed}));
        store::append(
            db,
            e,
            at,
            &actor.id,
            actor.auth_method(),
            "cancelled",
            json!({"reason":args["reason"],"already_signed":signed,"confirmed":true}),
        )?;
        Ok(e.reply())
    } else {
        if !resend {
            e.status = Status::Sent;
            e.sent_at = Some(at);
        }
        store::append(
            db,
            e,
            at,
            &actor.id,
            actor.auth_method(),
            if resend { "resent" } else { "sent" },
            json!({"sent_to":recipients,"confirmed":true}),
        )?;
        let to = notify(db, e, at, resend)?;
        let mut v = e.reply();
        v["sent_to"] = json!(to);
        Ok(v)
    }
}
pub fn respond(
    db: &Connection,
    ws: &Workspace,
    e: &mut Envelope,
    actor: &Actor,
    args: &Value,
    at: Time,
) -> Result<Value> {
    let i = e
        .signers
        .iter()
        .position(|s| s.actor == actor.id)
        .ok_or_else(|| denied("指名された署名者本人の接続が必要です。"))?;
    if e.terminal() {
        return Err(invalid("/status", "この署名依頼は終了しています。"));
    }
    if !e.signers[i].status.eligible() {
        return Err(denied("この署名者は応答待ちではありません。"));
    }
    let action = args["response"].as_str().unwrap_or_default();
    if args["document_hash_seen"]
        .as_str()
        .is_some_and(|h| h != e.target.document_hash)
    {
        return Err(failure(
            "revision_conflict",
            "提示された PDF のハッシュが一致しません。",
            json!({"current_content_hash":e.target.document_hash,"current_revision":e.target.revision}),
        ));
    }
    if args["consent_version"]
        .as_str()
        .is_some_and(|v| v != CONSENT_VERSION)
    {
        return Err(invalid(
            "/consent_version",
            "提示中の合意文の版を指定してください。",
        ));
    }
    if (args.get("reason").is_some() && action != "decline")
        || (action != "agree"
            && (args.get("name").is_some()
                || args.get("stamp_ref").is_some()
                || args.get("consent_version").is_some()))
    {
        return Err(invalid(
            "/response",
            "応答の種類に対応する項目を指定してください。",
        ));
    }
    if action == "viewed" && e.signers[i].status == Progress::Viewed {
        return Ok(e.reply());
    }
    e.signers[i].auth_method = Some(actor.auth_method().into());
    store::append(
        db,
        e,
        at,
        &actor.id,
        actor.auth_method(),
        "authenticated",
        json!({"verified":true}),
    )?;
    if action == "decline" {
        e.signers[i].status = Progress::Declined;
        e.status = Status::Declined;
        e.result = Some(json!({"outcome":"declined","actor":actor.id,"reason":args["reason"]}));
        store::append(
            db,
            e,
            at,
            &actor.id,
            actor.auth_method(),
            "declined",
            json!({"reason":args["reason"]}),
        )?;
        return Ok(e.reply());
    }
    let pdf = source::current(ws, &e.target)?;
    if e.signers[i].status != Progress::Viewed {
        e.signers[i].status = Progress::Viewed;
        store::append(
            db,
            e,
            at,
            &actor.id,
            actor.auth_method(),
            "viewed",
            json!({"basis":"signer_acknowledgement","pdf_ref":e.target.pdf_ref}),
        )?;
    }
    if action == "viewed" {
        return Ok(e.reply());
    }
    store::append(
        db,
        e,
        at,
        &actor.id,
        actor.auth_method(),
        "agreed",
        json!({"consent_version":CONSENT_VERSION,"consent_text":CONSENT_TEXT,
        "name":args["name"],"stamp_ref":args["stamp_ref"]}),
    )?;
    e.status = Status::PartiallySigned;
    let provider = backend::for_level(&e.signers[i].level)?;
    backend::execute_and_record(provider, db, e, i, actor, at, &pdf)?;
    if e.signers.iter().all(|s| s.status == Progress::Signed) {
        if !verify::chain(db, e)?.is_empty() {
            return Err(invalid(
                "/evidence",
                "全署名の合意・証跡の一致を確認できません。",
            ));
        }
        e.status = Status::Completed;
        let prefix = format!("signing:{}/reports", e.signing_id);
        e.result = Some(
            json!({"outcome":"signed","signed_pdf_ref":e.target.pdf_ref,"final_hash":e.target.document_hash,
            "evidence_report_ref":format!("{prefix}/json"),"evidence_pdf_ref":format!("{prefix}/pdf"),
            "completion_basis":"L1_evidence_chain","cryptographic_signature":false,"timestamp":false}),
        );
        let recipients: std::collections::BTreeSet<_> = e
            .signers
            .iter()
            .map(|s| s.actor.clone())
            .chain([e.created_by.clone()])
            .collect();
        store::append(
            db,
            e,
            at,
            "service:workflow",
            "internal_service",
            "completed",
            json!({"final_hash":e.target.document_hash,
            "channel":"in_app","notified":recipients,"timestamp_token":null}),
        )?;
        reports::seal(db, ws, e)?;
    } else if e.mode == "sequential" {
        notify(db, e, at, false)?;
    }
    Ok(e.reply())
}

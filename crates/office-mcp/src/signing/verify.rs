use super::{
    Result, db_error,
    model::{CONSENT_TEXT, CONSENT_VERSION, Envelope, Progress, Status},
    sha, source, store,
};
use crate::workspace::Workspace;
use rusqlite::{Connection, OptionalExtension};
use serde_json::{Value, json};
use std::collections::BTreeMap;

fn issue(issues: &mut Vec<Value>, field: &str, actor: Option<&str>, seq: Option<u64>) {
    issues.push(json!({"field":field,"signer":actor,"seq":seq}));
}
/// Verify stored bytes in sequence order, including the materialized checkpoint
/// and the signature-ID index. Removing even the last event changes the anchor.
pub fn chain(db: &Connection, e: &Envelope) -> Result<Vec<Value>> {
    let rows = store::events(db, e.signing_id)?;
    let mut issues = Vec::new();
    let mut previous = String::new();
    let mut signatures = BTreeMap::new();
    let mut consents = BTreeMap::new();
    for (index, (seq, event)) in rows.iter().enumerate() {
        let actor = event["actor"].as_str();
        let signer = actor.filter(|a| e.signers.iter().any(|s| s.actor == *a));
        let mut check = |ok: bool, field: &str| {
            if !ok {
                issue(&mut issues, field, signer, Some(*seq));
            }
        };
        let mut body = event.clone();
        let Some(map) = body.as_object_mut() else {
            check(false, "event_json");
            continue;
        };
        let stored = map.remove("event_hash").unwrap_or(Value::Null);
        check(*seq == index as u64 + 1 && event["seq"] == *seq, "seq");
        check(event["prev_hash"] == previous, "prev_hash");
        check(stored == sha(body.to_string().as_bytes()), "event_hash");
        check(
            event["document_hash"] == e.target.document_hash,
            "document_hash",
        );
        check(
            event["signing_id"] == e.signing_id.to_string()
                && event["workflow_id"] == e.workflow_id.to_string(),
            "signing_id",
        );
        check(
            event["at"]
                .as_str()
                .is_some_and(|t| t.parse::<super::Time>().is_ok())
                && actor.is_some()
                && event["auth_method"].is_string(),
            "event_metadata",
        );
        previous = stored.as_str().unwrap_or_default().to_owned();
        let d = &event["details"];
        match event["type"].as_str() {
            Some("agreed") => {
                check(
                    signer.is_some()
                        && d["consent_version"] == CONSENT_VERSION
                        && d["consent_text"] == CONSENT_TEXT,
                    "consent_version",
                );
                consents.insert(actor.unwrap_or_default(), *seq);
            }
            Some("signed") => {
                let id = d["signature_id"].as_str().unwrap_or_default();
                let principal = actor.unwrap_or_default();
                // Earlier L1 events bind these through the outer event and envelope.
                for (field, expected) in [
                    ("signing_id", json!(e.signing_id)),
                    ("finalized_id", json!(e.target.finalized_id)),
                    ("signed_at", event["at"].clone()),
                ] {
                    check(d.get(field).is_none_or(|v| v == &expected), field);
                }

                check(consents.contains_key(principal), "agreement");
                check(d["before_hash"] == e.target.document_hash, "before_hash");
                check(d["after_hash"] == e.target.document_hash, "after_hash");
                check(
                    d["level"] == "L1"
                        && d["backend"].as_str().is_some_and(|name| !name.is_empty())
                        && d["certificate"].is_null()
                        && d["timestamp_token"].is_null(),
                    "level",
                );
                check(
                    signer.is_some()
                        && d["actor"] == event["actor"]
                        && d["auth_method"] == event["auth_method"]
                        && matches!(
                            d["auth_method"].as_str(),
                            Some("session_credential" | "local_os_user")
                        ),
                    "auth_method",
                );
                check(
                    store::contains_signature(db, id, e, principal)?,
                    "signature_id",
                );
                check(
                    signatures
                        .insert(principal, (id, &event["at"], &event["auth_method"]))
                        .is_none(),
                    "duplicate_signature",
                );
            }
            Some("completed") => check(d["final_hash"] == e.target.document_hash, "final_hash"),
            _ => {}
        }
    }
    if rows.first().is_none_or(|(_, v)| v["type"] != "created") {
        issue(&mut issues, "created", None, None);
    }
    if rows.len() as u64 != e.evidence.count || previous != e.evidence.chain_hash {
        issue(&mut issues, "chain_hash", None, None);
    }
    if rows
        .last()
        .is_none_or(|(_, v)| v["state_hash"] != e.state_hash())
    {
        issue(&mut issues, "envelope_state", None, None);
    }
    for s in &e.signers {
        let mut check = |ok: bool, field: &str| {
            if !ok {
                issue(&mut issues, field, Some(&s.actor), None);
            }
        };
        if let Some((id, at, auth)) = signatures.get(s.actor.as_str()) {
            check(s.status == Progress::Signed, "signer.status");
            check(
                s.signature_id.map(|id| id.to_string()).as_deref() == Some(*id),
                "signer.signature_id",
            );
            check(json!(s.signed_at) == **at, "signer.signed_at");
            check(json!(s.auth_method) == **auth, "signer.auth_method");
        } else {
            check(
                s.status != Progress::Signed && s.signature_id.is_none() && s.signed_at.is_none(),
                "signer.signature_id",
            );
        }
        if let Some(initial) = rows
            .first()
            .and_then(|(_, v)| v["details"]["signers"].as_array())
            .and_then(|roster| roster.iter().find(|v| v["actor"] == s.actor))
        {
            for field in ["name", "email", "order", "level"] {
                check(
                    initial[field] == json!(s)[field],
                    &format!("signer.{field}"),
                );
            }
        } else {
            check(false, "signer.actor");
        }
    }
    if e.status == Status::Completed
        && (signatures.len() != e.signers.len()
            || rows.last().is_none_or(|(_, v)| v["type"] != "completed")
            || e.result
                .as_ref()
                .is_none_or(|r| r["final_hash"] != e.target.document_hash))
    {
        issue(&mut issues, "result.final_hash", None, None);
    }
    Ok(issues)
}
/// A broken field in a checkpoint is also a verification finding. Authorization
/// uses the independently recorded participant list so malformed JSON is never a bypass.
pub fn record(db: &Connection, ws: &Workspace, key: &str, raw: &str) -> Result<Value> {
    let mut decoder = serde_json::Deserializer::from_str(raw);
    match serde_path_to_error::deserialize::<_, Envelope>(&mut decoder) {
        Ok(e) if e.signing_id.to_string() == key => run(db, ws, &e),
        read => {
            let path = read
                .err()
                .map(|e| e.path().to_string())
                .unwrap_or_else(|| "signing_id".into());
            let json = serde_json::from_str::<Value>(raw).unwrap_or_default();
            let signer = path
                .strip_prefix("signers[")
                .and_then(|s| s.split_once(']'))
                .and_then(|(i, _)| i.parse::<usize>().ok())
                .and_then(|i| json["signers"][i]["actor"].as_str());
            Ok(
                json!({"ok":true,"valid":false,"signing_id":key,"details":{"basis":"L1_evidence_chain","supported_levels":super::LEVELS,
                "cryptographic_signature":"not_applicable","timestamp":"not_applicable","issues":[{"field":path,"signer":signer,"seq":null}]}}),
            )
        }
    }
}
fn run(db: &Connection, ws: &Workspace, e: &Envelope) -> Result<Value> {
    let mut issues = Vec::new();
    let (current, canonical) = source::verification_hashes(ws, &e.target);
    if current.as_deref() != Some(&e.target.document_hash) {
        issues.push(json!({"field":"pdf.document_hash","signer":null,"seq":null,
        "expected":e.target.document_hash,"actual":current}));
    }
    if !canonical {
        issue(&mut issues, "canonical_pdf", None, None);
    }
    issues.extend(chain(db, e)?);
    let seal=db.query_row("SELECT finalized_id,final_hash,chain_hash,event_count,json_report,pdf_report,json_hash,pdf_hash FROM signing_seals WHERE signing_id=?1",
        [e.signing_id.to_string()],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?,r.get::<_,u64>(3)?,
            r.get::<_,Vec<u8>>(4)?,r.get::<_,Vec<u8>>(5)?,r.get::<_,String>(6)?,r.get::<_,String>(7)?))).optional().map_err(db_error)?;
    if let Some((id, pdf_hash, head, count, machine, pdf, machine_hash, report_hash)) = seal {
        if e.status != Status::Completed
            || id != e.target.finalized_id.to_string()
            || pdf_hash != e.target.document_hash
            || head != e.evidence.chain_hash
            || count != e.evidence.count
        {
            issue(&mut issues, "completion_seal", None, None);
        }
        if sha(&machine) != machine_hash || sha(&pdf) != report_hash {
            issue(&mut issues, "evidence_report_hash", None, None);
        }
        if !source::matches_anchor(ws, e, &machine_hash, &report_hash).unwrap_or(false) {
            issue(&mut issues, "finalized_pdf_anchor", None, None);
        }
    } else if e.status == Status::Completed {
        issue(&mut issues, "completion_seal", None, None);
    }
    let signers:Vec<_>=e.signers.iter().map(|s|json!({"actor":s.actor,"status":s.status,"signature_id":s.signature_id,"level":s.level,"auth_method":s.auth_method})).collect();
    Ok(
        json!({"ok":true,"signing_id":e.signing_id,"finalized_id":e.target.finalized_id,"status":e.status,"valid":issues.is_empty(),
        "details":{"basis":"L1_evidence_chain","supported_levels":super::LEVELS,"document_hash":e.target.document_hash,"current_pdf_hash":current,
        "final_hash":e.result.as_ref().and_then(|r|r.get("final_hash")),"cryptographic_signature":"not_applicable","timestamp":"not_applicable",
        "chain_hash":e.evidence.chain_hash,"event_count":e.evidence.count,"signers":signers,"issues":issues}}),
    )
}

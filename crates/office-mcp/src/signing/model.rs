use super::{Result, Time, invalid, new_id, source::Target, unsupported_level};
use crate::actor::human_id;
use office_core::Id;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeSet;

pub const CONSENT_VERSION: &str = "l1-ja-v1";
pub const CONSENT_TEXT: &str = "提示された確定 PDF の内容を確認し、L1 簡易サインで合意します。";
#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Draft,
    Sent,
    PartiallySigned,
    Completed,
    Declined,
    Expired,
    Cancelled,
}
#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Progress {
    Pending,
    Notified,
    Viewed,
    Signed,
    Declined,
    Expired,
}
impl Progress {
    pub fn eligible(self) -> bool {
        matches!(self, Self::Notified | Self::Viewed)
    }
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Signer {
    pub actor: String,
    pub name: String,
    pub email: String,
    pub order: u64,
    pub level: String,
    pub status: Progress,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub auth_method: Option<String>,
    pub signed_at: Option<Time>,
    pub signature_id: Option<Id>,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Evidence {
    pub r#ref: String,
    pub count: u64,
    pub chain_hash: String,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Envelope {
    pub signing_id: Id,
    pub workflow_id: Id,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub approved_hash: Option<String>,
    #[serde(flatten)]
    pub target: Target,
    pub mode: String,
    pub level_default: String,
    pub signers: Vec<Signer>,
    pub message: String,
    pub fields: Vec<Value>,
    pub status: Status,
    pub evidence: Evidence,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<Time>,
    pub created_by: String,
    pub created_at: Time,
    pub updated_at: Time,
    pub sent_at: Option<Time>,
    pub result: Option<Value>,
}
#[derive(Serialize, Deserialize)]
struct SignerSpec {
    actor: String,
    name: String,
    email: String,
    order: u64,
    level: String,
}
impl SignerSpec {
    fn pending(&self) -> Signer {
        Signer {
            actor: self.actor.clone(),
            name: self.name.clone(),
            email: self.email.clone(),
            order: self.order,
            level: self.level.clone(),
            status: Progress::Pending,
            auth_method: None,
            signed_at: None,
            signature_id: None,
        }
    }
}
#[derive(Serialize, Deserialize)]
pub struct Plan {
    signers: Vec<SignerSpec>,
    mode: String,
    level_default: String,
    message: String,
    fields: Vec<Value>,
    pub expires_at: Option<Time>,
}
impl Plan {
    pub fn includes(&self, actor: &str) -> bool {
        self.signers.iter().any(|s| s.actor == actor)
    }
    pub fn parse(plan: &Value) -> Result<Self> {
        let default = plan["level_default"].as_str().unwrap_or("L1");
        if default != "L1" {
            return Err(unsupported_level(default));
        }
        let roster = plan["signers"]
            .as_array()
            .filter(|s| !s.is_empty())
            .ok_or_else(|| invalid("/signers", "1人以上の署名者を指定してください。"))?;
        let mut signers = Vec::new();
        let mut ids = BTreeSet::new();
        let mut orders = BTreeSet::new();
        for (i, row) in roster.iter().enumerate() {
            let level = row["level"].as_str().unwrap_or(default);
            if level != "L1" {
                return Err(unsupported_level(level));
            }
            let email = row["email"].as_str().unwrap_or_default();
            let id = row["actor"]
                .as_str()
                .map(str::to_owned)
                .unwrap_or_else(|| format!("user:{email}"));
            let order = row["order"].as_u64().unwrap_or(i as u64 + 1);
            if !human_id(&id) || !ids.insert(id.clone()) || !orders.insert(order) {
                return Err(invalid(
                    &format!("/signers/{i}"),
                    "署名者には重複しない人の ID と順序を指定してください。",
                ));
            }
            signers.push(SignerSpec {
                order,
                name: row["name"].as_str().unwrap_or(&id).to_owned(),
                email: email.into(),
                actor: id,
                level: level.into(),
            });
        }
        signers.sort_by_key(|s| s.order);
        let fields = plan["fields"].as_array().cloned().unwrap_or_default();
        for field in &fields {
            let rect = &field["rect"];
            if field["page"].as_u64().is_none_or(|p| p < 1)
                || [2, 3]
                    .iter()
                    .any(|&i: &usize| rect[i].as_f64().is_none_or(|v| v <= 0.0))
            {
                return Err(invalid(
                    "/fields",
                    "署名欄には既存のページと正の幅・高さを指定してください。",
                ));
            }
        }
        Ok(Self {
            mode: plan["mode"].as_str().unwrap_or("sequential").into(),
            signers,
            level_default: default.into(),
            fields,
            message: plan["message"].as_str().unwrap_or_default().into(),
            expires_at: plan["expires_at"]
                .as_str()
                .map(str::parse)
                .transpose()
                .map_err(|e| invalid("/expires_at", e))?,
        })
    }
}
impl Envelope {
    pub fn prepare(
        target: Target,
        plan: &Plan,
        creator: &str,
        at: Time,
        parent: Option<(Id, &str)>,
    ) -> Result<Self> {
        if plan.fields.iter().any(|field| {
            field["page"]
                .as_u64()
                .is_none_or(|page| page > target.pages)
        }) {
            return Err(invalid(
                "/fields",
                "署名欄には既存のページを指定してください。",
            ));
        }
        let id = new_id()?;
        Ok(Self {
            signing_id: id,
            workflow_id: match parent {
                Some((workflow, _)) => workflow,
                None => new_id()?,
            },
            approved_hash: parent.map(|(_, hash)| hash.to_owned()),
            target,
            mode: plan.mode.clone(),
            signers: plan.signers.iter().map(SignerSpec::pending).collect(),
            level_default: plan.level_default.clone(),
            fields: plan.fields.clone(),
            message: plan.message.clone(),
            expires_at: plan.expires_at,
            status: Status::Draft,
            evidence: Evidence {
                r#ref: format!("signing:{id}/events"),
                count: 0,
                chain_hash: String::new(),
            },
            created_by: creator.to_owned(),
            created_at: at,
            updated_at: at,
            sent_at: None,
            result: None,
        })
    }
    pub fn terminal(&self) -> bool {
        matches!(
            self.status,
            Status::Completed | Status::Declined | Status::Expired | Status::Cancelled
        )
    }
    pub fn active(&self) -> Vec<&str> {
        self.signers
            .iter()
            .filter(|s| s.status.eligible())
            .map(|s| s.actor.as_str())
            .collect()
    }
    pub fn state_hash(&self) -> String {
        let mut state = json!(self);
        state.as_object_mut().unwrap().remove("evidence");
        super::sha(state.to_string().as_bytes())
    }
    pub fn reply(&self) -> Value {
        let mut v = json!(self);
        v["ok"] = json!(true);
        v["content_hash"] = json!(self.target.document_hash);
        v["details"] = json!({"supported_levels":super::LEVELS,"completion_basis":"L1_evidence_chain","cryptographic_signature":false,"timestamp":false});
        v["consent"] = json!({"version":CONSENT_VERSION,"text":CONSENT_TEXT});
        v
    }
    pub fn workflow(&self, history: Option<&[Value]>) -> Value {
        use Status::*;
        let (status, current) = match self.status {
            Draft => ("waiting", 1),
            Sent | PartiallySigned => ("waiting", 2),
            Completed => ("completed", 3),
            Declined => ("rejected", 2),
            Expired => ("expired", if self.sent_at.is_some() { 2 } else { 1 }),
            Cancelled => ("cancelled", if self.sent_at.is_some() { 2 } else { 1 }),
        };
        let steps:Vec<_>=["signing_prepare","signing_request","signing_sign","signing_verify"].into_iter().enumerate().map(|(i,name)|json!({
            "step_id":name,"title":name,"kind":if i==3{"check"}else{"action"},
            "status":if i<current || self.status==Completed{"completed"}else if i>current{"pending"}else if self.terminal(){"skipped"}else{"waiting"}
        })).collect();
        let mut v = json!({"ok":true,"graph_id":"signing","graph_version":"1","workflow_id":self.workflow_id,"thread_id":self.workflow_id,
            "signing_id":self.signing_id,"signing_status":self.status,"document_id":self.target.document_id,"finalized_id":self.target.finalized_id,
            "base_revision":self.target.revision,"revision":self.target.revision,"content_hash":self.target.document_hash,
            "created_at":self.created_at,"updated_at":self.updated_at,"deadline":self.expires_at,"initiator":self.created_by,
            "status":status,"steps":steps,"current_step":current,"payload":{"signing_id":self.signing_id,"finalized_id":self.target.finalized_id,"signers":self.signers},
            "pending":if self.terminal(){Value::Null}else{json!({"step_id":steps[current]["step_id"],"kind":"signing","title":"L1 簡易サイン",
                "document_id":self.target.document_id,"revision":self.target.revision,"content_hash":self.target.document_hash,"requested_at":self.updated_at,
                "resume_tool":if self.status==Draft{"signing_request"}else{"signing_sign"},"signing_id":self.signing_id,
                "summary":if self.status==Draft{"依頼者の送信を待っています。"}else{"指名された署名者の応答を待っています。"},
                "assignees":if self.status==Draft{vec![self.created_by.as_str()]}else{self.active()}})},
            "result":self.result,"evidence":self.evidence});
        if let Some(h) = history {
            v["history"] = json!(h);
        }
        v
    }
}

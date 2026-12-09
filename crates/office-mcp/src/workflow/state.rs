use super::{Result, denied, invalid};
use crate::actor::human_id;
use chrono::{DateTime, FixedOffset, Utc};
use office_core::Id;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashSet;

pub type Time = DateTime<Utc>;
pub const VERSION: &str = office_core::pack::APPROVAL_VERSION;

#[derive(Clone, Copy, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Graph {
    Approval,
    Finalize,
    ApprovalToSigning,
}
impl Graph {
    pub fn finalizes(self) -> bool {
        matches!(self, Self::Finalize | Self::ApprovalToSigning)
    }
}
#[derive(Clone, Copy, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    Approval,
    Finalize,
    Signing,
}
pub const SIGNING: &str = "signing";
pub const VALIDATE: &str = "validate";
pub const VERIFY: &str = "verify_hash";
pub const PDF: &str = "pdf_finalize";
pub const NOTIFY: &str = "notify";

#[derive(Clone, Copy, Default, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    #[default]
    Sequential,
    Parallel,
}
#[derive(Clone, Copy, Default, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Quorum {
    #[default]
    All,
    Any,
    Majority,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    steps: Vec<StepSpec>,
    pub deadline: Option<DateTime<FixedOffset>>,
    pub rule_set: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StepSpec {
    #[serde(default)]
    pub step_id: String,
    #[serde(default)]
    title: String,
    #[serde(default = "approval")]
    kind: String,
    pub assignees: Vec<String>,
    #[serde(default)]
    mode: Mode,
    #[serde(default)]
    quorum: Quorum,
    deadline: Option<DateTime<FixedOffset>>,
}
fn approval() -> String {
    "approval".into()
}

#[derive(Clone, Copy, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Running,
    Waiting,
    Completed,
    Rejected,
    Cancelled,
    Expired,
    Failed,
}
#[derive(Clone, Copy, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum StepStatus {
    Pending,
    Active,
    Waiting,
    Completed,
    Failed,
    Skipped,
}
#[derive(Serialize, Deserialize)]
pub struct Step {
    #[serde(flatten)]
    pub spec: StepSpec,
    status: StepStatus,
    decisions: Vec<Vote>,
}
impl Step {
    fn automatic(id: &str, kind: &str, title: &str) -> Self {
        Self {
            spec: StepSpec {
                step_id: id.into(),
                title: title.into(),
                kind: kind.into(),
                assignees: vec![],
                mode: Mode::Sequential,
                quorum: Quorum::All,
                deadline: None,
            },
            status: StepStatus::Pending,
            decisions: vec![],
        }
    }
}
#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Decision {
    Approved,
    Rejected,
    ChangesRequested,
}
#[derive(Serialize, Deserialize)]
struct Vote {
    actor: String,
    decision: Decision,
    #[serde(skip_serializing_if = "Option::is_none")]
    comment: Option<String>,
    at: Time,
    revision: u64,
    content_hash: String,
    round: u64,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Pending {
    pub kind: String,
    pub step_id: String,
    title: String,
    pub assignees: Vec<String>,
    summary: String,
    document_id: Id,
    pub revision: u64,
    pub content_hash: String,
    #[serde(default)]
    pub diff_summary: String,
    #[serde(default)]
    actions: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    signing_id: Option<Id>,
    requested_at: Time,
    #[serde(skip_serializing_if = "Option::is_none")]
    resume_tool: Option<String>,
}
#[derive(Serialize, Deserialize)]
pub struct Payload {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pack_preset: Option<Value>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub form_warnings: Vec<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signing_plan: Option<crate::signing::Plan>,
    pub round: u64,
    pub revision: u64,
    pub content_hash: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule_set: Option<String>,
}
#[derive(Serialize, Deserialize)]
pub struct State {
    pub workflow_id: Id,
    pub thread_id: Id,
    pub graph_id: Graph,
    pub graph_version: String,
    pub document_id: Id,
    pub base_revision: u64,
    pub approved_hash: Option<String>,
    pub initiator: String,
    pub status: Status,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current_stage: Option<Stage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stopped: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signing_status: Option<crate::signing::Status>,
    pub steps: Vec<Step>,
    pub current_step: usize,
    pub pending: Option<Pending>,
    pub result: Option<Value>,
    pub error: Option<Value>,
    pub created_at: Time,
    pub updated_at: Time,
    pub deadline: Option<DateTime<FixedOffset>>,
    pub payload: Payload,
}

/// Events are accumulated along with the new checkpoint, then committed together.
pub struct Events<'a> {
    pub actor: &'a str,
    pub at: Time,
    pub entries: Vec<Value>,
}
impl<'a> Events<'a> {
    pub fn new(actor: &'a str, at: Time) -> Self {
        Self {
            actor,
            at,
            entries: vec![],
        }
    }
    pub fn add(&mut self, state: &State, ty: &str, extra: Value) {
        let mut entry = json!({"workflow_id":state.workflow_id,"at":self.at,"actor":self.actor,"type":ty,
            "step_id":state.steps[state.current_step].spec.step_id,"status":state.status,
            "document_revision":state.payload.revision,"content_hash":state.payload.content_hash,"round":state.payload.round});
        if let Some(fields) = extra.as_object() {
            entry.as_object_mut().unwrap().extend(fields.clone());
        }
        self.entries.push(entry);
    }
}

impl State {
    pub fn start(
        graph: Graph,
        document_id: Id,
        revision: u64,
        hash: &str,
        params: Params,
        ev: &mut Events<'_>,
    ) -> Result<Self> {
        if params.steps.is_empty() || params.steps.len() > 100 {
            return Err(invalid(
                "/params/steps",
                "承認手順は1〜100件で指定してください。",
            ));
        }
        let mut steps = Vec::new();
        let mut ids = HashSet::new();
        if graph.finalizes() {
            ids.extend([VALIDATE, VERIFY, PDF, NOTIFY].map(String::from));
            steps.push(Step::automatic(VALIDATE, "check", "原稿の検証"));
        }
        if graph == Graph::ApprovalToSigning {
            ids.insert(SIGNING.into());
        }
        for (i, mut spec) in params.steps.into_iter().enumerate() {
            let at = format!("/params/steps/{i}");
            if spec.kind != "approval" {
                return Err(super::unsupported("今回は approval 手順に対応しています。"));
            }
            if spec.step_id.is_empty() {
                spec.step_id = format!("s{}", i + 1);
            }
            if spec.title.is_empty() {
                spec.title = format!("承認 {}", i + 1);
            }
            if spec.step_id.trim().is_empty() || !ids.insert(spec.step_id.clone()) {
                return Err(invalid(
                    &format!("{at}/step_id"),
                    "手順 ID は一意である必要があります。",
                ));
            }
            let mut distinct = HashSet::new();
            if spec.assignees.is_empty()
                || spec.assignees.len() > 1000
                || !spec
                    .assignees
                    .iter()
                    .all(|a| human_id(a) && distinct.insert(a))
            {
                return Err(invalid(
                    &format!("{at}/assignees"),
                    "重複のない人間の承認者を1〜1,000名指定してください。",
                ));
            }
            if spec.mode == Mode::Sequential && spec.quorum != Quorum::All {
                return Err(invalid(
                    &format!("{at}/quorum"),
                    "順次承認には全員の判断が必要です。",
                ));
            }
            steps.push(Step {
                spec,
                status: StepStatus::Pending,
                decisions: vec![],
            });
        }
        if graph.finalizes() {
            steps.extend([
                Step::automatic(VERIFY, "check", "承認した版との照合"),
                Step::automatic(PDF, "action", "確定 PDF の生成"),
                Step::automatic(NOTIFY, "notify", "確定の通知"),
            ]);
        }
        if graph == Graph::ApprovalToSigning {
            steps.push(Step::automatic(SIGNING, "action", "L1 署名"));
        }
        let id = Id::generate().map_err(|e| invalid("/workflow_id", e))?;
        let mut state = Self {
            workflow_id: id,
            thread_id: id,
            graph_id: graph,
            graph_version: VERSION.into(),
            document_id,
            base_revision: revision,
            approved_hash: None,
            initiator: ev.actor.into(),
            status: Status::Running,
            current_stage: (graph == Graph::ApprovalToSigning).then_some(Stage::Approval),
            signing_status: None,
            stopped: None,
            steps,
            current_step: 0,
            pending: None,
            result: (graph == Graph::ApprovalToSigning).then(|| json!({})),
            error: None,
            created_at: ev.at,
            updated_at: ev.at,
            deadline: params.deadline,
            payload: Payload {
                pack_preset: None,
                form_warnings: Vec::new(),
                signing_plan: None,
                round: 1,
                revision,
                content_hash: hash.into(),
                rule_set: params.rule_set,
            },
        };
        ev.add(&state, "started", Value::Null);
        state.validation_complete(ev);
        state.wait_for_approval("", ev);
        Ok(state)
    }
    pub fn terminal(&self) -> bool {
        !matches!(self.status, Status::Running | Status::Waiting)
    }
    fn validation_complete(&mut self, ev: &mut Events<'_>) {
        if self.graph_id.finalizes() {
            self.begin_node(VALIDATE, ev);
            self.complete_node(VALIDATE, json!({"rule_set":self.payload.rule_set}), ev);
        }
    }
    pub fn begin_node(&mut self, id: &str, ev: &mut Events<'_>) {
        let step = &mut self.steps[self.current_step];
        debug_assert_eq!(step.spec.step_id, id);
        step.status = StepStatus::Active;
        ev.add(self, "step_started", Value::Null);
    }
    pub fn complete_node(&mut self, event: &str, detail: Value, ev: &mut Events<'_>) {
        let step = &mut self.steps[self.current_step];
        debug_assert_eq!(step.spec.step_id, event);
        step.status = StepStatus::Completed;
        ev.add(self, event, detail);
        ev.add(self, "step_completed", Value::Null);
        if self.current_step + 1 < self.steps.len() {
            self.current_step += 1;
        }
    }
    pub fn approved_by(&self) -> Option<&str> {
        let mut approvals = self.steps.iter().filter(|s| s.spec.kind == "approval");
        if !approvals.clone().all(|s| s.status == StepStatus::Completed) {
            return None;
        }
        let vote = approvals.next_back()?.decisions.last()?;
        (vote.decision == Decision::Approved
            && vote.round == self.payload.round
            && Some(&vote.content_hash) == self.approved_hash.as_ref()
            && human_id(&vote.actor))
        .then_some(&vote.actor)
    }
    pub fn participant(&self, actor: &str) -> bool {
        self.initiator == actor
            || (self.signing_id().is_some()
                && self
                    .payload
                    .signing_plan
                    .as_ref()
                    .is_some_and(|p| p.includes(actor)))
            || self
                .steps
                .iter()
                .any(|s| s.spec.assignees.iter().any(|a| a == actor))
    }
    pub fn signing_id(&self) -> Option<Id> {
        self.result.as_ref()?["signing_id"].as_str()?.parse().ok()
    }
    pub fn stop_reason(&mut self, code: &str, actor: &str, reason: Value) {
        if let Some(stage) = self.current_stage {
            self.stopped = Some(json!({"stage":stage,"code":code,"actor":actor,"reason":reason}));
        }
    }
    pub fn wait_for_signing(&mut self, pending: Pending) {
        self.status = Status::Waiting;
        self.steps[self.current_step].status = StepStatus::Waiting;
        self.pending = Some(pending);
    }
    fn wait_for_approval(&mut self, diff: &str, ev: &mut Events<'_>) {
        let step = &mut self.steps[self.current_step];
        let votes: HashSet<_> = step
            .decisions
            .iter()
            .filter(|d| d.round == self.payload.round && d.decision == Decision::Approved)
            .map(|d| &d.actor)
            .collect();
        let mut assignees: Vec<_> = step
            .spec
            .assignees
            .iter()
            .filter(|a| !votes.contains(a))
            .cloned()
            .collect();
        if step.spec.mode == Mode::Sequential {
            assignees.truncate(1);
        }
        let starting = step.status == StepStatus::Pending;
        step.status = StepStatus::Waiting;
        self.pending = Some(Pending {
            kind: approval(),
            step_id: step.spec.step_id.clone(),
            title: step.spec.title.clone(),
            assignees,
            summary: "提示された版の文書を確認して判断してください。".into(),
            document_id: self.document_id,
            revision: self.payload.revision,
            content_hash: self.payload.content_hash.clone(),
            diff_summary: diff.into(),
            actions: vec!["approve".into(), "reject".into(), "request_changes".into()],
            requested_at: ev.at,
            signing_id: None,
            resume_tool: None,
        });
        if starting {
            ev.add(self, "step_started", Value::Null);
        }
        self.status = Status::Waiting;
        ev.add(self, "waiting", Value::Null);
    }
    fn wait_for_correction(&mut self, ev: &mut Events<'_>) {
        let step = &mut self.steps[self.current_step];
        step.status = StepStatus::Waiting;
        self.status = Status::Waiting;
        self.pending = Some(Pending {
            kind: "changes_requested".into(),
            step_id: step.spec.step_id.clone(),
            title: step.spec.title.clone(),
            assignees: vec![self.initiator.clone()],
            summary: "開始者の修正と再提出を待っています。".into(),
            document_id: self.document_id,
            revision: self.payload.revision,
            content_hash: self.payload.content_hash.clone(),
            diff_summary: self
                .pending
                .as_ref()
                .map(|p| p.diff_summary.clone())
                .unwrap_or_default(),
            actions: vec![],
            requested_at: ev.at,
            signing_id: None,
            resume_tool: Some("workflow_start".into()),
        });
        ev.add(self, "changes_requested", Value::Null);
    }
    pub fn ensure_reviewer(&self, actor: &str, step_id: Option<&str>) -> Result<()> {
        let p = self
            .pending
            .as_ref()
            .ok_or_else(|| invalid("/workflow_id", "このワークフローは判断を待っていません。"))?;
        if p.kind != "approval" || !p.assignees.iter().any(|a| a == actor) || !human_id(actor) {
            return Err(denied("この手順で指名された人間だけが判断できます。"));
        }
        if step_id.is_some_and(|id| id != p.step_id) {
            return Err(invalid("/step_id", "現在の承認手順と一致しません。"));
        }
        Ok(())
    }
    pub fn decide(&mut self, decision: Decision, comment: Option<&str>, ev: &mut Events<'_>) {
        self.status = Status::Running;
        self.stopped = None;
        ev.add(self, "resumed", Value::Null);
        let step = &mut self.steps[self.current_step];
        step.decisions.push(Vote {
            actor: ev.actor.into(),
            decision,
            comment: comment.map(str::to_owned),
            at: ev.at,
            revision: self.payload.revision,
            content_hash: self.payload.content_hash.clone(),
            round: self.payload.round,
        });
        ev.add(
            self,
            "decision",
            json!({"decision":decision,"comment":comment}),
        );
        match decision {
            Decision::Rejected => {
                self.finish(Status::Rejected, "rejected", json!({"reason":comment}), ev)
            }
            Decision::ChangesRequested => {
                self.stop_reason("changes_requested", ev.actor, json!(comment));
                self.wait_for_correction(ev);
            }
            Decision::Approved => {
                let step = &mut self.steps[self.current_step];
                let votes = step
                    .decisions
                    .iter()
                    .filter(|d| d.round == self.payload.round && d.decision == Decision::Approved)
                    .count();
                let required = match step.spec.quorum {
                    Quorum::All => step.spec.assignees.len(),
                    Quorum::Any => 1,
                    Quorum::Majority => step.spec.assignees.len() / 2 + 1,
                };
                if votes >= required {
                    step.status = StepStatus::Completed;
                    ev.add(self, "step_completed", Value::Null);
                    if self.current_step + 1 == self.steps.len() {
                        self.approved_hash = Some(self.payload.content_hash.clone());
                        self.finish(
                            Status::Completed,
                            "completed",
                            json!({"outcome":"approved","approved_hash":self.approved_hash}),
                            ev,
                        );
                        return;
                    }
                    self.current_step += 1;
                    if self.graph_id.finalizes()
                        && self.steps[self.current_step].spec.step_id == VERIFY
                    {
                        self.approved_hash = Some(self.payload.content_hash.clone());
                        self.pending = None;
                        if self.graph_id == Graph::ApprovalToSigning {
                            self.current_stage = Some(Stage::Finalize);
                            self.result = Some(json!({"approved_hash":self.approved_hash}));
                        }
                        ev.add(
                            self,
                            "approved",
                            json!({"approved_hash":self.approved_hash}),
                        );
                        return;
                    }
                }
                self.wait_for_approval("", ev);
            }
        }
    }
    pub fn restart_review(
        &mut self,
        revision: u64,
        hash: &str,
        resubmission: bool,
        valid: bool,
        ev: &mut Events<'_>,
    ) {
        self.status = Status::Running;
        self.payload.round += 1;
        self.payload.revision = revision;
        self.payload.content_hash = hash.into();
        self.approved_hash = None;
        if self.graph_id == Graph::ApprovalToSigning {
            if resubmission {
                self.stopped = None;
            } else {
                self.stop_reason(
                    "revision_conflict",
                    ev.actor,
                    json!({"revision":revision,"content_hash":hash}),
                );
            }
            self.current_stage = Some(Stage::Approval);
            self.result = Some(json!({}));
        }
        self.error = None;
        self.current_step = 0;
        for step in &mut self.steps {
            step.status = StepStatus::Pending;
        }
        ev.add(
            self,
            if resubmission {
                "resubmitted"
            } else {
                "document_changed"
            },
            Value::Null,
        );
        if !valid {
            self.begin_node(VALIDATE, ev);
            ev.add(self, "validation_failed", Value::Null);
            self.wait_for_correction(ev);
            return;
        }
        self.validation_complete(ev);
        self.wait_for_approval(
            if resubmission {
                "修正後の再提出"
            } else {
                "対象文書の変更を検出。新しい版で再承認が必要です。"
            },
            ev,
        );
    }
    pub fn finish(&mut self, status: Status, event: &str, result: Value, ev: &mut Events<'_>) {
        self.status = status;
        if status != Status::Failed {
            self.error = None;
        }
        self.pending = None;
        if self.current_stage.is_some() {
            if status != Status::Completed {
                let error = self.error.as_ref();
                let code = error
                    .and_then(|e| e["code"].as_str())
                    .unwrap_or(event)
                    .to_owned();
                let reason = result
                    .get("reason")
                    .filter(|r| !r.is_null())
                    .or(error)
                    .cloned()
                    .unwrap_or_else(|| json!(event));
                self.stop_reason(&code, ev.actor, reason);
            }
            self.result
                .get_or_insert_with(|| json!({}))
                .as_object_mut()
                .unwrap()
                .extend(result.as_object().unwrap().clone());
        } else {
            self.result = Some(result);
        }
        for step in &mut self.steps {
            match step.status {
                StepStatus::Completed => {}
                StepStatus::Active | StepStatus::Waiting
                    if matches!(status, Status::Rejected | Status::Failed) =>
                {
                    step.status = StepStatus::Failed
                }
                _ => step.status = StepStatus::Skipped,
            }
        }
        ev.add(self, event, Value::Null);
    }
    pub fn expire_if_due(&mut self, ev: &mut Events<'_>) -> bool {
        if !self.terminal()
            && self.signing_id().is_none()
            && self.deadline.is_some_and(|d| d <= ev.at)
        {
            self.finish(Status::Expired, "expired", json!({"outcome":"expired"}), ev);
            true
        } else {
            false
        }
    }
}

use super::state::{Decision, Events, Graph, State, Status, Time};
use office_core::Id;
use serde_json::{Value, json};

fn at(s: &str) -> Time {
    s.parse().unwrap()
}
fn fixture(deadline: Option<Time>, events: &mut Events<'_>) -> State {
    let params = serde_json::from_value(json!({"deadline":deadline,
        "steps":[{"step_id":"first","assignees":["user:one","user:two"]}]}))
    .unwrap();
    State::start(
        Graph::Approval,
        Id::generate().unwrap(),
        3,
        "sha256:example",
        params,
        events,
    )
    .unwrap()
}

#[test]
fn checkpoints_conform_to_the_shared_schema_including_decisions_and_terminals() {
    let schema: Value =
        serde_json::from_str(include_str!("../../../../docs/schemas/workflow-state.json")).unwrap();
    let validator = jsonschema::options()
        .should_validate_formats(true)
        .build(&schema)
        .unwrap();
    let check = |state: &State| {
        let v = json!(state);
        validator.validate(&v).unwrap();
        let restored: State = serde_json::from_value(v.clone()).unwrap();
        assert_eq!(v, json!(restored));
        assert_eq!(v["thread_id"], v["workflow_id"]);
    };
    let now = at("2026-11-29T12:00:00Z");
    let mut owner = Events::new("user:owner", now);
    let mut alice = Events::new("user:one", now);
    let mut bob = Events::new("user:two", now);
    let mut state = fixture(None, &mut owner);
    check(&state);
    state.decide(
        Decision::ChangesRequested,
        Some("追記してください"),
        &mut alice,
    );
    check(&state);
    state.restart_review(4, "sha256:revised", true, true, &mut owner);
    state.decide(Decision::Approved, None, &mut alice);
    check(&state);
    state.decide(Decision::Approved, Some("確認済み"), &mut bob);
    check(&state);
    assert_eq!(state.approved_hash.as_deref(), Some("sha256:revised"));
    let mut rejected = fixture(None, &mut owner);
    rejected.decide(Decision::Rejected, Some("理由"), &mut alice);
    check(&rejected);
    for (status, event) in [(Status::Cancelled, "cancelled"), (Status::Failed, "failed")] {
        let mut st = fixture(None, &mut owner);
        st.finish(status, event, json!({"outcome":event}), &mut owner);
        check(&st);
    }
}

#[test]
fn an_elapsed_deadline_emits_one_final_event() {
    let deadline = at("2026-11-29T12:00:05Z");
    let mut owner = Events::new("user:owner", at("2026-11-29T12:00:00Z"));
    let mut st = fixture(Some(deadline), &mut owner);
    assert!(!st.terminal());
    let mut clock = Events::new("service:workflow", deadline);
    assert!(st.expire_if_due(&mut clock));
    assert!(!st.expire_if_due(&mut clock));
    assert_eq!(clock.entries.len(), 1);
    assert_eq!(clock.entries[0]["actor"], "service:workflow");
    assert!(st.pending.is_none() && st.result.is_some() && st.terminal());
}

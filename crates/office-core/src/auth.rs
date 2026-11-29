//! Fixed principal kinds shared by MCP and any future approval entry point.
//! Caller authentication belongs to the transport. A role cannot turn an agent
//! or workflow service into a human reviewer.
pub fn actor_kind(id: &str) -> &'static str {
    let named = |prefix| {
        id.strip_prefix(prefix)
            .is_some_and(|v| !v.is_empty() && !v.chars().any(char::is_whitespace))
    };
    if named("user:")
        || id
            .strip_prefix("uid:")
            .is_some_and(|v| v.parse::<u32>().is_ok())
    {
        "human"
    } else if named("agent:") {
        "agent"
    } else if matches!(id, "service:workflow" | "workflow-service") {
        "service"
    } else if named("plugin:") {
        "plugin"
    } else {
        "unknown"
    }
}
pub fn human_id(id: &str) -> bool {
    actor_kind(id) == "human"
}

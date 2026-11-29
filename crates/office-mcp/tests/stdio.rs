use std::{path::Path, process::Command};

fn scenario(case: &str) {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/stdio.py");
    let result = Command::new("python3")
        .arg(script)
        .arg(case)
        .arg(env!("CARGO_BIN_EXE_office-mcp"))
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}{}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
}
#[test]
fn discover_and_read_three_formats() {
    scenario("discovery");
}
#[test]
fn edit_move_confirm_delete_and_replay_blocks() {
    scenario("document_changes");
}
#[test]
fn update_typed_rows_and_layout_then_confirm_deletion() {
    scenario("sheet_changes");
}
#[test]
fn concurrent_clients_and_external_saves_use_snapshot_numbers() {
    scenario("conflicts");
}
#[test]
fn size_ranges_pagination_and_batch_limits() {
    scenario("limits");
}
#[cfg(unix)]
#[test]
fn workspace_scope_actor_and_schema_validation() {
    scenario("boundaries");
}

#[test]
fn web_and_mcp_share_every_saved_snapshot() {
    scenario("web_snapshots");
}

#[test]
fn computed_table_values_are_exact_and_read_only() {
    scenario("computed_table");
}

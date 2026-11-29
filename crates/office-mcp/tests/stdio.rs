use std::{path::Path, process::Command};

fn scenario(case: &str) {
    let (script, case) = case
        .strip_prefix("forms/")
        .map_or(("stdio.py", case), |c| ("forms_stdio.py", c));
    let script = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join(script);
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

#[test]
fn generate_validate_and_render_an_invoice() {
    scenario("forms/worksheet");
}
#[test]
fn generate_a_letter_and_reject_incomplete_inputs_atomically() {
    scenario("forms/letters_and_failures");
}
#[test]
fn validate_existing_invoices_and_append_typed_rows() {
    scenario("forms/existing_invoices");
}
#[test]
fn simultaneous_generation_replays_one_document() {
    scenario("forms/concurrent_creation");
}

#[test]
fn one_template_renders_all_three_declared_rounding_methods() {
    scenario("forms/rounding_templates");
}

#[cfg(unix)]
#[test]
fn generated_and_updated_documents_inherit_template_permissions() {
    scenario("forms/document_modes");
}

#[test]
fn generate_and_validate_rich_invoice_fields() {
    scenario("forms/rich_invoice");
}

#[test]
fn a_generation_key_is_required_for_idempotent_retries() {
    scenario("forms/required_generation_key");
}

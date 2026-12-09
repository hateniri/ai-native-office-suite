use std::{path::Path, process::Command};

fn scenario(case: &str) {
    let (script, case) = match case.split_once('/') {
        Some(("plugin", case)) => ("plugin_stdio.py", case),
        Some(("registry", case)) => ("plugin_registry_stdio.py", case),
        Some(("hardening", case)) => ("plugin_hardening_stdio.py", case),
        Some(("rows", case)) => ("plugin_row_stdio.py", case),
        Some(("composite", case)) => ("composite_stdio.py", case),
        Some(("signing", case)) => ("signing_stdio.py", case),
        Some(("pack", case)) => ("pack_stdio.py", case),
        Some(("forms", case)) => ("forms_stdio.py", case),
        Some(("finalize", case)) => ("finalize_stdio.py", case),
        Some(("workflow", case)) => ("workflow_stdio.py", case),
        _ => ("stdio.py", case),
    };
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

fn startup_command(workspace: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_office-mcp"));
    command
        .arg("--workspace")
        .arg(workspace)
        .env_remove("OFFICE_PDF_BACKEND")
        .env_remove("OFFICE_PDFA_SRGB_ICC")
        .env_remove("OFFICE_MCP_TOKEN");
    command
}

fn assert_startup_error(command: &mut Command, message: &str) {
    let result = command.output().unwrap();
    assert_eq!(result.status.code(), Some(1));
    assert!(result.stdout.is_empty());
    assert_eq!(
        String::from_utf8_lossy(&result.stderr),
        format!("{message}\n")
    );
}

#[test]
fn retired_pdf_backend_is_rejected_before_serving_the_workspace() {
    let root = tempfile::tempdir().unwrap();
    assert_startup_error(
        startup_command(root.path()).env("OFFICE_PDF_BACKEND", "legacy"),
        "legacy PDF 経路は廃止されました。krilla を指定してください。",
    );
    assert!(std::fs::read_dir(root.path()).unwrap().next().is_none());
}

#[test]
fn workspace_startup_errors_identify_the_requested_path() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("absent workspace");
    let mut command = startup_command(&path);
    let cause = path.canonicalize().unwrap_err();
    assert_startup_error(&mut command, &format!("{}: {cause}", path.display()));
    assert!(!path.exists());

    std::fs::write(&path, []).unwrap();
    assert_startup_error(
        &mut command,
        &format!(
            "{}: ワークスペースのディレクトリを指定してください。",
            path.display()
        ),
    );
}

#[test]
fn credential_startup_error_identifies_the_account_file() {
    let root = tempfile::tempdir().unwrap();
    let accounts = root
        .path()
        .canonicalize()
        .unwrap()
        .join(".office-actors.json");
    assert_startup_error(
        startup_command(root.path()).env("OFFICE_MCP_TOKEN", "invalid"),
        &format!("{}: 接続資格情報を確認できません。", accounts.display()),
    );
}

#[test]
fn empty_icc_stops_startup() {
    let root = tempfile::tempdir().unwrap();
    let cause = std::fs::metadata("").unwrap_err();
    assert_startup_error(
        startup_command(root.path()).env("OFFICE_PDFA_SRGB_ICC", ""),
        &format!("OFFICE_PDFA_SRGB_ICC (): {cause}"),
    );
    assert!(std::fs::read_dir(root.path()).unwrap().next().is_none());
}

#[test]
fn mismatched_icc_fails_before_mcp_initialization() {
    scenario("finalize/mismatched_startup_icc");
}

#[test]
fn matching_icc_starts_and_finalizes() {
    scenario("finalize/matching_startup_icc");
}

#[test]
fn unset_icc_starts_and_finalizes() {
    scenario("finalize/unset_startup_icc");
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
fn empty_attrs_in_document_edits_preserve_legacy_blocks() {
    scenario("empty_attrs_in_document_edit");
}
#[test]
fn empty_attrs_in_rich_cells_survive_a_second_mcp_edit() {
    scenario("empty_attrs_in_rich_cells");
}
#[test]
fn editing_and_generating_packages_publish_the_canonical_main_hash() {
    scenario("package_edits");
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

#[test]
fn workflow_sequential_assignments_and_audit() {
    scenario("workflow/sequential");
}
#[test]
fn workflow_parallel_quorums_and_concurrent_votes() {
    scenario("workflow/parallel");
}
#[test]
fn workflow_changed_document_requires_new_votes() {
    scenario("workflow/changed_document");
}
#[test]
fn workflow_rejection_is_final_and_retains_its_reason() {
    scenario("workflow/rejected");
}
#[test]
fn workflow_changes_can_be_resubmitted_with_the_same_id() {
    scenario("workflow/changes");
}
#[test]
fn workflow_survives_an_interrupted_process() {
    scenario("workflow/restart");
}
#[test]
fn workflow_binds_human_authority_to_the_stdio_session() {
    scenario("workflow/authority");
}
#[test]
fn workflow_cancellation_checks_actor_and_preview() {
    scenario("workflow/cancel");
}
#[test]
fn workflow_terminals_and_supported_graphs() {
    scenario("workflow/terminal_and_scope");
}
#[test]
fn workflow_checkpoint_audit_and_receipt_commit_together() {
    scenario("workflow/atomic_checkpoint");
}

#[test]
fn finalize_creates_one_verified_archive() {
    scenario("finalize/happy");
}

#[test]
fn finalize_requires_a_winning_human_decision() {
    scenario("finalize/unapproved");
}

#[test]
fn finalize_checks_the_file_again_after_final_approval() {
    scenario("finalize/changed");
}

#[test]
fn finalize_resumes_a_wait_and_recovers_committed_pdf_bytes() {
    scenario("finalize/restart");
}

#[test]
fn finalize_rejects_agent_service_and_unassigned_humans() {
    scenario("finalize/authority");
}

#[test]
fn finalize_deduplicates_concurrent_starts_and_actions() {
    scenario("finalize/replay");
}

#[test]
fn krilla_finalizes_approved_invoices_and_reports_unsupported_documents() {
    scenario("finalize/krilla_invoice");
}

#[test]
fn finalize_validates_invoices_and_reuses_resubmission() {
    scenario("finalize/forms");
}

#[test]
fn finalize_rolls_back_artifact_and_resumes_the_durable_vote() {
    scenario("finalize/recover_action");
}

#[test]
fn finalize_preserves_the_existing_missing_original_policy() {
    scenario("finalize/original_lost_after_approval");
}

#[test]
fn finalize_restores_verified_slide_pdf_without_overwriting_other_files() {
    scenario("finalize/slides");
}

#[cfg(unix)]
#[test]
fn finalize_rejects_a_writerless_fifo_and_retries_the_same_approval() {
    scenario("finalize/fifo_at_finalize");
}

#[cfg(all(target_os = "linux", target_env = "gnu"))]
#[test]
fn finalize_rejects_an_external_edit_after_rendering_over_stdio() {
    scenario("finalize/changed_after_render");
}

#[test]
fn finalize_rejects_invalid_profiles_and_retries_the_same_approval() {
    scenario("finalize/invalid_icc_at_finalize");
}

#[test]
fn finalize_validates_structure_and_preserves_the_authors_metadata() {
    scenario("finalize/structure");
}

#[test]
fn finalize_audits_renderer_failures_and_retries_the_same_action() {
    scenario("finalize/converter_retry");
}

#[test]
fn l1_completes_with_the_same_pdf_and_two_verifiable_reports() {
    scenario("signing/sequential");
}

#[test]
fn signing_requires_a_finalized_pdf_and_supported_levels() {
    scenario("signing/source");
}

#[test]
fn parallel_signers_share_one_workflow_checkpoint() {
    scenario("signing/parallel");
}

#[test]
fn signing_decline_retains_the_reason_and_prior_signatures() {
    scenario("signing/decline");
}

#[test]
fn signing_requests_already_expired_when_prepared_cannot_be_sent() {
    scenario("signing/expired_on_prepare");
}

#[test]
fn signing_roles_and_two_phase_cancellation_bind_to_current_progress() {
    scenario("signing/authority");
}

#[test]
fn signing_verify_identifies_modified_missing_and_reordered_evidence() {
    scenario("signing/tamper");
}

#[test]
fn signing_survives_restarts_and_deduplicates_concurrent_responses() {
    scenario("signing/restart");
}

#[test]
fn signing_evidence_outlives_document_deletion() {
    scenario("signing/retention");
}

#[test]
fn signing_rolls_back_evidence_when_the_completion_seal_cannot_commit() {
    scenario("signing/commit");
}

#[test]
fn verification_is_read_only_and_locates_invalid_signer_metadata() {
    scenario("signing/checkpoint");
}

#[test]
fn interrupted_signing_store_creation_preserves_existing_workflows() {
    scenario("signing/initialize");
}

#[test]
fn plugin_discovery_and_document_block_count() {
    scenario("plugin/discovery");
}

#[test]
fn plugin_registry_publishes_definitions_across_stdio_sessions() {
    scenario("registry/publication");
}
#[test]
fn plugin_registry_enforces_namespaces_and_identifier_limits() {
    scenario("registry/namespaces");
}
#[test]
fn plugin_registry_requires_common_contracts_and_revision_schema() {
    scenario("registry/contracts");
}
#[test]
fn plugin_registry_rejects_collisions_and_incomplete_manifests_atomically() {
    scenario("registry/collisions");
}
#[test]
fn plugin_registry_binds_registration_and_removal_to_humans() {
    scenario("registry/authority");
}
#[test]
fn plugin_registry_empty_discovery_matches_the_baseline() {
    scenario("registry/empty");
}
#[test]
fn plugin_registry_serializes_writers_and_rolls_back_with_audit() {
    scenario("registry/concurrent");
}
#[test]
fn plugin_registry_reads_only_explicit_local_manifests() {
    scenario("registry/local_files");
}

#[test]
fn plugin_hardening_preserves_spelling_and_rejects_case_duplicates_atomically() {
    scenario("hardening/registered");
}

#[test]
fn plugin_hardening_serializes_case_variant_registrations() {
    scenario("hardening/concurrent");
}

#[test]
fn plugin_hardening_rejects_case_conflicts_between_registration_and_bundles() {
    scenario("hardening/both_sources");
}

#[test]
fn plugin_hardening_checks_bundled_files_and_retains_removals() {
    scenario("hardening/bundled_files");
}

#[test]
fn plugin_hardening_keeps_core_and_healthy_plugins_callable_during_quarantine() {
    scenario("hardening/quarantine");
}

#[test]
fn plugin_hardening_recovers_even_from_unreadable_saved_manifests() {
    scenario("hardening/malformed");
}

#[test]
fn plugin_hardening_resolves_legacy_collisions_without_losing_rows() {
    scenario("hardening/legacy");
}

#[test]
fn plugin_hardening_preserves_empty_registry_and_three_fixture_hashes() {
    scenario("hardening/empty_workspace");
}

#[test]
fn plugin_row_isolation_keeps_a_blob_id_separate_from_the_same_text_id() {
    scenario("rows/blob_id");
}

#[test]
fn plugin_row_isolation_binds_confirmation_to_the_exact_stored_row() {
    scenario("rows/confirmation_binding");
}

#[test]
fn plugin_row_isolation_handles_unreadable_text_generation_and_source() {
    scenario("rows/columns");
}

#[test]
fn plugin_row_isolation_preserves_damaged_bundled_rows_while_importing_others() {
    scenario("rows/bundled_columns");
}

#[test]
fn plugin_row_isolation_repairs_a_bundled_manifest_from_its_valid_file() {
    scenario("rows/bundled_repair");
}

#[test]
fn plugin_row_isolation_returns_to_empty_registry_and_golden_hashes() {
    scenario("rows/empty_registry");
}

#[test]
fn plugin_row_audit_records_readable_ids_from_generation_and_source_rows() {
    scenario("rows/audit_readable");
}

#[test]
fn plugin_row_audit_keeps_unreadable_ids_null_and_tracks_each_reference() {
    scenario("rows/audit_unreadable");
}

#[test]
fn plugin_row_audit_records_denied_targets_by_argument_and_reference_format() {
    scenario("rows/audit_denied_selectors");
}

#[test]
fn plugin_row_audit_keeps_numeric_ids_distinct_from_text() {
    scenario("rows/audit_numeric_ids");
}

#[test]
fn plugin_row_audit_preserves_json_id_types_and_counts_integers_separately() {
    scenario("rows/audit_non_string_ids");
}

#[test]
fn plugin_row_audit_separates_boolean_ids_from_integers_in_numeric_searches() {
    scenario("rows/audit_bool_int_ids");
}

#[test]
fn plugin_row_audit_numeric_search_matches_floats_and_excludes_numeric_strings() {
    scenario("rows/audit_float_string_ids");
}

#[test]
fn plugin_row_audit_preserves_number_spellings_and_hashes_and_counts_negative_ids() {
    scenario("rows/audit_number_spellings");
}

#[test]
fn plugin_row_audit_groups_serialized_exponents_and_distinguishes_negative_zero() {
    scenario("rows/audit_serialized_numbers");
}

#[test]
fn plugin_row_audit_distinguishes_integer_limits_and_underflow_from_extracted_values() {
    scenario("rows/audit_number_limits");
}

#[test]
fn plugin_row_audit_preserves_wide_integers_that_round_to_the_same_sql_value() {
    scenario("rows/audit_wide_integers");
}

#[test]
fn plugin_row_audit_integer_search_at_i64_min_matches_rounded_neighbors() {
    scenario("rows/audit_i64_min_search");
}

#[test]
fn plugin_row_audit_numeric_search_at_two_to_the_64th_separates_real_spellings() {
    scenario("rows/audit_u64_real_search");
}

#[test]
fn plugin_row_audit_keeps_i64_max_separate_from_rounded_integers_above_it() {
    scenario("rows/audit_i64_max_search");
}

#[test]
fn plugin_row_audit_separates_integer_and_real_spellings_at_negative_two_to_the_64th() {
    scenario("rows/audit_negative_two_to_64_search");
}

#[test]
fn plugin_row_audit_real_spellings_of_i64_max_match_two_to_the_63rd() {
    scenario("rows/audit_i64_max_real_search");
}

#[test]
fn plugin_row_audit_real_spellings_of_i64_min_match_the_minimum() {
    scenario("rows/audit_i64_min_real_search");
}

#[test]
fn plugin_row_audit_rounds_nearby_real_ids_at_i64_limits() {
    scenario("rows/audit_near_i64_real_search");
}

#[test]
fn plugin_row_audit_finds_normalized_exponents_at_i64_limits() {
    scenario("rows/audit_i64_exponent_normalization");
}

#[test]
fn plugin_row_audit_preserves_leading_zeros_in_exponents() {
    scenario("rows/audit_exponent_leading_zero");
}

#[test]
fn plugin_row_audit_records_both_selectors_on_preview_and_confirm() {
    scenario("rows/audit_combined_selectors");
}

#[test]
fn plugin_row_audit_tracks_a_missing_negative_row_reference() {
    scenario("rows/audit_negative_row_ref");
}

#[test]
fn plugin_row_audit_preserves_empty_discovery_and_fixture_hashes_after_restart() {
    scenario("rows/audit_empty");
}

#[test]
fn plugin_rejects_reserved_names_and_core_collisions() {
    scenario("plugin/namespaces");
}

#[test]
fn plugin_isolates_invalid_manifests_and_reports_schema_failures() {
    scenario("plugin/invalid");
}

#[test]
fn plugin_with_duplicate_names_or_ids_has_no_partial_registration() {
    scenario("plugin/duplicates");
}

#[test]
fn plugin_empty_registry_preserves_builtin_discovery_and_document_metadata() {
    scenario("plugin/empty");
}

#[test]
fn plugin_restart_loads_a_stable_workspace_registry() {
    scenario("plugin/restart");
}

#[test]
fn plugin_enforces_actor_access_and_persists_each_execution_outcome() {
    scenario("plugin/auditing");
}

#[test]
fn plugin_audits_output_and_storage_failures_without_terminating_stdio() {
    scenario("plugin/failures");
}

#[test]
fn composite_finishes_with_two_l1_signatures() {
    scenario("composite/happy");
}

#[test]
fn composite_propagates_rejection_and_correction() {
    scenario("composite/reject");
}

#[test]
fn composite_requires_reapproval_after_a_source_edit() {
    scenario("composite/changed");
}

#[test]
fn composite_records_the_declining_signer_and_reason() {
    scenario("composite/decline");
}

#[test]
fn composite_expires_parent_and_envelope_together() {
    scenario("composite/expiry");
}

#[test]
fn composite_enforces_participants_and_initiator_only_cancellation() {
    scenario("composite/authority");
}

#[test]
fn composite_recovers_stages_and_deduplicates_replays() {
    scenario("composite/restart");
}

#[test]
fn composite_rejects_unbound_targets_and_unsupported_levels() {
    scenario("composite/prerequisites");
}

#[test]
fn composite_checks_the_original_again_before_preparing_signatures() {
    scenario("composite/handoff_conflict");
}

#[test]
fn composite_preserves_the_finalization_error_and_retries() {
    scenario("composite/renderer");
}

#[test]
fn composite_commits_parent_and_signing_evidence_together() {
    scenario("composite/atomic");
}

#[test]
fn registered_delegation_survives_updates_removal_and_review() {
    scenario("pack/delegation");
}

#[test]
fn damaged_registration_is_listed_but_only_healthy_templates_can_be_used() {
    scenario("pack/corruption");
}

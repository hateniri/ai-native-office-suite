use std::process::Command;

fn verify(scenario: &str) {
    let directory = tempfile::tempdir().unwrap();
    let result = Command::new("python3")
        .arg("-B")
        .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/report.py"))
        .args([env!("CARGO_BIN_EXE_xlsx2report"), scenario])
        .arg(directory.path())
        .output()
        .expect("python3 is required for the report acceptance tests");
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
fn all_fifteen_reports_reconcile_with_saved_artifacts_and_repeat_byte_for_byte() {
    verify("fixtures");
}

#[test]
fn mixed_directory_and_single_file_preserve_failures_and_isolate_critical_errors() {
    verify("mixed");
}

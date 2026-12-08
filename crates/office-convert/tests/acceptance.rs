// The oracle uses Python's standard ZIP and XML readers. Exercise the shipped
// executable in a fresh process, including diagnostics, exit status and output bytes.
use std::process::Command;

fn scenario(name: &str) {
    let result = Command::new("python3")
        .arg("-B")
        .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/acceptance.py"))
        .args([env!("CARGO_BIN_EXE_xlsx2ir"), name])
        .arg(office_convert::MAX_EXPANDED_BYTES.to_string())
        .output()
        .expect("python3 is required for the independent OOXML oracle");
    assert!(
        result.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
    print!("{}", String::from_utf8_lossy(&result.stdout));
}

#[test]
fn six_forms_against_independent_source_and_manifests() {
    scenario("forms");
}
#[test]
fn strict_strings_styles_dates_layout_and_shared_formulas() {
    scenario("spreadsheet");
}
#[test]
fn cell_style_precedence_with_omitted_and_explicit_s() {
    scenario("cell_style_precedence");
}
#[test]
fn embedded_images_and_structured_warnings() {
    scenario("drawings");
}
#[test]
fn known_unconverted_parts_keep_specific_warning_codes_and_paths() {
    scenario("field_parts");
}
#[test]
fn invalid_packages_and_xml_are_errors() {
    scenario("errors");
}
#[test]
fn expanded_size_limit_includes_unused_parts() {
    scenario("limit");
}
#[test]
fn fifty_thousand_rows_with_bounded_memory() {
    scenario("large");
}

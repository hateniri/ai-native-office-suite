use std::{path::Path, process::Command};

#[test]
fn reads_each_fixture_with_its_canonical_digest() {
    for (name, count) in [
        ("weekly-report.jmd", "blocks: 26"),
        ("invoice.jsheet", "sheets: 2"),
        ("proposal.jslide", "slides: 2"),
    ] {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/fixtures")
            .join(name);
        let doc = office_core::load(&std::fs::read(&path).unwrap()).unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_office-inspect"))
            .arg(path)
            .output()
            .unwrap();
        assert!(output.status.success());
        assert!(output.stderr.is_empty());
        let stdout = String::from_utf8(output.stdout).unwrap();
        let hex = office_core::content_hash(&doc)
            .unwrap()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>();
        for expected in [
            format!("format: {}", doc.format().name()),
            format!("title: {}", doc.meta().title),
            format!("id: {}", doc.id()),
            format!("content_hash: sha256:{hex}"),
            count.into(),
        ] {
            assert!(stdout.lines().any(|line| line == expected));
        }
    }
}

#[test]
fn invalid_arguments_and_unreadable_files_report_failure() {
    let exe = env!("CARGO_BIN_EXE_office-inspect");
    assert_eq!(Command::new(exe).output().unwrap().status.code(), Some(2));
    let output = Command::new(exe)
        .arg("no-such-office-file")
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(
        String::from_utf8(output.stderr)
            .unwrap()
            .contains("no-such-office-file")
    );
}

use std::{path::Path, process::Command};

#[test]
fn reads_each_fixture_with_its_canonical_digest() {
    for (name, count, hex) in [
        (
            "weekly-report.jmd",
            "blocks: 26",
            "c7a21cc7a9bec37de6639f963d4a074768a692630d7034c83ff8bb9467f2d435",
        ),
        (
            "invoice.jsheet",
            "sheets: 2",
            "9ab5073ec4a2ff5a7910d078f31d9952364e569937adcc943bf2d34540277bff",
        ),
        (
            "proposal.jslide",
            "slides: 2",
            "bf2d0818afe814b33129434471e21ed853b7a0e3227bec1f0b9869c3311dd21b",
        ),
        (
            "legacy/embeds.jslide",
            "blocks: 6",
            "b13f85c51f7f6a7a8071f27c7999035b18bad724496b12bc72dfbf8840d64c22",
        ),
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

//! 115-B stage 2 uses the same PDF timing boundary as B-1.
use super::b1;

#[test]
fn l4_exact() {
    b1::render("l4_exact", 1, 10_000, 5_000);
}

#[test]
fn l4_record() {
    b1::render("l4_record", 1, 5_000, 5_000);
}

#[test]
fn jsheet_100() {
    super::b0::measure("jsheet_100");
}

#[test]
fn jslide_100() {
    super::b0::measure("jslide_100");
}

#[test]
fn jmd_100() {
    super::b0::measure("jmd_100");
}

use super::b0::start;
use office_core::{load, save, snapshot::digest};
use serde_json::json;
use std::{env, fs, path::PathBuf};

#[test]
fn jsheet_200() {
    super::b0::measure("jsheet_200");
}

#[test]
fn jslide_1000() {
    super::b0::measure("jslide_1000");
}

fn rejected(case: &str, ext: &str) {
    let path = PathBuf::from(env::var_os("B0_INPUTS").unwrap()).join(format!("{case}.{ext}"));
    let audit = PathBuf::from(env::var_os("B0_AUDIT").unwrap());
    let (sample, rss) = start(case, "open");
    let bytes = fs::read(&path).unwrap();
    let error = load(&bytes).expect_err("an over-limit input was accepted");
    let message = error.to_string();
    sample.finish(
        message.len(),
        json!({"start_rss_bytes":rss,"rejected":true}),
    );
    assert!(!error.location.is_empty() && !error.message.is_empty());
    let input = digest(&bytes);
    assert_eq!(input, digest(&fs::read(path).unwrap()));
    let check = json!({"case":case,"input_sha256":input, "location":error.location, "message":error.message});
    fs::write(audit.join(format!("{case}.json")), check.to_string()).unwrap();
}

macro_rules! excess {
    ($($case:ident: $ext:literal),+) => { $(#[test] fn $case(){rejected(stringify!($case), $ext);})+ };
}
excess!(l1_over:"jsheet",l2_over:"jsheet",l3_over:"jslide",l4_over:"jslide",
    l5_header:"jslide",l6_over:"jslide",l7_zip:"jsheet");

#[test]
fn l6_exact() {
    let case = "l6_exact";
    let source = PathBuf::from(env::var_os("B0_INPUTS").unwrap()).join("l6_exact.jslide");
    let dir = tempfile::tempdir().unwrap();
    let saved = dir.path().join("saved.jslide");
    let (sample, rss) = start(case, "open");
    let bytes = fs::read(&source).unwrap();
    let doc = load(&bytes).unwrap();
    sample.finish(bytes.len(), json!({"start_rss_bytes":rss}));
    let input = digest(&bytes);
    drop(bytes);
    let (sample, rss) = start(case, "save");
    let output = save(&doc, doc.save_mode()).unwrap();
    fs::write(&saved, &output).unwrap();
    sample.finish(output.len(), json!({"start_rss_bytes":rss}));
    let (sample, rss) = start(case, "reload");
    let copy = fs::read(&saved).unwrap();
    assert_eq!(copy, output);
    let reopened = load(&copy).unwrap();
    assert_eq!(doc, reopened);
    assert_eq!(doc.package(), reopened.package());
    sample.finish(
        copy.len(),
        json!({"start_rss_bytes":rss,"matched":true,"revision":digest(&copy)}),
    );
    drop((doc, reopened, copy, output));
    assert_eq!(digest(&fs::read(&source).unwrap()), input);
    dir.close().unwrap();
    b1::render(case, 8, 10_000, 5_000);
}

#[test]
fn l6_reuse() {
    b1::render("l6_reuse", 8, 10_000, 5_000);
}

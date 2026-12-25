//! Inventory checks only. No call to the product or to a server.
use std::process::Command;

fn check(mode: &str) {
    // TOML decoding belongs to the inventory checker, not to the byte generator.
    let status = Command::new("python3")
        .args([
            "-I",
            "tests/catalog.py",
            mode,
            env!("CARGO_BIN_EXE_stress-gen"),
        ])
        .status()
        .expect("Python 3.11+ with tomllib is required");
    assert!(status.success(), "catalog check {mode} failed: {status}");
}

#[test]
fn inventory_and_coverage() {
    check("inventory");
}

#[test]
fn generated_bytes_and_limits() {
    check("replay");
}

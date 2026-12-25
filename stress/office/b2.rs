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

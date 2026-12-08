//! Differential test of read_xlsx against an independent interpretation of the same OOXML parts.
#[path = "differential/formula.rs"]
mod formula;
#[path = "differential/oracle.rs"]
mod oracle;
#[path = "differential/xml.rs"]
mod xml;

use office_convert::ir::{DiagonalDirection, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Debug;
use std::fs;
use std::io::Cursor;
use std::path::Path;
use std::rc::Rc;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(Debug, Default, PartialEq)]
struct Borders {
    edges: BTreeMap<String, String>,
    up: bool,
    down: bool,
}

#[derive(Debug, PartialEq)]
struct Cell {
    value: Value,
    formula: Option<String>,
    cache: Option<Value>,
    borders: Rc<Borders>,
}

struct Sheet {
    name: String,
    visibility: String,
    cells: BTreeMap<String, Cell>,
}

fn layout(bytes: &[u8]) -> Result<Vec<Sheet>> {
    let mut sheets = Vec::new();
    for s in office_convert::read_xlsx(Cursor::new(bytes))?.sheets {
        let mut cells = BTreeMap::new();
        for c in s.cells {
            let d = c.style.diagonal_direction;
            let borders = Borders {
                edges: c.style.borders.clone(),
                up: matches!(d, Some(DiagonalDirection::Both | DiagonalDirection::Up)),
                down: matches!(d, Some(DiagonalDirection::Both | DiagonalDirection::Down)),
            };
            let cell = Cell {
                value: c.value,
                formula: c.formula,
                cache: c.cached_value,
                borders: Rc::new(borders),
            };
            if cells.insert(c.reference.clone(), cell).is_some() {
                return Err(format!("{}!{}: duplicate LayoutIR cell", s.name, c.reference).into());
            }
        }
        sheets.push(Sheet {
            name: s.name,
            visibility: s.visibility,
            cells,
        });
    }
    Ok(sheets)
}

fn field<T: PartialEq + Debug>(
    diffs: &mut Vec<String>,
    place: &str,
    name: &str,
    actual: &T,
    expected: &T,
) {
    if actual != expected {
        diffs.push(format!(
            "{place} {name}: LayoutIR={actual:?}, quick-xml={expected:?}"
        ));
    }
}

fn differences(actual: &[Sheet], expected: &[Sheet]) -> Vec<String> {
    let mut diffs = Vec::new();
    let a_names: Vec<_> = actual.iter().map(|s| s.name.as_str()).collect();
    let e_names: Vec<_> = expected.iter().map(|s| s.name.as_str()).collect();
    field(&mut diffs, "workbook", "sheets", &a_names, &e_names);
    // Join by sheet name and A1 address so a single omission cannot shift all following cells.
    for e in expected {
        let Some(a) = actual.iter().find(|s| s.name == e.name) else {
            continue;
        };
        field(
            &mut diffs,
            &e.name,
            "visibility",
            &a.visibility,
            &e.visibility,
        );
        let addresses: BTreeSet<_> = a.cells.keys().chain(e.cells.keys()).collect();
        for address in addresses {
            let left = a.cells.get(address);
            let right = e.cells.get(address);
            if left == right {
                continue;
            }
            let place = format!("{}!{address}", e.name);
            if let (Some(a), Some(e)) = (left, right) {
                field(&mut diffs, &place, "value", &a.value, &e.value);
                field(&mut diffs, &place, "formula", &a.formula, &e.formula);
                field(&mut diffs, &place, "cached_value", &a.cache, &e.cache);
                field(&mut diffs, &place, "borders", &a.borders, &e.borders);
            } else {
                field(&mut diffs, &place, "cell", &left, &right);
            }
        }
    }
    diffs
}

const HEADER: &str =
    "input\tresult\tsheets\tcells\tformulas\tcached_formulas\tdifference_count\tdifferences\n";

fn compare(input: &str, bytes: &[u8]) -> Result<(String, Vec<String>)> {
    let actual = layout(bytes);
    let expected = oracle::read(bytes);
    if input.ends_with(".xls") {
        // Only the pinned OLE/BIFF input has this outcome. Two arbitrary errors must fail.
        let ole = bytes.starts_with(&[0xd0, 0xcf, 0x11, 0xe0, 0xa1, 0xb1, 0x1a, 0xe1]);
        let refused = actual
            .as_ref()
            .err()
            .and_then(|e| e.downcast_ref::<office_convert::Error>());
        let zip_error = expected
            .as_ref()
            .err()
            .and_then(|e| e.downcast_ref::<zip::result::ZipError>());
        if ole
            && refused.is_some_and(|e| e.message == "OLE2/encrypted workbook is unsupported")
            && matches!(zip_error, Some(zip::result::ZipError::InvalidArchive(_)))
        {
            return Ok(("unsupported_biff\t-\t-\t-\t-".into(), Vec::new()));
        }
        return Err(format!(
            "expected OLE/BIFF refusal; LayoutIR={:?}, quick-xml ZIP={zip_error:?}",
            refused
        )
        .into());
    }
    let (actual, expected) = match (actual, expected) {
        (Ok(a), Ok(e)) => (a, e),
        (a, e) => {
            let outcome = |read: Result<Vec<Sheet>>| match read {
                Ok(sheets) => format!("read {} sheets", sheets.len()),
                Err(error) => error.to_string(),
            };
            return Err(format!("LayoutIR: {}, quick-xml: {}", outcome(a), outcome(e)).into());
        }
    };
    let cells = expected.iter().flat_map(|s| s.cells.values());
    let count = cells.clone().count();
    let formulas = cells.clone().filter(|c| c.formula.is_some()).count();
    let cached = cells.filter(|c| c.cache.is_some()).count();
    let diffs = differences(&actual, &expected);
    let status = if diffs.is_empty() {
        "match"
    } else {
        "different"
    };
    Ok((
        format!(
            "{status}\t{}\t{count}\t{formulas}\t{cached}",
            expected.len()
        ),
        diffs,
    ))
}

fn check_input(name: &str, path: &Path, digest: &str) -> Result<(String, Vec<String>)> {
    let bytes = fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let actual = format!("{:x}", Sha256::digest(&bytes));
    if actual != digest {
        return Err(format!("SHA-256 {actual}, expected {digest}").into());
    }
    compare(name, &bytes)
}

#[test]
fn pinned_workbooks_match_quick_xml() -> Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let inputs = std::env::var_os("CONV10_INPUTS").map(|p| root.join(p));
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let mut ledger = String::from(HEADER);
    let mut failures = Vec::new();
    let mut checked = 0;
    for line in include_str!("../../../corpus/inputs.tsv").lines().skip(1) {
        let columns: Vec<_> = line.split('\t').collect();
        let &[name, fixture, _, digest] = columns.as_slice() else {
            return Err(format!("bad manifest row: {line}").into());
        };
        let path = match &inputs {
            Some(dir) => dir.join(name),
            None if !fixture.is_empty() => fixtures.join(fixture),
            None => continue,
        };
        let (row, diffs) = check_input(name, &path, digest)
            .unwrap_or_else(|error| ("error\t-\t-\t-\t-".into(), vec![error.to_string()]));
        ledger.push_str(&format!(
            "{name}\t{row}\t{}\t{}\n",
            diffs.len(),
            serde_json::to_string(&diffs)?
        ));
        failures.extend(diffs.into_iter().map(|d| format!("{name}: {d}")));
        checked += 1;
    }
    if let Some(path) = std::env::var_os("CONV10_LEDGER") {
        fs::write(root.join(path), &ledger)?;
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    assert_eq!(checked, if inputs.is_some() { 33 } else { 16 });
    if inputs.is_some() {
        assert_eq!(
            ledger,
            include_str!("../../../corpus/conv10-differences.tsv"),
            "pinned corpus ledger"
        );
    }
    Ok(())
}

#[test]
fn strict_workbook_and_cell_level_diagnostics() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let status = std::process::Command::new("python3")
        .arg("-B")
        .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/acceptance.py"))
        .arg("write_strict_fixture")
        .arg(temp.path())
        .status()?;
    assert!(status.success());
    let bytes = fs::read(temp.path().join("strict.xlsx"))?;
    let expected = oracle::read(&bytes)?;
    let mut actual = layout(&bytes)?;
    assert_eq!(
        expected[0].cells["A1"].value,
        Value::String(" A&日\r_x000D_😀 ".into())
    );
    assert_eq!(
        expected[0].cells["B6"].formula.as_deref(),
        Some("LOG10(B2)+\"A1\"+'A1'!B2")
    );
    assert_eq!(differences(&actual, &expected), Vec::<String>::new());

    actual.swap(0, 1);
    let cells = &mut actual[1].cells;
    cells.get_mut("A1").unwrap().value = Value::Empty;
    let moved = cells.remove("B1").unwrap();
    cells.insert("X99".into(), moved);
    cells.get_mut("B2").unwrap().borders = Rc::default();
    cells.get_mut("G2").unwrap().cache = None;
    cells.get_mut("I1").unwrap().formula = None;
    let diffs = differences(&actual, &expected);
    let locations: Vec<_> = diffs.iter().map(|d| d.split_once(':').unwrap().0).collect();
    assert_eq!(
        locations,
        [
            "workbook sheets",
            "A,B!A1 value",
            "A,B!B1 cell",
            "A,B!B2 borders",
            "A,B!G2 cached_value",
            "A,B!I1 formula",
            "A,B!X99 cell"
        ]
    );
    Ok(())
}

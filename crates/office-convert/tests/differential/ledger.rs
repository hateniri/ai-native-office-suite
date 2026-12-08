//! Per-input measurements. Keep the CONV-10 projection reproducible for existing callers.
use super::{Differences, Result, Sheet, differences, layout, oracle, synthetic_workbooks};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::{fs, path::Path};

const LEGACY: &str = "input\tresult\tsheets\tcells\tformulas\tcached_formulas";
const EXTRA: &str = "merges\tcolumn_widths\trow_heights\thidden_columns\thidden_rows\tvisible_rows\tprint_areas\trow_breaks\tcolumn_breaks\tnon_general_formats";
const GROUPS: &str =
    "legacy_diffs\tmerge_diffs\tdimension_diffs\thidden_diffs\tprint_diffs\tnumber_format_diffs";
const END: &str = "difference_count\tdifferences\n";

#[derive(Default)]
struct Record {
    coverage: Option<[usize; 14]>,
    diffs: Differences,
    error: Option<String>,
}

fn coverage(sheets: &[Sheet]) -> [usize; 14] {
    let cells = sheets.iter().flat_map(|s| s.cells.values());
    [
        sheets.len(),
        cells.clone().count(),
        cells.clone().filter(|c| c.formula.is_some()).count(),
        cells.clone().filter(|c| c.cache.is_some()).count(),
        sheets.iter().map(|s| s.merges.len()).sum(),
        sheets.iter().map(|s| s.columns.len()).sum(),
        sheets.iter().map(|s| s.rows.len()).sum(),
        sheets.iter().map(|s| s.hidden_columns.len()).sum(),
        sheets.iter().map(|s| s.hidden_rows.len()).sum(),
        sheets.iter().map(|s| s.visible_rows.len()).sum(),
        sheets.iter().map(|s| s.print_areas.len()).sum(),
        sheets.iter().map(|s| s.row_breaks.len()).sum(),
        sheets.iter().map(|s| s.column_breaks.len()).sum(),
        cells
            .filter(|c| c.number_format.as_ref() != "General")
            .count(),
    ]
}

impl Record {
    fn row(&self, name: &str, extended: bool) -> Result<String> {
        let groups = self.diffs.groups();
        let messages: Vec<_> = groups[..if extended { groups.len() } else { 1 }]
            .iter()
            .flat_map(|group| group.iter())
            .chain(&self.error)
            .collect();
        let status = if self.error.is_some() {
            "error"
        } else if self.coverage.is_none() {
            "unsupported_biff"
        } else if messages.is_empty() {
            "match"
        } else {
            "different"
        };
        let mut columns = vec![name.into(), status.into()];
        for i in 0..if extended { 14 } else { 4 } {
            columns.push(
                self.coverage
                    .map_or_else(|| "-".into(), |counts| counts[i].to_string()),
            );
        }
        if extended {
            for group in groups {
                columns.push(if self.coverage.is_some() {
                    group.len().to_string()
                } else {
                    "-".into()
                });
            }
        }
        columns.push(messages.len().to_string());
        columns.push(serde_json::to_string(&messages)?);
        Ok(columns.join("\t") + "\n")
    }
}

fn compare(input: &str, bytes: &[u8]) -> Result<Record> {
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
            return Ok(Record::default());
        }
        return Err(format!(
            "expected OLE/BIFF refusal; LayoutIR={refused:?}, quick-xml ZIP={zip_error:?}"
        )
        .into());
    }
    let (actual, expected) = match (actual, expected) {
        (Ok(a), Ok(e)) => (a, e),
        (a, e) => {
            let describe = |result: Result<Vec<Sheet>>| match result {
                Ok(sheets) => format!("read {} sheets", sheets.len()),
                Err(error) => error.to_string(),
            };
            return Err(format!("LayoutIR: {}, quick-xml: {}", describe(a), describe(e)).into());
        }
    };
    Ok(Record {
        coverage: Some(coverage(&expected)),
        diffs: differences(&actual, &expected),
        error: None,
    })
}

fn check_input(name: &str, path: &Path, digest: Option<&str>) -> Result<Record> {
    let bytes = fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if let Some(digest) = digest {
        let actual = format!("{:x}", Sha256::digest(&bytes));
        if actual != digest {
            return Err(format!("SHA-256 {actual}, expected {digest}").into());
        }
    }
    compare(name, &bytes)
}

#[test]
fn pinned_workbooks_match_quick_xml() -> Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let inputs = std::env::var_os("CONV11_INPUTS")
        .or_else(|| std::env::var_os("CONV10_INPUTS"))
        .map(|p| root.join(p));
    let mut legacy = format!("{LEGACY}\t{END}");
    let mut ledger = format!("{LEGACY}\t{EXTRA}\t{GROUPS}\t{END}");
    let mut failures = Vec::new();
    let mut names = BTreeSet::new();
    let mut record = |name: &str, path: &Path, digest: Option<&str>| -> Result<()> {
        let entry = check_input(name, path, digest).unwrap_or_else(|e| Record {
            error: Some(e.to_string()),
            ..Record::default()
        });
        failures.extend(
            entry
                .diffs
                .groups()
                .into_iter()
                .flatten()
                .chain(&entry.error)
                .map(|d| format!("{name}: {d}")),
        );
        if digest.is_some() {
            legacy.push_str(&entry.row(name, false)?);
        }
        ledger.push_str(&entry.row(name, true)?);
        names.insert(name.to_owned());
        Ok(())
    };
    for line in include_str!("../../../../corpus/inputs.tsv")
        .lines()
        .skip(1)
    {
        let columns: Vec<_> = line.split('\t').collect();
        let &[name, fixture, _, digest] = columns.as_slice() else {
            return Err(format!("bad manifest row: {line}").into());
        };
        let path = match &inputs {
            Some(dir) => dir.join(name),
            None if !fixture.is_empty() => fixtures.join(fixture),
            None => continue,
        };
        record(name, &path, Some(digest))?;
    }
    let temp = synthetic_workbooks()?;
    for file in ["strict.xlsx", "layout.xlsx"] {
        record(&format!("synthetic/{file}"), &temp.path().join(file), None)?;
    }
    for (var, content) in [("CONV10_LEDGER", &legacy), ("CONV11_LEDGER", &ledger)] {
        if let Some(path) = std::env::var_os(var) {
            fs::write(root.join(path), content)?;
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    assert_eq!(names.len(), (if inputs.is_some() { 33 } else { 16 }) + 2);
    for (actual, saved) in [
        (
            &legacy,
            include_str!("../../../../corpus/conv10-differences.tsv"),
        ),
        (
            &ledger,
            include_str!("../../../../corpus/conv11-differences.tsv"),
        ),
    ] {
        let expected: String = saved
            .split_inclusive('\n')
            .filter(|line| {
                inputs.is_some()
                    || line
                        .split_once('\t')
                        .is_some_and(|(name, _)| name == "input" || names.contains(name))
            })
            .collect();
        assert_eq!(actual, &expected, "pinned ledger");
    }
    Ok(())
}

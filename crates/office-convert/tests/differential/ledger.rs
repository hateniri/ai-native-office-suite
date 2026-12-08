//! Per-input measurements, including byte-reproducible CONV-10 and CONV-11 projections.
use super::{Differences, Result, Workbook, differences, layout, oracle, synthetic_workbooks};
use office_convert::ir::{Alignment, Fill, Font};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::{fs, path::Path};

const LEGACY: &str = "input\tresult\tsheets\tcells\tformulas\tcached_formulas";
const EXTRA: &str = "merges\tcolumn_widths\trow_heights\thidden_columns\thidden_rows\tvisible_rows\tprint_areas\trow_breaks\tcolumn_breaks\tnon_general_formats";
const GROUPS: &str =
    "legacy_diffs\tmerge_diffs\tdimension_diffs\thidden_diffs\tprint_diffs\tnumber_format_diffs";
const APPEARANCE: &str = "nonempty_fonts\tnonempty_fills\tnonempty_alignments\tvertical_cells\tindent_cells\timage_anchors\twarnings";
const NEW_GROUPS: &str = "font_diffs\tfill_diffs\talignment_diffs\tanchor_diffs\twarning_diffs";
const END: &str = "difference_count\tdifferences\n";

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Batch {
    Conv10,
    Conv11,
    Conv12,
}

#[derive(Default)]
struct Record {
    coverage: Option<[usize; 21]>,
    diffs: Differences,
    error: Option<String>,
}

fn coverage(book: &Workbook) -> [usize; 21] {
    let sheets = &book.sheets;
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
            .clone()
            .filter(|c| c.number_format.as_ref() != "General")
            .count(),
        cells
            .clone()
            .filter(|c| c.style.font != Font::default())
            .count(),
        cells
            .clone()
            .filter(|c| c.style.fill != Fill::default())
            .count(),
        cells
            .clone()
            .filter(|c| c.style.alignment != Alignment::default())
            .count(),
        cells
            .clone()
            .filter(|c| c.style.alignment.vertical.is_some())
            .count(),
        cells.filter(|c| c.style.alignment.indent.is_some()).count(),
        sheets.iter().map(|s| s.images.len()).sum(),
        book.warnings.len(),
    ]
}

impl Record {
    fn row(&self, name: &str, version: Batch) -> Result<String> {
        let groups = self.diffs.groups();
        let (measures, groups_used) = match version {
            Batch::Conv10 => (4, 1),
            Batch::Conv11 => (14, 6),
            Batch::Conv12 => (21, groups.len()),
        };
        let groups = &groups[..groups_used];
        let messages: Vec<_> = groups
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
        for i in 0..measures {
            columns.push(
                self.coverage
                    .map_or_else(|| "-".into(), |counts| counts[i].to_string()),
            );
        }
        if version != Batch::Conv10 {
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
            let describe = |result: Result<Workbook>| match result {
                Ok(book) => format!("read {} sheets", book.sheets.len()),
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
    let inputs = std::env::var_os("CONV12_INPUTS")
        .or_else(|| std::env::var_os("CONV11_INPUTS"))
        .or_else(|| std::env::var_os("CONV10_INPUTS"))
        .map(|p| root.join(p));
    let mut tables = [
        (
            Batch::Conv10,
            format!("{LEGACY}\t{END}"),
            "CONV10_LEDGER",
            include_str!("../../../../corpus/conv10-differences.tsv"),
        ),
        (
            Batch::Conv11,
            format!("{LEGACY}\t{EXTRA}\t{GROUPS}\t{END}"),
            "CONV11_LEDGER",
            include_str!("../../../../corpus/conv11-differences.tsv"),
        ),
        (
            Batch::Conv12,
            format!("{LEGACY}\t{EXTRA}\t{APPEARANCE}\t{GROUPS}\t{NEW_GROUPS}\t{END}"),
            "CONV12_LEDGER",
            include_str!("../../../../corpus/conv12-differences.tsv"),
        ),
    ];
    let mut failures = Vec::new();
    let mut names = BTreeSet::new();
    let mut record = |name: &str, path: &Path, digest: Option<&str>, since: Batch| -> Result<()> {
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
        for (version, table, _, _) in &mut tables {
            if *version >= since {
                table.push_str(&entry.row(name, *version)?);
            }
        }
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
        record(name, &path, Some(digest), Batch::Conv10)?;
    }
    let temp = synthetic_workbooks()?;
    for (file, since) in [
        ("strict.xlsx", Batch::Conv11),
        ("layout.xlsx", Batch::Conv11),
        ("appearance.xlsx", Batch::Conv12),
        ("stamps.xlsx", Batch::Conv12),
        ("warnings.xlsx", Batch::Conv12),
    ] {
        record(
            &format!("synthetic/{file}"),
            &temp.path().join(file),
            None,
            since,
        )?;
    }
    for (_, content, var, _) in &tables {
        if let Some(path) = std::env::var_os(var) {
            fs::write(root.join(path), content)?;
        }
    }
    assert!(
        failures.is_empty(),
        "{} differences/errors\n{}",
        failures.len(),
        failures[..failures.len().min(20)].join("\n")
    );
    assert_eq!(names.len(), (if inputs.is_some() { 33 } else { 16 }) + 5);
    for (_, actual, _, saved) in tables {
        let expected: String = saved
            .split_inclusive('\n')
            .filter(|line| {
                inputs.is_some()
                    || line
                        .split_once('\t')
                        .is_some_and(|(name, _)| name == "input" || names.contains(name))
            })
            .collect();
        assert_eq!(actual, expected, "pinned ledger");
    }
    Ok(())
}

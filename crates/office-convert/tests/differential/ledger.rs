//! Per-input measurements, including byte-reproducible CONV-10 and CONV-11 projections.
use super::{
    Differences, Result, Workbook, conv14, differences, layout, oracle, pinned_inputs,
    synthetic_workbooks,
};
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
const FORMATTING: &str = "color_cells\tunderline_cells\tstrike_cells\tfamily_cells\tcharset_cells\tscheme_cells\tstyled_columns\tstyled_rows";
const FORMAT_GROUPS: &str = "font_attribute_diffs\tcolumn_style_diffs\trow_style_diffs";
const END: &str = "difference_count\tdifferences\n";

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Batch {
    Conv10,
    Conv11,
    Conv12,
    Conv14,
}

#[derive(Default)]
struct Record {
    coverage: Option<[usize; 29]>,
    axis_rows: String,
    diffs: Differences,
    error: Option<String>,
}

fn coverage(book: &Workbook) -> [usize; 29] {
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
        cells
            .clone()
            .filter(|c| c.style.alignment.indent.is_some())
            .count(),
        sheets.iter().map(|s| s.images.len()).sum(),
        book.warnings.len(),
        cells
            .clone()
            .filter(|c| c.style.font.attributes.color.is_some())
            .count(),
        cells
            .clone()
            .filter(|c| c.style.font.attributes.underline.is_some())
            .count(),
        cells
            .clone()
            .filter(|c| c.style.font.attributes.strike.is_some())
            .count(),
        cells
            .clone()
            .filter(|c| c.style.font.attributes.family.is_some())
            .count(),
        cells
            .clone()
            .filter(|c| c.style.font.attributes.charset.is_some())
            .count(),
        cells
            .filter(|c| c.style.font.attributes.scheme.is_some())
            .count(),
        sheets.iter().map(|s| s.column_styles.len()).sum(),
        sheets.iter().map(|s| s.row_styles.len()).sum(),
    ]
}

impl Record {
    fn row(&self, name: &str, version: Batch) -> Result<String> {
        let groups = self.diffs.groups();
        let (measures, groups_used) = match version {
            Batch::Conv10 => (4, 1),
            Batch::Conv11 => (14, 6),
            Batch::Conv12 => (21, 11),
            Batch::Conv14 => (29, groups.len()),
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
        axis_rows: conv14::axis_rows(input, &expected)?,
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
    let pinned = pinned_inputs()?;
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
        (
            Batch::Conv14,
            format!(
                "{LEGACY}\t{EXTRA}\t{APPEARANCE}\t{FORMATTING}\t{GROUPS}\t{NEW_GROUPS}\t{FORMAT_GROUPS}\t{END}"
            ),
            "CONV14_LEDGER",
            include_str!("../../../../corpus/conv14-differences.tsv"),
        ),
    ];
    let mut defaults = String::from("input\tsheet\taxis\tfirst\tlast\tformat\n");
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
        defaults.push_str(&entry.axis_rows);
        for (version, table, _, _) in &mut tables {
            if *version >= since {
                table.push_str(&entry.row(name, *version)?);
            }
        }
        names.insert(name.to_owned());
        Ok(())
    };
    for input in &pinned {
        record(input.name, &input.path, Some(input.digest), Batch::Conv10)?;
    }
    let temp = synthetic_workbooks()?;
    for (file, since) in [
        ("strict.xlsx", Batch::Conv11),
        ("layout.xlsx", Batch::Conv11),
        ("appearance.xlsx", Batch::Conv12),
        ("stamps.xlsx", Batch::Conv12),
        ("warnings.xlsx", Batch::Conv12),
        ("font-defaults.xlsx", Batch::Conv14),
    ] {
        record(
            &format!("synthetic/{file}"),
            &temp.path().join(file),
            None,
            since,
        )?;
    }
    let mut ledgers: Vec<_> = tables
        .into_iter()
        .map(|(_, table, var, saved)| (table, var, saved))
        .collect();
    ledgers.push((
        defaults,
        "CONV14_DEFAULTS_LEDGER",
        include_str!("../../../../corpus/conv14-defaults.tsv"),
    ));
    for (content, var, _) in &ledgers {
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
    assert_eq!(names.len(), pinned.len() + 6);
    for (actual, _, saved) in ledgers {
        let expected: String = saved
            .split_inclusive('\n')
            .filter(|line| {
                pinned.len() == 33
                    || line
                        .split_once('\t')
                        .is_some_and(|(name, _)| name == "input" || names.contains(name))
            })
            .collect();
        assert_eq!(actual, expected, "pinned ledger");
    }
    Ok(())
}

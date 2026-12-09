//! Differential test of read_xlsx against an independent interpretation of the same OOXML parts.
#[path = "differential/areas.rs"]
mod areas;
#[path = "differential/conv12.rs"]
mod conv12;
#[path = "differential/conv13.rs"]
mod conv13;
#[path = "differential/conv14.rs"]
mod conv14;
#[path = "differential/formula.rs"]
mod formula;
#[path = "differential/ledger.rs"]
mod ledger;
#[path = "differential/oracle.rs"]
mod oracle;
#[path = "differential/xml.rs"]
mod xml;

use office_convert::ir::{CellFormat, Image, Style, Value, Warning};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::{Debug, Display};
use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::rc::Rc;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
type AxisFormats = BTreeMap<u32, Rc<CellFormat>>;

struct Workbook {
    sheets: Vec<Sheet>,
    warnings: Vec<Warning>,
}

#[derive(Debug, PartialEq)]
struct Cell {
    value: Value,
    formula: Option<String>,
    cache: Option<Value>,
    style: Rc<Style>,
    number_format: Rc<str>,
}

#[derive(Default)]
struct Sheet {
    name: String,
    visibility: String,
    cells: BTreeMap<String, Cell>,
    merges: BTreeSet<String>,
    default_column_width: Option<f64>,
    base_column_width: Option<u32>,
    default_row_height: Option<f64>,
    columns: BTreeMap<u32, f64>,
    rows: BTreeMap<u32, f64>,
    column_styles: AxisFormats,
    row_styles: AxisFormats,
    hidden_columns: BTreeSet<u32>,
    hidden_rows: BTreeSet<u32>,
    default_rows_hidden: bool,
    visible_rows: BTreeSet<u32>,
    print_areas: Vec<String>,
    row_breaks: Vec<u32>,
    column_breaks: Vec<u32>,
    images: Vec<Image>,
}

fn layout(bytes: &[u8]) -> Result<Workbook> {
    let book = office_convert::read_xlsx(Cursor::new(bytes))?;
    let mut sheets = Vec::new();
    for s in book.sheets {
        let mut cells = BTreeMap::new();
        for c in s.cells {
            let cell = Cell {
                value: c.value,
                formula: c.formula,
                cache: c.cached_value,
                style: c.style,
                number_format: c.number_format,
            };
            if cells.insert(c.reference.clone(), cell).is_some() {
                return Err(format!("{}!{}: duplicate LayoutIR cell", s.name, c.reference).into());
            }
        }
        sheets.push(Sheet {
            name: s.name,
            visibility: s.visibility,
            cells,
            merges: s.merges.into_iter().collect(),
            default_column_width: s.default_column_width,
            base_column_width: s.base_column_width,
            default_row_height: s.default_row_height,
            columns: s.columns,
            rows: s.rows,
            column_styles: conv14::expand(&s.column_styles, 16_384)?,
            row_styles: conv14::expand(&s.row_styles, 1_048_576)?,
            hidden_columns: s.hidden_columns,
            hidden_rows: s.hidden_rows,
            default_rows_hidden: s.default_rows_hidden,
            visible_rows: s.visible_rows,
            print_areas: s.page.print_areas,
            row_breaks: s.page.row_breaks,
            column_breaks: s.page.column_breaks,
            images: s.images,
        });
    }
    Ok(Workbook {
        sheets,
        warnings: book.warnings,
    })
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

#[derive(Debug, Default)]
struct Differences {
    legacy: Vec<String>,
    merges: Vec<String>,
    dimensions: Vec<String>,
    hidden: Vec<String>,
    print: Vec<String>,
    number_formats: Vec<String>,
    fonts: Vec<String>,
    fills: Vec<String>,
    alignments: Vec<String>,
    anchors: Vec<String>,
    warnings: Vec<String>,
    font_attributes: Vec<String>,
    column_styles: Vec<String>,
    row_styles: Vec<String>,
}

impl Differences {
    fn groups(&self) -> [&[String]; 14] {
        [
            &self.legacy,
            &self.merges,
            &self.dimensions,
            &self.hidden,
            &self.print,
            &self.number_formats,
            &self.fonts,
            &self.fills,
            &self.alignments,
            &self.anchors,
            &self.warnings,
            &self.font_attributes,
            &self.column_styles,
            &self.row_styles,
        ]
    }
}

fn membership<T: Ord + Display>(
    diffs: &mut Vec<String>,
    sheet: &str,
    name: &str,
    actual: &BTreeSet<T>,
    expected: &BTreeSet<T>,
) {
    for key in actual.symmetric_difference(expected) {
        field(
            diffs,
            sheet,
            &format!("{name}[{key}]"),
            &actual.contains(key),
            &expected.contains(key),
        );
    }
}

fn map_fields<T: Debug + PartialEq>(
    diffs: &mut Vec<String>,
    sheet: &str,
    axis: &str,
    actual: &BTreeMap<u32, T>,
    expected: &BTreeMap<u32, T>,
) {
    if actual != expected {
        for index in actual
            .keys()
            .chain(expected.keys())
            .collect::<BTreeSet<_>>()
        {
            if actual.get(index) != expected.get(index) {
                field(
                    diffs,
                    sheet,
                    &format!("{axis}[{index}]"),
                    &actual.get(index),
                    &expected.get(index),
                );
            }
        }
    }
}

type WarningsBySource<'a> = BTreeMap<(&'a str, &'a str), Vec<(&'a str, &'a str)>>;

// Keep repeated diagnostics at the same source location. Traversal order is immaterial.
fn notices(warnings: &[Warning]) -> WarningsBySource<'_> {
    let mut by_source = BTreeMap::<_, Vec<_>>::new();
    for w in warnings {
        by_source
            .entry((w.location.as_str(), w.code))
            .or_default()
            .push((w.severity, w.message.as_str()));
    }
    for items in by_source.values_mut() {
        items.sort_unstable();
    }
    by_source
}

fn differences(actual: &Workbook, expected: &Workbook) -> Differences {
    let mut diffs = Differences::default();
    let left = notices(&actual.warnings);
    let right = notices(&expected.warnings);
    for key in left.keys().chain(right.keys()).collect::<BTreeSet<_>>() {
        field(
            &mut diffs.warnings,
            key.0,
            &format!("warning[{}]", key.1),
            &left.get(key),
            &right.get(key),
        );
    }
    let (actual, expected) = (&actual.sheets, &expected.sheets);
    let a_names: Vec<_> = actual.iter().map(|s| s.name.as_str()).collect();
    let e_names: Vec<_> = expected.iter().map(|s| s.name.as_str()).collect();
    field(&mut diffs.legacy, "workbook", "sheets", &a_names, &e_names);
    // Join by sheet name and A1 address so a single omission cannot shift all following cells.
    for e in expected {
        let Some(a) = actual.iter().find(|s| s.name == e.name) else {
            continue;
        };
        field(
            &mut diffs.legacy,
            &e.name,
            "visibility",
            &a.visibility,
            &e.visibility,
        );
        membership(&mut diffs.merges, &e.name, "merge", &a.merges, &e.merges);
        field(
            &mut diffs.dimensions,
            &e.name,
            "default_column_width",
            &a.default_column_width,
            &e.default_column_width,
        );
        field(
            &mut diffs.dimensions,
            &e.name,
            "base_column_width",
            &a.base_column_width,
            &e.base_column_width,
        );
        field(
            &mut diffs.dimensions,
            &e.name,
            "default_row_height",
            &a.default_row_height,
            &e.default_row_height,
        );
        map_fields(
            &mut diffs.dimensions,
            &e.name,
            "column_width",
            &a.columns,
            &e.columns,
        );
        map_fields(
            &mut diffs.dimensions,
            &e.name,
            "row_height",
            &a.rows,
            &e.rows,
        );
        map_fields(
            &mut diffs.column_styles,
            &e.name,
            "column_style",
            &a.column_styles,
            &e.column_styles,
        );
        map_fields(
            &mut diffs.row_styles,
            &e.name,
            "row_style",
            &a.row_styles,
            &e.row_styles,
        );
        field(
            &mut diffs.hidden,
            &e.name,
            "default_rows_hidden",
            &a.default_rows_hidden,
            &e.default_rows_hidden,
        );
        membership(
            &mut diffs.hidden,
            &e.name,
            "hidden_column",
            &a.hidden_columns,
            &e.hidden_columns,
        );
        membership(
            &mut diffs.hidden,
            &e.name,
            "hidden_row",
            &a.hidden_rows,
            &e.hidden_rows,
        );
        membership(
            &mut diffs.hidden,
            &e.name,
            "visible_row",
            &a.visible_rows,
            &e.visible_rows,
        );
        field(
            &mut diffs.print,
            &e.name,
            "print_areas",
            &a.print_areas,
            &e.print_areas,
        );
        field(
            &mut diffs.print,
            &e.name,
            "row_breaks",
            &a.row_breaks,
            &e.row_breaks,
        );
        field(
            &mut diffs.print,
            &e.name,
            "column_breaks",
            &a.column_breaks,
            &e.column_breaks,
        );
        for i in 0..a.images.len().max(e.images.len()) {
            field(
                &mut diffs.anchors,
                &e.name,
                &format!("image[{}]", i + 1),
                &a.images.get(i),
                &e.images.get(i),
            );
        }
        let addresses: BTreeSet<_> = a.cells.keys().chain(e.cells.keys()).collect();
        for address in addresses {
            let left = a.cells.get(address);
            let right = e.cells.get(address);
            if left == right {
                continue;
            }
            let place = format!("{}!{address}", e.name);
            if let (Some(a), Some(e)) = (left, right) {
                field(&mut diffs.legacy, &place, "value", &a.value, &e.value);
                field(&mut diffs.legacy, &place, "formula", &a.formula, &e.formula);
                field(
                    &mut diffs.legacy,
                    &place,
                    "cached_value",
                    &a.cache,
                    &e.cache,
                );
                field(
                    &mut diffs.legacy,
                    &place,
                    "borders",
                    &(&a.style.borders, a.style.diagonal_direction),
                    &(&e.style.borders, e.style.diagonal_direction),
                );
                let af = &a.style.font;
                let ef = &e.style.font;
                field(
                    &mut diffs.fonts,
                    &place,
                    "font",
                    &(&af.name, af.size, af.bold, af.italic),
                    &(&ef.name, ef.size, ef.bold, ef.italic),
                );
                field(
                    &mut diffs.font_attributes,
                    &place,
                    "font_attributes",
                    &af.attributes,
                    &ef.attributes,
                );
                field(
                    &mut diffs.fills,
                    &place,
                    "fill",
                    &a.style.fill,
                    &e.style.fill,
                );
                field(
                    &mut diffs.alignments,
                    &place,
                    "alignment",
                    &a.style.alignment,
                    &e.style.alignment,
                );
                field(
                    &mut diffs.number_formats,
                    &place,
                    "number_format",
                    &a.number_format,
                    &e.number_format,
                );
            } else {
                field(&mut diffs.legacy, &place, "cell", &left, &right);
            }
        }
    }
    diffs
}

struct PinnedInput {
    name: &'static str,
    path: PathBuf,
    digest: &'static str,
}

fn pinned_inputs() -> Result<Vec<PinnedInput>> {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let inputs = [
        "CONV14_INPUTS",
        "CONV13_INPUTS",
        "CONV12_INPUTS",
        "CONV11_INPUTS",
        "CONV10_INPUTS",
    ]
    .into_iter()
    .find_map(std::env::var_os)
    .map(|p| manifest.join("../..").join(p));
    // CONV-10 through CONV-14 compare the same 33 workbooks with saved ledgers.
    let ledger_inputs: BTreeSet<_> = include_str!("../../../corpus/conv10-differences.tsv")
        .lines()
        .skip(1)
        .map(|line| line.split_once('\t').expect("input column").0)
        .collect();
    let mut pinned = Vec::new();
    for line in include_str!("../../../corpus/inputs.tsv").lines().skip(1) {
        let columns: Vec<_> = line.split('\t').collect();
        let &[name, fixture, _, digest] = columns.as_slice() else {
            return Err(format!("bad manifest row: {line}").into());
        };
        if !ledger_inputs.contains(name) {
            continue;
        }
        let path = match &inputs {
            Some(dir) => dir.join(name),
            None if !fixture.is_empty() => manifest.join("tests/fixtures").join(fixture),
            None => continue,
        };
        pinned.push(PinnedInput { name, path, digest });
    }
    assert_eq!(pinned.len(), if inputs.is_some() { 33 } else { 16 });
    Ok(pinned)
}

fn synthetic_workbooks() -> Result<tempfile::TempDir> {
    let temp = tempfile::tempdir()?;
    let status = std::process::Command::new("python3")
        .arg("-B")
        .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/acceptance.py"))
        .arg("write_differential_fixtures")
        .arg(temp.path())
        .status()?;
    if !status.success() {
        return Err(format!("generating differential workbooks: {status}").into());
    }
    Ok(temp)
}

fn locations(items: &[String]) -> Vec<&str> {
    items
        .iter()
        .map(|d| d.split_once(": LayoutIR=").unwrap().0)
        .collect()
}

#[test]
fn strict_workbook_and_cell_level_diagnostics() -> Result<()> {
    let temp = synthetic_workbooks()?;
    let bytes = fs::read(temp.path().join("strict.xlsx"))?;
    let expected = oracle::read(&bytes)?;
    let mut actual = layout(&bytes)?;
    assert_eq!(
        expected.sheets[0].cells["A1"].value,
        Value::String(" A&日\r_x000D_😀 ".into())
    );
    assert_eq!(
        expected.sheets[0].cells["B6"].formula.as_deref(),
        Some("LOG10(B2)+\"A1\"+'A1'!B2")
    );
    assert!(
        differences(&actual, &expected)
            .groups()
            .into_iter()
            .all(<[_]>::is_empty)
    );

    actual.sheets.swap(0, 1);
    let cells = &mut actual.sheets[1].cells;
    cells.get_mut("A1").unwrap().value = Value::Empty;
    let moved = cells.remove("B1").unwrap();
    cells.insert("X99".into(), moved);
    Rc::make_mut(&mut cells.get_mut("B2").unwrap().style)
        .borders
        .clear();
    cells.get_mut("G2").unwrap().cache = None;
    cells.get_mut("I1").unwrap().formula = None;
    let diffs = differences(&actual, &expected);
    let locations: Vec<_> = diffs
        .legacy
        .iter()
        .map(|d| d.split_once(':').unwrap().0)
        .collect();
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

#[test]
fn layout_features_and_location_diagnostics() -> Result<()> {
    let temp = synthetic_workbooks()?;
    let bytes = fs::read(temp.path().join("layout.xlsx"))?;
    let expected = oracle::read(&bytes)?;
    let mut actual = layout(&bytes)?;
    let s = &expected.sheets[0];
    assert_eq!(s.merges, BTreeSet::from(["A3:C3".into(), "E7:F8".into()]));
    assert_eq!(
        (
            s.base_column_width,
            s.default_column_width,
            s.default_row_height
        ),
        (Some(8), Some(9.25), Some(15.75))
    );
    assert_eq!(s.columns, BTreeMap::from([(2, 3.125), (3, 3.125), (4, 0.)]));
    assert_eq!(s.rows, BTreeMap::from([(3, 0.), (4, 22.25)]));
    assert_eq!(s.hidden_columns, BTreeSet::from([2, 3, 16384]));
    assert!(s.default_rows_hidden);
    assert_eq!(s.hidden_rows, BTreeSet::from([4, 8]));
    assert_eq!(s.visible_rows, BTreeSet::from([3]));
    assert_eq!(
        s.print_areas,
        [
            "A3:C3",
            "$F:$G",
            r#"OFFSET('O''Brien,!表'!$A$3,0,0,2,IF("a,b!"="a,b!",3,1))"#,
            "$9:$10"
        ]
    );
    assert_eq!(expected.sheets[1].print_areas, ["B2:D4"]);
    assert_eq!(s.row_breaks, [4, 9]);
    assert_eq!(s.column_breaks, [2, 5]);
    for (address, code) in [
        ("A3", r#"0" & 円""#),
        ("B3", r#"m"月"d"日""#),
        ("D3", "yyyy-mm-dd hh:mm:ss"),
        ("E3", r#"0" & 円""#),
        ("A4", "dd.mm.yyyy"),
        ("B4", r#"[$-411]ggge"年"m"月"d"日""#),
        ("B8", r#"m"月"d"日""#),
    ] {
        assert_eq!(s.cells[address].number_format.as_ref(), code, "{address}");
    }
    let clean = differences(&actual, &expected);
    assert!(clean.groups().into_iter().all(<[_]>::is_empty), "{clean:?}");

    // Keep counts constant for several edits: the join must check actual locations and values.
    let changed = &mut actual.sheets[0];
    changed.merges.remove("A3:C3");
    changed.merges.insert("A3:B3".into());
    changed.base_column_width = None;
    changed.default_column_width = None;
    changed.default_row_height = None;
    changed.columns.insert(3, 2.);
    changed.rows.remove(&3);
    changed.hidden_columns.remove(&16384);
    changed.hidden_rows.remove(&8);
    changed.default_rows_hidden = false;
    changed.visible_rows.clear();
    changed.print_areas.swap(0, 1);
    changed.row_breaks[0] += 1;
    changed.column_breaks.clear();
    changed.cells.get_mut("B3").unwrap().number_format = "General".into();

    let diffs = differences(&actual, &expected);
    assert!(diffs.legacy.is_empty());
    assert_eq!(
        locations(&diffs.merges),
        ["O'Brien,!表 merge[A3:B3]", "O'Brien,!表 merge[A3:C3]"]
    );
    assert_eq!(
        locations(&diffs.dimensions),
        [
            "O'Brien,!表 default_column_width",
            "O'Brien,!表 base_column_width",
            "O'Brien,!表 default_row_height",
            "O'Brien,!表 column_width[3]",
            "O'Brien,!表 row_height[3]"
        ]
    );
    assert_eq!(
        locations(&diffs.hidden),
        [
            "O'Brien,!表 default_rows_hidden",
            "O'Brien,!表 hidden_column[16384]",
            "O'Brien,!表 hidden_row[8]",
            "O'Brien,!表 visible_row[3]"
        ]
    );
    assert_eq!(
        locations(&diffs.print),
        [
            "O'Brien,!表 print_areas",
            "O'Brien,!表 row_breaks",
            "O'Brien,!表 column_breaks"
        ]
    );
    assert_eq!(
        locations(&diffs.number_formats),
        ["O'Brien,!表!B3 number_format"]
    );
    Ok(())
}

//! Project the sparse LayoutIR onto office-core's layout model.
mod appearance;
mod check;
pub use check::{CellCheck, Comparison, Reason, Summary};

use crate::{Error, Result, ir, read_xlsx};
use office_core::{
    Cell, Document, Extra, Format, Grid, Id, LayoutDimensions, LayoutSheet, Meta, Page,
    PrintSettings, RangeStyle, Sheet, SheetFile,
};
use serde::Serialize;
use serde_json::{Number, Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::io::{self, Read, Seek};

pub struct Conversion {
    pub sheet_file: SheetFile,
    pub report: Report,
}

/// One report per workbook. Cell addresses are qualified by sheet name.
#[derive(Debug, Serialize)]
pub struct Report {
    pub title: String,
    pub source_sha256: String,
    pub summary: Summary,
    pub cells: Vec<CellCheck>,
    pub warnings: Vec<ir::Warning>,
}

pub(crate) fn read_with_digest(mut input: impl Read + Seek) -> Result<(ir::Workbook, [u8; 32])> {
    input.rewind()?;
    let mut hash = Sha256::new();
    io::copy(&mut input, &mut hash)?;
    input.rewind()?;
    Ok((read_xlsx(input)?, hash.finalize().into()))
}

pub fn convert_xlsx(input: impl Read + Seek) -> Result<Conversion> {
    let (book, digest) = read_with_digest(input)?;
    to_jsheet(&book, digest)
}

/// The digest is of the original XLSX bytes, not its filename or decoded IR.
pub fn to_jsheet(book: &ir::Workbook, source_digest: [u8; 32]) -> Result<Conversion> {
    let first = book
        .sheets
        .first()
        .ok_or_else(|| Error::new("workbook has no sheets"))?;
    let hash = format!("{:x}", sha2::digest::Output::<Sha256>::from(source_digest));
    let mut warnings = book.warnings.clone();
    let mut extra = Extra::new();
    if book.date_1904 {
        extra.insert("x-xlsx:date_1904".into(), json!(true));
    }

    // The core schema requires both timestamps. LayoutIR has neither, so a
    // fixed epoch denotes unknown time and keeps repeated conversions identical.
    let epoch = chrono::DateTime::UNIX_EPOCH.fixed_offset();
    let file = SheetFile {
        format: Format::Jsheet,
        format_version: office_core::CURRENT_VERSION
            .parse()
            .expect("valid core version"),
        id: stable_id(&source_digest, 0),
        meta: Meta {
            title: first.name.clone(),
            description: None,
            ai_notes: None,
            language: "ja-JP".into(),
            created_at: epoch,
            updated_at: epoch,
            created_by: None,
            updated_by: None,
            tags: Vec::new(),
            source: Some(Extra::from_iter([
                ("sha256".into(), json!(hash)),
                (
                    "converter_version".into(),
                    json!(concat!("office-convert/", env!("CARGO_PKG_VERSION"))),
                ),
            ])),
            extra: Extra::new(),
        },
        sheets: book
            .sheets
            .iter()
            .enumerate()
            .map(|(i, sheet)| {
                layout(
                    sheet,
                    stable_id(&source_digest, i as u64 + 1),
                    &mut warnings,
                )
                .map(Sheet::Layout)
            })
            .collect::<Result<_>>()?,
        named_ranges: Vec::new(),
        themes: None,
        extra,
        warnings: Vec::new(),
    };

    // Normalize text through the same reader used by clients before evaluating
    // formulas. This includes literal inputs, formula text and string caches.
    let bytes = serde_json::to_vec(&file).map_err(|e| Error::new(e.to_string()))?;
    let Document::Sheet(mut sheet_file) =
        office_core::load(&bytes).map_err(|e| Error::new(e.to_string()))?
    else {
        unreachable!("the converter always writes a jsheet")
    };
    for issue in sheet_file.warnings.drain(..) {
        warnings.push(ir::Warning::new(issue.code, &issue.location, issue.message));
    }
    let mut cells = check::formulas(&sheet_file);
    // The check reads the saved expression and cache. Preserve the spelling
    // of source formula bodies that already included their own equals sign.
    let originals = book
        .sheets
        .iter()
        .flat_map(|s| &s.cells)
        .filter_map(|c| c.formula.as_deref());
    for (check, original) in cells.iter_mut().zip(originals) {
        if original.starts_with('=') {
            check.formula.insert(0, '=');
        }
    }
    let report = Report {
        title: sheet_file.meta.title.clone(),
        source_sha256: hash,
        summary: Summary::from_cells(&cells),
        cells,
        warnings,
    };
    Ok(Conversion { sheet_file, report })
}

fn stable_id(digest: &[u8; 32], ordinal: u64) -> Id {
    let bytes = Sha256::new()
        .chain_update(b"office-convert/jsheet")
        .chain_update(digest)
        .chain_update(ordinal.to_be_bytes())
        .finalize();
    let prefix = bytes[..16].try_into().expect("128 bits of SHA-256");
    Id(u128::from_be_bytes(prefix).into())
}

fn dimensions(sheet: &ir::Sheet) -> Result<LayoutDimensions> {
    fn number(value: f64) -> Result<Number> {
        Number::from_f64(value).ok_or_else(|| Error::new("layout dimension must be finite"))
    }
    let indexed = |sizes: &BTreeMap<u32, f64>| {
        sizes
            .iter()
            .map(|(&i, &size)| Ok((i, number(size)?)))
            .collect::<Result<_>>()
    };
    Ok(LayoutDimensions {
        column_width_unit: "excel_character".into(),
        row_height_unit: "pt".into(),
        default_column_width: sheet.default_column_width.map(number).transpose()?,
        base_column_width: sheet.base_column_width,
        default_row_height: sheet.default_row_height.map(number).transpose()?,
        column_widths: indexed(&sheet.columns)?,
        row_heights: indexed(&sheet.rows)?,
        extra: Extra::new(),
    })
}

fn layout(source: &ir::Sheet, id: Id, warnings: &mut Vec<ir::Warning>) -> Result<LayoutSheet> {
    let mut extra = Extra::new();
    if !source.images.is_empty() {
        extra.insert("x-xlsx:images".into(), json!(source.images));
    }
    if source.visibility != "visible"
        || source.default_rows_hidden
        || !source.hidden_rows.is_empty()
        || !source.hidden_columns.is_empty()
        || !source.visible_rows.is_empty()
    {
        extra.insert("x-xlsx:visibility".into(), json!({
            "sheet": source.visibility, "hidden_columns": source.hidden_columns,
            "hidden_rows": source.hidden_rows, "default_rows_hidden": source.default_rows_hidden,
            "visible_rows": source.visible_rows,
        }));
        warnings.push(ir::Warning::new("visibility_extension", &source.name,
            "Stored the original visibility in x-xlsx:visibility because layout has no native visibility setting."));
    }
    let (page, print) = print_settings(&source.page, &source.name, warnings);
    appearance::store(source, &mut extra, warnings)?;
    let cells = source
        .cells
        .iter()
        .map(|c| {
            let (value, cached_value) = check::source_value(c);
            Cell {
                reference: c.reference.clone(),
                value,
                cached_value,
                format: Some(c.number_format.to_string()),
                style: None,
                extra: Extra::new(),
            }
        })
        .collect();
    Ok(LayoutSheet {
        id,
        name: source.name.clone(),
        kind: "layout".into(),
        grid: Grid {
            columns: source.max_column.max(1),
            rows: source.max_row.max(1),
            page: Some(page),
            extra: Extra::new(),
        },
        cells,
        dimensions: Some(Box::new(dimensions(source)?)),
        merges: source
            .merges
            .iter()
            .map(|range| RangeStyle {
                range: range.clone(),
                preset: None,
                extra: Extra::new(),
            })
            .collect(),
        borders: source
            .cells
            .iter()
            .filter_map(|c| border(c, &source.name, warnings))
            .collect(),
        print: Some(print),
        extra,
    })
}

/// FORMAT_SPEC 4.4. Each range is one physical cell, including merge followers.
/// Four thin/thick sides have an exact preset. All other supported combinations
/// start with no border and override only the individual sides in the source.
fn border(cell: &ir::Cell, sheet: &str, warnings: &mut Vec<ir::Warning>) -> Option<RangeStyle> {
    let source = &cell.style.borders;
    if source.is_empty() {
        return None;
    }
    let mut border = RangeStyle {
        range: cell.reference.clone(),
        preset: None,
        extra: Extra::new(),
    };
    let mut unmapped = Extra::new();
    for (side, line) in source {
        if line == "none" || border.set_border_override(side, line) {
            continue;
        }
        unmapped.insert(side.clone(), json!(line));
        warnings.push(ir::Warning::new(
            "unsupported_border",
            &format!("{sheet}!{}/{side}", cell.reference),
            format!("No layout border for {side}={line}."),
        ));
    }
    let edges = &mut border.extra;
    let preset = if edges.len() == 4 && edges.values().all(|v| v == "thin") {
        "all-thin"
    } else if edges.len() == 4 && edges.values().all(|v| v == "thick") {
        "outer-thick-inner-thin"
    } else {
        "none"
    };
    if preset != "none" {
        edges.clear();
    }
    if !unmapped.is_empty() {
        if unmapped.contains_key("diagonal")
            && let Some(direction) = cell.style.diagonal_direction
        {
            edges.insert("x-xlsx:diagonal_direction".into(), json!(direction));
        }
        edges.insert("x-xlsx:unmapped_edges".into(), Value::Object(unmapped));
    }
    border.preset = Some(preset.into());
    Some(border)
}

fn print_settings(
    p: &ir::PageSettings,
    sheet: &str,
    warnings: &mut Vec<ir::Warning>,
) -> (Page, PrintSettings) {
    let mut extra = Extra::new();
    let mut retain = |key: &str, value: Value| {
        extra.insert(format!("x-xlsx:{key}"), value);
        warnings.push(ir::Warning::new(
            "print_setting_extension",
            &format!("{sheet}/print/{key}"),
            format!("Stored {key} in x-xlsx:{key} because print has no native field for it."),
        ));
    };
    let size = match p.paper_size {
        1 => Some("Letter"),
        5 => Some("Legal"),
        8 => Some("A3"),
        9 => Some("A4"),
        11 => Some("A5"),
        12 => Some("B4"),
        13 => Some("B5"),
        66 => Some("A2"),
        70 => Some("A6"),
        code => {
            retain("paper_size", json!(code));
            None
        }
    };
    let orientation = match p.orientation.as_str() {
        "portrait" | "landscape" => Some(p.orientation.clone()),
        value => {
            retain("orientation", json!(value));
            None
        }
    };
    let mut page = Page {
        size: size.map(str::to_owned),
        orientation,
        extra: Extra::new(),
    };
    let uniform = p.margins.get("left").filter(|left| {
        ["right", "top", "bottom"]
            .iter()
            .all(|edge| p.margins.get(*edge) == Some(*left))
    });
    if let Some(inches) = uniform {
        page.extra.insert("margin_mm".into(), json!(inches * 25.4));
    }
    if !p.margins.is_empty() && (uniform.is_none() || p.margins.len() != 4) {
        retain("margins_inches", json!(p.margins));
    }
    if !p.print_areas.is_empty() {
        retain("print_areas", json!(p.print_areas));
    }
    if !p.row_breaks.is_empty() {
        retain("row_breaks", json!(p.row_breaks));
    }
    if !p.column_breaks.is_empty() {
        retain("column_breaks", json!(p.column_breaks));
    }
    if p.fit_to_page || p.fit_to_width != 1 || p.fit_to_height != 1 {
        retain(
            "fit_pages",
            json!({"width": p.fit_to_width, "height": p.fit_to_height}),
        );
    }
    retain("use_printer_defaults", json!(p.use_printer_defaults));
    (
        page,
        PrintSettings {
            fit_to_page: Some(p.fit_to_page),
            repeat_rows: None,
            extra,
        },
    )
}

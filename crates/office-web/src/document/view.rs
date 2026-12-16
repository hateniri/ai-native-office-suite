use office_core::{
    Block, CellValue, Column, DocHeader, Document, Grid, Id, Layout, Meta, Sheet, SheetFile, Slide,
    SlideSize,
    operations::{Evaluator, Problem, cell_address, display_text, find_sheet, rich_cell_text},
};
use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeMap;

fn slide_images(deck: &office_core::SlidesFile) -> BTreeMap<String, String> {
    use base64::{Engine, engine::general_purpose::STANDARD};
    fn visit(deck: &office_core::SlidesFile, block: &Block, images: &mut BTreeMap<String, String>) {
        if let Some((name, media, bytes)) = deck.image_asset(block) {
            images
                .entry(name.into())
                .or_insert_with(|| format!("data:{media};base64,{}", STANDARD.encode(bytes)));
        }
        for child in block.children() {
            visit(deck, child, images);
        }
    }
    let mut images = BTreeMap::new();
    for group in deck.slides.iter().flat_map(|s| &s.blocks) {
        for block in &group.items {
            visit(deck, block, &mut images);
        }
    }
    images
}

#[derive(Debug, Serialize)]
#[serde(tag = "format", rename_all = "lowercase")]
pub(super) enum Content {
    Jmd {
        header: DocHeader,
        blocks: Vec<Block>,
    },
    Jsheet {
        header: Meta,
        sheets: Vec<SheetView>,
        figures: Figures,
    },
    Jslide {
        header: Meta,
        size: SlideSize,
        layout_reference: SlideSize,
        typography: office_core::SlideTypography,
        images: BTreeMap<String, String>,
        layouts: Vec<Layout>,
        slides: Vec<Slide>,
    },
}

impl From<Document> for Content {
    fn from(doc: Document) -> Self {
        match doc {
            Document::Doc(d) => Self::Jmd {
                header: d.header,
                blocks: d.blocks,
            },
            Document::Sheet(s) => {
                let (sheets, figures) = calculate(&s);
                Self::Jsheet {
                    header: s.meta,
                    sheets,
                    figures,
                }
            }
            Document::Slides(s) => Self::Jslide {
                layouts: s.resolved_layouts().cloned().collect(),
                layout_reference: SlideSize::layout_reference(),
                typography: office_core::SLIDE_TYPE,
                images: slide_images(&s),
                size: s.size,
                header: s.meta,
                slides: s.slides,
            },
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum SheetView {
    Table {
        id: Id,
        name: String,
        columns: Vec<ColumnView>,
        rows: Vec<RowView>,
    },
    Layout {
        id: Id,
        name: String,
        grid: Grid,
        cells: Vec<LayoutCell>,
    },
    Unknown {
        id: String,
        name: String,
        source_kind: String,
    },
}

#[derive(Debug, Serialize)]
pub struct ColumnView {
    id: Id,
    name: String,
    #[serde(rename = "type")]
    column_type: String,
    formula: Option<String>,
    currency: Option<String>,
    values: Option<Vec<String>>,
    editable: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    width_px: Option<office_core::WidthPx>,
}

impl From<&Column> for ColumnView {
    fn from(c: &Column) -> Self {
        Self {
            editable: c.allows_scalar_edit(),
            width_px: c.width_px.clone(),
            id: c.id,
            name: c.name.clone(),
            column_type: c.column_type.clone(),
            formula: c.formula.clone(),
            currency: c.currency.clone(),
            values: c.values.clone(),
        }
    }
}

#[derive(Debug, Serialize)]
pub struct RowView {
    id: Id,
    cells: BTreeMap<String, CellValue>,
    display: BTreeMap<String, Display>,
}

#[derive(Debug, Serialize)]
pub struct LayoutCell {
    #[serde(rename = "ref")]
    reference: String,
    value: CellValue,
    display: Display,
    style: Option<String>,
}

/// Text for one cell. Stored values stay in `CellValue`; this is never saved.
#[derive(Debug, Serialize)]
pub struct Display {
    kind: &'static str,
    text: String,
    /// The full reason for a calculation error, including where it started.
    #[serde(skip_serializing_if = "Option::is_none")]
    detail: Option<String>,
}

/// A named layout cell, such as a total, shown next to the sheet being edited.
#[derive(Debug, Serialize)]
pub struct Figure {
    name: String,
    sheet_id: Id,
    #[serde(rename = "ref")]
    reference: String,
}
pub type Figures = Vec<Figure>;

fn column_letters(mut n: usize) -> String {
    let mut letters = String::new();
    while n > 0 {
        letters.insert(0, char::from(b'A' + ((n - 1) % 26) as u8));
        n = (n - 1) / 26;
    }
    letters
}

/// Turn an evaluator path into the sheet name and the address in the grid.
fn locate(book: &SheetFile, path: &str) -> Option<String> {
    let parts: Vec<_> = path.split('/').collect();
    let id = parts.get(2)?;
    book.sheets
        .iter()
        .find_map(|sheet| match (sheet, &parts[3..]) {
            (Sheet::Table(t), ["rows", row, "cells", col]) if t.id.to_string() == *id => {
                let row = t.rows.iter().position(|r| r.id.to_string() == *row)? + 1;
                let col = t.columns.iter().position(|c| c.id.to_string() == *col)? + 1;
                Some(format!("{} {}{row}", t.name, column_letters(col)))
            }
            (Sheet::Layout(s), ["cells", cell]) if s.id.to_string() == *id => {
                Some(format!("{} {cell}", s.name))
            }
            _ => None,
        })
}

fn plain(value: &Value) -> (&'static str, String) {
    match value {
        Value::Null => ("empty", String::new()),
        Value::String(s) => ("text", s.clone()),
        Value::Number(n) => ("number", n.to_string()),
        Value::Bool(b) => ("bool", b.to_string()),
        Value::Array(_) | Value::Object(_) => (
            "protected",
            rich_cell_text(value).unwrap_or_else(|| "構造化セル".into()),
        ),
    }
}

fn display(
    book: &SheetFile,
    value: Result<Value, Problem>,
    format: Option<&str>,
    computed: bool,
) -> Display {
    match value {
        // Arithmetic on an empty cell is empty, neither zero nor an error.
        Ok(Value::Null) if computed => Display {
            kind: "blank",
            text: "—".into(),
            detail: Some("計算に使うセルが空のため、結果も空です。".into()),
        },
        Ok(value) => {
            let (kind, text) = plain(&value);
            Display {
                kind,
                text: format
                    .and_then(|pattern| display_text(&value, pattern))
                    .unwrap_or(text),
                detail: None,
            }
        }
        Err(p) => {
            let text = match p.kind {
                Some("div_by_zero") => "0で割っています",
                Some("circular_reference") => "循環参照",
                Some("unresolved_reference") => "参照先なし",
                Some("type_mismatch") => "型が合いません",
                Some("range_mismatch") => "範囲が合いません",
                Some("invalid_date") => "日付が不正",
                Some("invalid_number") => "数値が不正",
                Some("invalid_argument") => "引数が不正",
                Some("invalid_formula") => "式の誤り",
                _ => "対応外の式",
            };
            let origin = locate(book, &p.location).map(|at| format!("（{at}）"));
            Display {
                kind: "error",
                text: text.into(),
                detail: Some(p.message + &origin.unwrap_or_default()),
            }
        }
    }
}

pub(super) fn calculate(book: &SheetFile) -> (Vec<SheetView>, Figures) {
    let mut eval = Evaluator::new(book);
    let sheets = book
        .sheets
        .iter()
        .map(|sheet| match sheet {
            Sheet::Table(t) => SheetView::Table {
                id: t.id,
                name: t.name.clone(),
                columns: t.columns.iter().map(ColumnView::from).collect(),
                rows: t
                    .rows
                    .iter()
                    .map(|row| RowView {
                        id: row.id,
                        cells: row
                            .cells
                            .iter()
                            .map(|(id, v)| (id.clone(), CellValue::from(v)))
                            .collect(),
                        display: t
                            .columns
                            .iter()
                            .map(|col| {
                                // Amounts are stored in the smallest unit; only the yen
                                // has no minor unit to place.
                                let format = col.format.as_deref().or_else(|| {
                                    (col.currency.as_deref() == Some("JPY")).then_some("¥#,##0")
                                });
                                let value = eval.table_cell(t, row, col);
                                (
                                    col.id.to_string(),
                                    display(book, value, format, col.is_computed()),
                                )
                            })
                            .collect(),
                    })
                    .collect(),
            },
            Sheet::Layout(s) => SheetView::Layout {
                id: s.id,
                name: s.name.clone(),
                grid: s.grid.clone(),
                cells: s
                    .cells
                    .iter()
                    .map(|c| LayoutCell {
                        reference: c.reference.clone(),
                        value: CellValue::from(&c.value),
                        display: display(
                            book,
                            eval.layout_cell(s, c),
                            c.format.as_deref(),
                            c.value
                                .as_str()
                                .is_some_and(|v| v.trim_start().starts_with('=')),
                        ),
                        style: c.style.clone(),
                    })
                    .collect(),
            },
            Sheet::Unknown { raw } => SheetView::Unknown {
                id: raw["id"].as_str().unwrap_or_default().into(),
                name: raw
                    .get("name")
                    .and_then(|n| n.as_str())
                    .unwrap_or("未対応のシート")
                    .into(),
                source_kind: raw["kind"].as_str().unwrap_or_default().into(),
            },
        })
        .collect();
    let figures = book
        .named_ranges
        .iter()
        .filter_map(|named| {
            let target = named.target.as_ref()?;
            let Sheet::Layout(sheet) = find_sheet(book, &target.sheet).ok()? else {
                return None;
            };
            cell_address(&target.range).ok()?;
            Some(Figure {
                name: named.name.clone(),
                sheet_id: sheet.id,
                reference: target.range.to_ascii_uppercase(),
            })
        })
        .collect();
    (sheets, figures)
}

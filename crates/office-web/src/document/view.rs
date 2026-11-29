use office_core::{Block, CellValue, Column, DocHeader, Document, Grid, Id, Meta, Sheet, Slide};
use serde::Serialize;
use std::collections::BTreeMap;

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
    },
    Jslide {
        header: Meta,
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
            Document::Sheet(s) => Self::Jsheet {
                header: s.meta,
                sheets: s.sheets.into_iter().map(SheetView::from).collect(),
            },
            Document::Slides(s) => Self::Jslide {
                header: s.meta,
                slides: s.slides,
            },
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub(super) enum SheetView {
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
pub(super) struct ColumnView {
    id: Id,
    name: String,
    #[serde(rename = "type")]
    column_type: String,
    formula: Option<String>,
    currency: Option<String>,
    values: Option<Vec<String>>,
    editable: bool,
}

impl From<Column> for ColumnView {
    fn from(c: Column) -> Self {
        Self {
            editable: c.allows_scalar_edit(),
            id: c.id,
            name: c.name,
            column_type: c.column_type,
            formula: c.formula,
            currency: c.currency,
            values: c.values,
        }
    }
}

#[derive(Debug, Serialize)]
pub(super) struct RowView {
    id: Id,
    cells: BTreeMap<String, CellValue>,
}

#[derive(Debug, Serialize)]
pub(super) struct LayoutCell {
    #[serde(rename = "ref")]
    reference: String,
    value: CellValue,
}

impl From<Sheet> for SheetView {
    fn from(sheet: Sheet) -> Self {
        match sheet {
            Sheet::Table(t) => Self::Table {
                id: t.id,
                name: t.name,
                columns: t.columns.into_iter().map(ColumnView::from).collect(),
                rows: t
                    .rows
                    .into_iter()
                    .map(|r| RowView {
                        id: r.id,
                        cells: r
                            .cells
                            .into_iter()
                            .map(|(id, v)| (id, CellValue::from(&v)))
                            .collect(),
                    })
                    .collect(),
            },
            Sheet::Layout(l) => Self::Layout {
                id: l.id,
                name: l.name,
                grid: l.grid,
                cells: l
                    .cells
                    .into_iter()
                    .map(|c| LayoutCell {
                        reference: c.reference,
                        value: CellValue::from(&c.value),
                    })
                    .collect(),
            },
            Sheet::Unknown { raw } => Self::Unknown {
                id: raw["id"].as_str().unwrap_or_default().into(),
                name: raw
                    .get("name")
                    .and_then(|n| n.as_str())
                    .unwrap_or("未対応のシート")
                    .into(),
                source_kind: raw["kind"].as_str().unwrap_or_default().into(),
            },
        }
    }
}

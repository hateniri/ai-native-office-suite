use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

#[derive(Debug, Serialize)]
pub struct Workbook {
    pub sheets: Vec<Sheet>,
    pub page_defaults: PageSettings,
    pub date_1904: bool,
    pub warnings: Vec<Warning>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Warning {
    pub code: &'static str,
    pub location: String,
    pub severity: &'static str,
    pub message: String,
}

impl Warning {
    pub(crate) fn new(code: &'static str, location: &str, message: impl Into<String>) -> Self {
        Self {
            code,
            location: location.into(),
            severity: "warning",
            message: message.into(),
        }
    }
}

#[derive(Debug, Default, Serialize)]
pub struct Sheet {
    pub name: String,
    pub visibility: String,
    /// Used extent, including merges. The source's dimension hint can span the whole grid.
    pub max_row: u32,
    pub max_column: u32,
    pub declared_dimension: Option<String>,
    pub default_column_width: Option<f64>,
    pub base_column_width: Option<u32>,
    pub default_row_height: Option<f64>,
    pub columns: BTreeMap<u32, f64>,
    pub rows: BTreeMap<u32, f64>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub column_styles: Vec<StyleRange>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub row_styles: Vec<StyleRange>,
    pub hidden_columns: BTreeSet<u32>,
    pub hidden_rows: BTreeSet<u32>,
    pub default_rows_hidden: bool,
    pub visible_rows: BTreeSet<u32>,
    pub merges: Vec<String>,
    pub page: PageSettings,
    pub cells: Vec<Cell>,
    pub images: Vec<Image>,
}

/// ECMA-376 worksheet pageSetup defaults. Margin overrides are expressed in inches.
#[derive(Clone, Debug, Serialize)]
pub struct PageSettings {
    pub paper_size: u32,
    pub orientation: String,
    pub use_printer_defaults: bool,
    pub margins: BTreeMap<String, f64>,
    pub fit_to_page: bool,
    pub fit_to_width: u32,
    pub fit_to_height: u32,
    pub print_areas: Vec<String>,
    pub row_breaks: Vec<u32>,
    pub column_breaks: Vec<u32>,
}

impl Default for PageSettings {
    fn default() -> Self {
        Self {
            paper_size: 1,
            orientation: "default".into(),
            use_printer_defaults: true,
            margins: BTreeMap::new(),
            fit_to_page: false,
            fit_to_width: 1,
            fit_to_height: 1,
            print_areas: Vec::new(),
            row_breaks: Vec::new(),
            column_breaks: Vec::new(),
        }
    }
}

#[derive(Debug, Serialize)]
pub struct Cell {
    #[serde(rename = "ref")]
    pub reference: String,
    pub value: Value,
    pub formula: Option<String>,
    pub cached_value: Option<Value>,
    pub number_format: Rc<str>,
    pub style: Rc<Style>,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum Value {
    Empty,
    String(Rc<str>),
    Number(serde_json::Number),
    Boolean(bool),
    Error(String),
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Style {
    pub font: Font,
    pub fill: Fill,
    /// OOXML side name to line style, including edges present only on a merge follower.
    pub borders: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub diagonal_direction: Option<DiagonalDirection>,
    pub alignment: Alignment,
}

/// An explicitly formatted interval on one axis, including absent cells.
/// Both bounds are one-based and inclusive.
#[derive(Debug, PartialEq, Serialize)]
pub struct StyleRange {
    pub first: u32,
    pub last: u32,
    #[serde(flatten)]
    pub format: CellFormat,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct CellFormat {
    pub style: Rc<Style>,
    pub number_format: Rc<str>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub additional_alignment: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub protection: Option<BTreeMap<String, String>>,
}

impl Default for CellFormat {
    fn default() -> Self {
        Self {
            style: Rc::default(),
            number_format: "General".into(),
            additional_alignment: BTreeMap::new(),
            protection: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DiagonalDirection {
    Up,
    Down,
    Both,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Font {
    pub name: Option<String>,
    pub size: Option<f64>,
    pub bold: bool,
    pub italic: bool,
    #[serde(flatten)]
    pub attributes: FontAttributes,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct FontAttributes {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<BTreeMap<String, String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub underline: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub strike: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub family: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub charset: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scheme: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Fill {
    pub pattern: Option<String>,
    pub foreground: BTreeMap<String, String>,
    pub background: BTreeMap<String, String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Alignment {
    pub horizontal: Option<String>,
    pub wrap_text: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vertical: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub indent: Option<u32>,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Image {
    pub part: String,
    pub sha256: String,
    pub anchor: Anchor,
}

/// Markers are one-based A1 cells. Native offsets, sizes and absolute positions are in EMUs.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Anchor {
    pub kind: String,
    pub from: Option<Marker>,
    pub to: Option<Marker>,
    pub position: Option<[i64; 2]>,
    pub extent: Option<[i64; 2]>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Marker {
    pub cell: String,
    pub column_offset: i64,
    pub row_offset: i64,
}

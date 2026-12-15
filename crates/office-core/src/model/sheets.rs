use super::{Extra, Format, Id, Meta, Page, Version};
use serde::{Deserialize, Deserializer, Serialize, de};
use serde_json::Value;
use std::collections::BTreeMap;
mod widths;
pub(crate) use widths::read_column_spelling;
pub use widths::{WidthPx, column_letters};

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct SheetFile {
    pub format: Format,
    pub format_version: Version,
    pub id: Id,
    pub meta: Meta,
    pub sheets: Vec<Sheet>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub named_ranges: Vec<NamedRange>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub themes: Option<Extra>,
    #[serde(flatten)]
    pub extra: Extra,
    #[serde(skip)]
    pub warnings: Vec<crate::Issue>,
    #[serde(skip)]
    pub package: Option<super::PackageContents>,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct NamedRange {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<RangeTarget>,
    // Some(Null) differs from a missing named value.
    #[serde(
        default,
        deserialize_with = "present_value",
        skip_serializing_if = "Option::is_none"
    )]
    pub value: Option<Value>,
    #[serde(flatten)]
    pub extra: Extra,
}

fn present_value<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Value>, D::Error> {
    Value::deserialize(d).map(Some)
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct RangeTarget {
    pub sheet: String,
    pub range: String,
    #[serde(flatten)]
    pub extra: Extra,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Sheet {
    Table(TableSheet),
    Layout(LayoutSheet),
    Unknown {
        #[serde(flatten)]
        raw: Extra,
    },
}

impl<'de> Deserialize<'de> for Sheet {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let raw = Extra::deserialize(d)?;
        match raw.get("kind").and_then(Value::as_str) {
            Some("table") => crate::json::typed::<TableSheet>(&Value::Object(raw))
                .map(Self::Table)
                .map_err(de::Error::custom),
            Some("layout") => {
                let sheet = crate::json::typed::<LayoutSheet>(&Value::Object(raw))
                    .map_err(de::Error::custom)?;
                if sheet
                    .grid
                    .column_widths_px
                    .keys()
                    .any(|k| *k > sheet.grid.columns)
                {
                    return Err(de::Error::custom(
                        "column_widths_px の列がグリッドの範囲外です。",
                    ));
                }
                Ok(Self::Layout(sheet))
            }
            Some(_) => {
                raw.get("id")
                    .and_then(Value::as_str)
                    .ok_or_else(|| de::Error::missing_field("id"))?
                    .parse::<Id>()
                    .map_err(de::Error::custom)?;
                Ok(Self::Unknown { raw })
            }
            None => Err(de::Error::custom("sheet needs a kind string")),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct TableSheet {
    pub id: Id,
    pub kind: String,
    pub name: String,
    pub columns: Vec<Column>,
    pub rows: Vec<Row>,
    #[serde(flatten)]
    pub extra: Extra,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Column {
    pub id: Id,
    pub name: String,
    #[serde(rename = "type")]
    pub column_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub currency: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub values: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub formula: Option<String>,
    #[serde(
        default,
        deserialize_with = "widths::optional",
        skip_serializing_if = "Option::is_none"
    )]
    pub width_px: Option<WidthPx>,
    #[serde(flatten)]
    pub extra: Extra,
}

impl Column {
    pub fn is_computed(&self) -> bool {
        self.formula.is_some() || self.column_type == "formula"
    }

    pub fn allows_scalar_edit(&self) -> bool {
        !self.is_computed()
            && matches!(
                self.column_type.as_str(),
                "text"
                    | "number"
                    | "currency"
                    | "bool"
                    | "enum"
                    | "date"
                    | "datetime"
                    | "link"
                    | "attachment"
            )
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Row {
    pub id: Id,
    pub cells: Extra,
    #[serde(flatten)]
    pub extra: Extra,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct LayoutSheet {
    pub id: Id,
    pub kind: String,
    pub name: String,
    pub grid: Grid,
    pub cells: Vec<Cell>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub merges: Vec<RangeStyle>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub borders: Vec<RangeStyle>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub print: Option<PrintSettings>,
    #[serde(flatten)]
    pub extra: Extra,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Grid {
    pub columns: u32,
    pub rows: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page: Option<Page>,
    #[serde(default, with = "widths", skip_serializing_if = "BTreeMap::is_empty")]
    pub column_widths_px: std::sync::Arc<BTreeMap<u32, WidthPx>>,
    #[serde(flatten)]
    pub extra: Extra,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct PrintSettings {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fit_to_page: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub repeat_rows: Option<Vec<u32>>,
    #[serde(flatten)]
    pub extra: Extra,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Cell {
    #[serde(rename = "ref")]
    pub reference: String,
    pub value: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub style: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
    #[serde(flatten)]
    pub extra: Extra,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct RangeStyle {
    pub range: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub preset: Option<String>,
    #[serde(flatten)]
    pub extra: Extra,
}

impl SheetFile {
    pub(crate) fn prepare_cells_for_save(&mut self) {
        for sheet in &mut self.sheets {
            let Sheet::Table(table) = sheet else { continue };
            for column in &table.columns {
                let key = column.id.to_string();
                let computed = column.is_computed();
                for row in &mut table.rows {
                    let cell = row.cells.entry(&key).or_insert(Value::Null);
                    if computed {
                        *cell = Value::Null;
                    }
                }
            }
        }
    }
}

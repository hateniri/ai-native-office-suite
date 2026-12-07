use super::{Extra, Format, Id, Meta, Page, Version};
use serde::{Deserialize, Deserializer, Serialize, Serializer, de};
use serde_json::{Number, Value};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct SheetFile {
    pub format: Format,
    #[serde(serialize_with = "write_sheet_version")]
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
}

fn write_sheet_version<S: Serializer>(_: &Version, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_str(Format::Jsheet.current_version())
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
        let mut raw = Extra::deserialize(d)?;
        match raw.get("kind").and_then(Value::as_str) {
            Some("table") => crate::json::typed::<TableSheet>(&Value::Object(raw))
                .map(Self::Table)
                .map_err(de::Error::custom),
            Some("layout") => {
                migrate_layout_fields(&mut raw).map_err(de::Error::custom)?;
                crate::json::typed::<LayoutSheet>(&Value::Object(raw))
                    .map(Self::Layout)
                    .map_err(de::Error::custom)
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
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dimensions: Option<Box<LayoutDimensions>>,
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
pub struct LayoutDimensions {
    pub column_width_unit: String,
    pub row_height_unit: String,
    pub default_column_width: Option<Number>,
    pub base_column_width: Option<u32>,
    pub default_row_height: Option<Number>,
    pub column_widths: BTreeMap<u32, Number>,
    pub row_heights: BTreeMap<u32, Number>,
    #[serde(flatten)]
    pub extra: Extra,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Grid {
    pub columns: u32,
    pub rows: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page: Option<Page>,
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
    /// Source result for comparison. Evaluation always follows the formula in value.
    #[serde(
        default,
        deserialize_with = "present_value",
        skip_serializing_if = "Option::is_none"
    )]
    pub cached_value: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub style: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
    #[serde(flatten)]
    pub extra: Extra,
}

impl Cell {
    pub fn formula(&self) -> Option<&str> {
        self.value
            .as_str()
            .filter(|s| s.trim_start().starts_with('='))
    }

    pub fn formula_value(source: &str) -> Value {
        Value::String(if source.starts_with('=') {
            source.to_owned()
        } else {
            format!("={source}")
        })
    }
}

/// Move the two provisional XLSX fields before reading or comparing layout members.
/// A legacy null in value meant there was no source cache.
pub(crate) fn migrate_layout_fields(sheet: &mut Extra) -> Result<(), &'static str> {
    if let Some(dimensions) = sheet.remove("x-xlsx:dimensions")
        && sheet.insert("dimensions".into(), dimensions).is_some()
    {
        return Err("layout contains both dimensions and x-xlsx:dimensions");
    }
    if let Some(cells) = sheet.get_mut("cells").and_then(Value::as_array_mut) {
        for cell in cells.iter_mut().filter_map(Value::as_object_mut) {
            let Some(formula) = cell.remove("x-xlsx:formula") else {
                continue;
            };
            let formula = formula.as_str().ok_or("x-xlsx:formula must be a string")?;
            if cell.contains_key("cached_value") {
                return Err("layout cell contains both cached_value and x-xlsx:formula");
            }
            let cache = cell
                .insert("value".into(), Cell::formula_value(formula))
                .ok_or("layout cell is missing value")?;
            if !cache.is_null() {
                cell.insert("cached_value".into(), cache);
            }
        }
    }
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct RangeStyle {
    pub range: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub preset: Option<String>,
    #[serde(flatten)]
    pub extra: Extra,
}

impl RangeStyle {
    /// Set one of the individual border overrides in FORMAT_SPEC §4.4.
    /// The flattened representation preserves the wire order and unknown attributes.
    pub fn set_border_override(&mut self, side: &str, line: &str) -> bool {
        if matches!(side, "top" | "bottom" | "left" | "right")
            && matches!(
                line,
                "thin" | "medium" | "thick" | "double" | "hair" | "dotted" | "dashed"
            )
        {
            self.extra.insert(side.to_owned(), Value::from(line));
            return true;
        }
        false
    }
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

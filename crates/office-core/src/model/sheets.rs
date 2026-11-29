use super::{Extra, Format, Id, Meta, Version};
use serde::{Deserialize, Deserializer, Serialize, de};
use serde_json::Value;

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
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct NamedRange {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<RangeTarget>,
    // A named value may explicitly be null; extra preserves that distinction.
    #[serde(flatten)]
    pub extra: Extra,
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
            Some("table") => TableSheet::deserialize(Value::Object(raw))
                .map(Self::Table)
                .map_err(de::Error::custom),
            Some("layout") => LayoutSheet::deserialize(Value::Object(raw))
                .map(Self::Layout)
                .map_err(de::Error::custom),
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
    pub print: Option<Extra>,
    #[serde(flatten)]
    pub extra: Extra,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Grid {
    pub columns: u32,
    pub rows: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page: Option<Extra>,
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

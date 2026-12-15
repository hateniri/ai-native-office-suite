use super::{Column, Sheet, SheetFile};
use serde::{Deserialize, Deserializer, Serialize, Serializer, de, ser::SerializeMap};
use serde_json::{Number, value::RawValue};
use std::{collections::BTreeMap, sync::Arc};

/// A validated JSON number together with its original decimal spelling.
#[derive(Debug, Clone)]
pub struct WidthPx(Box<RawValue>);
impl PartialEq for WidthPx {
    fn eq(&self, other: &Self) -> bool {
        self.as_str() == other.as_str()
    }
}
impl WidthPx {
    pub fn parse(raw: &str) -> Result<Self, String> {
        let n: Number = serde_json::from_str(raw).map_err(|e| e.to_string())?;
        if !n.as_f64().is_some_and(|x| x.is_finite() && x > 0.0) {
            return Err("列幅は正の有限数で指定してください。".into());
        }
        RawValue::from_string(raw.trim().to_owned())
            .map(Self)
            .map_err(|e| e.to_string())
    }
    pub fn as_str(&self) -> &str {
        self.0.get()
    }
}
impl Serialize for WidthPx {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.0.serialize(s)
    }
}
impl<'de> Deserialize<'de> for WidthPx {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let number = Number::deserialize(d)?;
        Self::parse(number.as_str()).map_err(de::Error::custom)
    }
}
pub fn column_letters(mut n: u32) -> String {
    let mut letters = Vec::new();
    while n > 0 {
        n -= 1;
        letters.push(b'A' + (n % 26) as u8);
        n /= 26;
    }
    letters.reverse();
    String::from_utf8(letters).expect("ASCII column letters")
}
pub(super) fn optional<'de, D: Deserializer<'de>>(d: D) -> Result<Option<WidthPx>, D::Error> {
    WidthPx::deserialize(d).map(Some)
}
pub(super) fn deserialize<'de, D: Deserializer<'de>>(
    d: D,
) -> Result<Arc<BTreeMap<u32, WidthPx>>, D::Error> {
    BTreeMap::<String, WidthPx>::deserialize(d)?
        .into_iter()
        .map(|(key, width)| {
            let (col, _) = crate::operations::cell_address(&format!("{key}1"))
                .map_err(|e| de::Error::custom(e.message))?;
            if column_letters(col) != key {
                return Err(de::Error::custom(
                    "列幅のキーは大文字の列記号で指定してください。",
                ));
            }
            Ok((col, width))
        })
        .collect::<Result<BTreeMap<_, _>, _>>()
        .map(Arc::new)
}
pub(super) fn serialize<S: Serializer>(
    widths: &BTreeMap<u32, WidthPx>,
    s: S,
) -> Result<S::Ok, S::Error> {
    let mut map = s.serialize_map(Some(widths.len()))?;
    for (col, width) in widths {
        map.serialize_entry(&column_letters(*col), width)?;
    }
    map.end()
}

#[derive(Deserialize)]
struct RawColumn<'a> {
    #[serde(borrow)]
    width_px: Option<&'a RawValue>,
}

pub(crate) fn read_column_spelling(col: &mut Column, text: &str) -> Result<(), String> {
    if col.width_px.is_some() {
        let raw: RawColumn = serde_json::from_str(text).map_err(|e| e.to_string())?;
        col.width_px = raw.width_px.map(|r| WidthPx::parse(r.get())).transpose()?;
    }
    Ok(())
}

impl SheetFile {
    /// Generic JSON numbers normalize exponent case and signs. Recover the
    /// spelling only at the two declared owners, after schema validation.
    pub(crate) fn read_width_spellings(&mut self, text: &str) -> Result<(), String> {
        let has = self.sheets.iter().any(|s| match s {
            Sheet::Table(t) => t.columns.iter().any(|c| c.width_px.is_some()),
            Sheet::Layout(l) => !l.grid.column_widths_px.is_empty(),
            _ => false,
        });
        if !has {
            return Ok(());
        }
        #[derive(Deserialize)]
        struct RawBook<'a> {
            #[serde(borrow)]
            sheets: Vec<&'a RawValue>,
        }
        #[derive(Deserialize)]
        struct RawTable<'a> {
            #[serde(borrow)]
            columns: Vec<&'a RawValue>,
        }
        #[derive(Deserialize)]
        struct RawLayout<'a> {
            #[serde(borrow)]
            grid: RawGrid<'a>,
        }
        #[derive(Deserialize)]
        struct RawGrid<'a> {
            #[serde(borrow)]
            column_widths_px: BTreeMap<String, &'a RawValue>,
        }
        let raw: RawBook = serde_json::from_str(text).map_err(|e| e.to_string())?;
        for (sheet, raw) in self.sheets.iter_mut().zip(raw.sheets) {
            match sheet {
                Sheet::Table(t) if t.columns.iter().any(|c| c.width_px.is_some()) => {
                    let raw: RawTable =
                        serde_json::from_str(raw.get()).map_err(|e| e.to_string())?;
                    for (col, raw) in t.columns.iter_mut().zip(raw.columns) {
                        read_column_spelling(col, raw.get())?;
                    }
                }
                Sheet::Layout(l) if !l.grid.column_widths_px.is_empty() => {
                    let raw: RawLayout =
                        serde_json::from_str(raw.get()).map_err(|e| e.to_string())?;
                    for (key, width) in Arc::make_mut(&mut l.grid.column_widths_px) {
                        *width =
                            WidthPx::parse(raw.grid.column_widths_px[&column_letters(*key)].get())?;
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }

    pub(crate) fn copy_width_spellings(&mut self, source: &Self) {
        for (dest, src) in self.sheets.iter_mut().zip(&source.sheets) {
            match (dest, src) {
                (Sheet::Table(a), Sheet::Table(b)) => {
                    for (a, b) in a.columns.iter_mut().zip(&b.columns) {
                        a.width_px.clone_from(&b.width_px);
                    }
                }
                (Sheet::Layout(a), Sheet::Layout(b)) => {
                    a.grid.column_widths_px.clone_from(&b.grid.column_widths_px)
                }
                _ => {}
            }
        }
    }
}

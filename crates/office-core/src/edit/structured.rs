use super::{TextEdit, checked_text, edit_blocks, edit_jmd};
use crate::{
    CURRENT_VERSION, Document, Id, SaveError, SaveMode, Sheet, SheetFile, SlidesFile, load_text,
    save,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashSet;

/// Numeric literals cross the browser boundary as text so that editing does
/// not pass through an IEEE-754 double. Structured cells are display-only.
#[derive(Debug, PartialEq, Deserialize, Serialize)]
#[serde(
    tag = "kind",
    content = "value",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub enum CellValue {
    Empty,
    Text(String),
    Number(String),
    Bool(bool),
    #[serde(skip_deserializing)]
    Protected(String),
}

impl From<&Value> for CellValue {
    fn from(value: &Value) -> Self {
        match value {
            Value::Null => Self::Empty,
            Value::String(s) => Self::Text(s.clone()),
            Value::Number(n) => Self::Number(n.to_string()),
            Value::Bool(b) => Self::Bool(*b),
            _ => Self::Protected(value.to_string()),
        }
    }
}

impl CellValue {
    fn json(&self) -> Result<Value, SaveError> {
        Ok(match self {
            Self::Empty => Value::Null,
            Self::Text(s) => Value::String(checked_text(s)?),
            Self::Number(s) => Value::Number(
                s.parse()
                    .map_err(|_| SaveError("数値を JSON の十進表記で入力してください。".into()))?,
            ),
            Self::Bool(b) => Value::Bool(*b),
            Self::Protected(_) => return Err(SaveError("構造化セルは読み取り専用です。".into())),
        })
    }
}

#[derive(Debug, Eq, Hash, PartialEq, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum CellTarget {
    Table { row_id: Id, column_id: Id },
    Layout { reference: String },
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CellEdit {
    pub sheet_id: Id,
    pub target: CellTarget,
    pub value: CellValue,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SlideField {
    Title,
    Notes,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SlideTextEdit {
    pub slide_id: Id,
    pub field: SlideField,
    pub text: String,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(untagged)]
pub enum FileEdit {
    Block(TextEdit),
    Cell(CellEdit),
    Slide(SlideTextEdit),
}

/// Apply edits to one single-text source. None instructs a caller to retain
/// its original bytes. No failed or partially applied batch produces output.
pub fn edit_file(source: &[u8], edits: &[FileEdit]) -> Result<Option<Vec<u8>>, SaveError> {
    if edits.is_empty() {
        return Ok(None);
    }
    let doc = load_text(source).map_err(|e| SaveError(e.to_string()))?;
    let (changed, doc) = match doc {
        Document::Doc(jmd) => {
            let blocks = edits
                .iter()
                .map(|e| match e {
                    FileEdit::Block(b) => Ok(b),
                    _ => Err(wrong_format()),
                })
                .collect::<Result<Vec<_>, _>>()?;
            return edit_jmd(jmd, blocks);
        }
        Document::Sheet(mut book) => (edit_cells(&mut book, edits)?, Document::Sheet(book)),
        Document::Slides(mut deck) => (edit_slides(&mut deck, edits)?, Document::Slides(deck)),
    };
    if !changed {
        return Ok(None);
    }
    checked_json_save(source, doc).map(Some)
}

fn wrong_format() -> SaveError {
    SaveError("この形式では指定の編集を適用できません。".into())
}

fn unique<I: Iterator>(mut matches: I, what: &str) -> Result<I::Item, SaveError> {
    let first = matches
        .next()
        .ok_or_else(|| SaveError(format!("{what}が見つかりません。")))?;
    if matches.next().is_some() {
        return Err(SaveError(format!("{what}の指定が重複しています。")));
    }
    Ok(first)
}

fn edit_cells(book: &mut SheetFile, edits: &[FileEdit]) -> Result<bool, SaveError> {
    let mut changed = false;
    let mut seen = HashSet::new();
    for op in edits {
        let FileEdit::Cell(edit) = op else {
            return Err(wrong_format());
        };
        if !seen.insert((edit.sheet_id, &edit.target)) {
            return Err(SaveError("同じセルが二重に指定されています。".into()));
        }
        let sheet = unique(
            book.sheets.iter_mut().filter(|s| match s {
                Sheet::Table(t) => t.id == edit.sheet_id,
                Sheet::Layout(l) => l.id == edit.sheet_id,
                Sheet::Unknown { raw } => raw["id"].as_str() == Some(&edit.sheet_id.to_string()),
            }),
            "シート",
        )?;
        let next = edit.value.json()?;
        use crate::operations::{CellWrite, set_layout_cell, set_row_cells};
        changed |= match (sheet, &edit.target) {
            (Sheet::Table(t), CellTarget::Table { row_id, column_id }) => set_row_cells(
                t,
                *row_id,
                crate::Extra::from_iter([(column_id.to_string(), next)]),
                CellWrite::ExistingScalar,
            ),
            (Sheet::Layout(s), CellTarget::Layout { reference }) => {
                set_layout_cell(s, reference, next, CellWrite::ExistingScalar)
            }
            _ => {
                return Err(SaveError(
                    "対象のシートではこのセルを編集できません。".into(),
                ));
            }
        }
        .map_err(|p| SaveError(p.message))?;
    }
    Ok(changed)
}

fn edit_slides(deck: &mut SlidesFile, edits: &[FileEdit]) -> Result<bool, SaveError> {
    let mut changed = false;
    let mut seen = HashSet::new();
    let mut blocks = Vec::new();
    for op in edits {
        match op {
            FileEdit::Block(b) => blocks.push(b),
            FileEdit::Slide(edit) => {
                if !seen.insert((edit.slide_id, edit.field)) {
                    return Err(SaveError(
                        "スライドの同じ項目が二重に指定されています。".into(),
                    ));
                }
                let slide = unique(
                    deck.slides.iter_mut().filter(|s| s.id == edit.slide_id),
                    "スライド",
                )?;
                let text = checked_text(&edit.text)?;
                match edit.field {
                    SlideField::Title if slide.title.as_deref().unwrap_or("") != text => {
                        slide.title = Some(text)
                    }
                    SlideField::Notes if slide.notes != text => slide.notes = text,
                    _ => continue,
                }
                changed = true;
            }
            FileEdit::Cell(_) => return Err(wrong_format()),
        }
    }
    let groups = deck.slides.iter_mut().flat_map(|s| {
        s.blocks
            .iter_mut()
            .map(|g| &mut g.items)
            .chain(std::iter::once(&mut s.notes_blocks))
    });
    Ok(edit_blocks(groups, blocks, crate::Format::Jslide)? || changed)
}

pub(crate) fn checked_json_model(mut expected: Document) -> Result<Vec<u8>, SaveError> {
    let bytes = save(&expected, SaveMode::SingleText)?;
    let actual = load_text(&bytes).map_err(|e| SaveError(e.to_string()))?;
    *expected.version_mut() = CURRENT_VERSION.parse().expect("current version");
    expected.warnings_mut().clear();
    if expected != actual {
        return Err(SaveError("保存すると指定した編集以外の値が変わります。数式列の保存値と空セルを確認してください。".into()));
    }
    Ok(bytes)
}

pub(crate) fn checked_json_save(source: &[u8], expected: Document) -> Result<Vec<u8>, SaveError> {
    let bytes = checked_json_model(expected)?;
    // The typed model cannot distinguish omitted optional fields from an
    // explicit null or empty list. Refuse a write that would erase a source key.
    let read_json =
        |raw: &[u8]| serde_json::from_slice::<Value>(raw).map_err(|e| SaveError(e.to_string()));
    let mut original = read_json(source)?;
    crate::normalize_value(&mut original, "", &mut false).map_err(|e| SaveError(e.message))?;
    check_members(&original, &read_json(&bytes)?, "")?;
    Ok(bytes)
}

fn check_members(before: &Value, after: &Value, path: &str) -> Result<(), SaveError> {
    let result = check_value_members(before, after, path);
    if result.is_ok() || before["format"] != "jsheet" {
        return result;
    }
    // Renamed layout fields and invalidated formula caches can legitimately
    // remove keys. Only retry against that projection when a key was lost.
    let mut normalized = before.clone();
    if let Some(sheets) = normalized["sheets"].as_array_mut() {
        for (i, sheet) in sheets
            .iter_mut()
            .enumerate()
            .filter(|(_, s)| s["kind"] == "layout")
        {
            crate::model::migrate_layout_fields(sheet.as_object_mut().expect("layout object"))
                .map_err(|e| SaveError(e.into()))?;
            // An edit to the formula invalidates only that cell's source cache.
            if let Some(cells) = sheet["cells"].as_array_mut() {
                for (j, cell) in cells.iter_mut().enumerate() {
                    if let Some(cell) = cell.as_object_mut()
                        && cell.get("value") != after["sheets"][i]["cells"][j].get("value")
                    {
                        cell.remove("cached_value");
                    }
                }
            }
        }
    }
    check_value_members(&normalized, after, path)
}

fn check_value_members(before: &Value, after: &Value, path: &str) -> Result<(), SaveError> {
    match before {
        Value::Object(object) => {
            for (key, v) in object {
                let path = format!("{path}/{}", crate::json::escape_pointer(key));
                let next = after
                    .get(key)
                    .ok_or_else(|| SaveError(format!("保存すると項目 {path} が失われます。")))?;
                check_value_members(v, next, &path)?;
            }
        }
        Value::Array(items) => {
            for (i, v) in items.iter().enumerate() {
                let path = format!("{path}/{i}");
                let next = after
                    .get(i)
                    .ok_or_else(|| SaveError(format!("保存すると項目 {path} が失われます。")))?;
                check_value_members(v, next, &path)?;
            }
        }
        _ => {}
    }
    Ok(())
}

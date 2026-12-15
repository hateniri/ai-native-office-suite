mod common;
mod extensions;
mod seal;
mod transaction;
pub use common::CommonEdit;
pub use transaction::edit_file_grouped;
mod geometry;
mod layout;
mod problem;
mod references;
mod sheet_ops;
pub use geometry::{Axis as SheetAxis, Splice as SheetSplice};
pub use layout::LayoutUndo;
pub use problem::{Referrer, SheetEditError, StructureError};
pub use sheet_ops::{CellPatch, SheetOperation, SheetOperationEdit};

use super::{TextEdit, checked_text, edit_blocks, edit_jmd};
use crate::{
    Block, BlockKind, CURRENT_VERSION, Document, Id, Inline, InlineKind, InlineValue, SaveError,
    Sheet, SheetFile, SlidesFile, load, load_text, package, save_text,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashSet;

/// Numeric literals cross the browser boundary as text so that editing does
/// not pass through an IEEE-754 double. Structured cells are display-only.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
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

#[derive(Clone, Debug, Eq, Hash, PartialEq, Deserialize, Serialize)]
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
    Sheet(SheetOperationEdit),
    Common(CommonEdit),
}

/// Apply edits in the source container. None instructs a caller to retain
/// its original bytes. No failed or partially applied batch produces output.
pub fn edit_file(source: &[u8], edits: &[FileEdit]) -> Result<Option<Vec<u8>>, SaveError> {
    edit_file_with_inverse(source, edits)
        .map(|(bytes, _)| bytes)
        .map_err(|e| SaveError(e.to_string()))
}

/// Apply an ordered sheet transaction. New sheet operations return executable
/// inverses in reverse order, including any scalar edits in the same batch.
pub fn edit_file_with_inverse(
    source: &[u8],
    edits: &[FileEdit],
) -> Result<(Option<Vec<u8>>, Vec<FileEdit>), SheetEditError> {
    if edits.iter().any(|e| matches!(e, FileEdit::Common(_))) {
        return edit_file_grouped(source, edits)
            .map(|(bytes, groups)| (bytes, groups.into_iter().rev().flatten().collect()));
    }
    if edits.is_empty() {
        return Ok((None, Vec::new()));
    }
    let doc = load(source).map_err(|e| SaveError(e.to_string()))?;
    let reversible = edits.iter().any(|e| matches!(e, FileEdit::Sheet(_)));
    if reversible {
        if !matches!(doc, Document::Sheet(_)) {
            return Err(wrong_format().into());
        }
        // Verify every original member before an operation can intentionally
        // remove a row, column or sparse cell from the canonical representation.
        check_json_source(source, doc.clone())?;
    }
    let mut inverse = Vec::new();
    let (changed, doc) = match doc {
        Document::Doc(jmd) => {
            let blocks = edits
                .iter()
                .map(|e| match e {
                    FileEdit::Block(b) => Ok(b),
                    _ => Err(wrong_format()),
                })
                .collect::<Result<Vec<_>, _>>()?;
            return Ok((edit_jmd(jmd, blocks)?, inverse));
        }
        Document::Sheet(mut book) => {
            let changed = edit_cells(&mut book, edits, reversible, &mut inverse)?;
            (changed, Document::Sheet(book))
        }
        Document::Slides(mut deck) => (edit_slides(&mut deck, edits)?, Document::Slides(deck)),
    };
    if !changed {
        return Ok((None, Vec::new()));
    }
    let bytes = checked_json_save((!reversible).then_some(source), doc)?;
    inverse.reverse();
    Ok((Some(bytes), inverse))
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

fn edit_cells(
    book: &mut SheetFile,
    edits: &[FileEdit],
    reversible: bool,
    inverse: &mut Vec<FileEdit>,
) -> Result<bool, SheetEditError> {
    let mut changed = false;
    let mut seen = HashSet::new();
    for op in edits {
        match op {
            FileEdit::Cell(edit) => {
                if !seen.insert((edit.sheet_id, &edit.target)) {
                    return Err(SaveError("同じセルが二重に指定されています。".into()).into());
                }
                let sheet = sheet_ops::sheet_mut(book, edit.sheet_id)?;
                let previous = if reversible {
                    sheet_ops::previous(sheet, &edit.target)?
                } else {
                    None
                };
                if sheet_ops::write(sheet, &edit.target, Some(&edit.value))? {
                    changed = true;
                    if reversible {
                        inverse.push(FileEdit::Sheet(SheetOperationEdit {
                            sheet_id: edit.sheet_id,
                            operation: SheetOperation::Paste {
                                cells: vec![CellPatch {
                                    target: edit.target.clone(),
                                    value: previous,
                                }],
                            },
                        }));
                    }
                }
            }
            FileEdit::Sheet(action) => {
                seen.clear();
                if let Some(back) = sheet_ops::apply(book, action)? {
                    changed = true;
                    inverse.push(FileEdit::Sheet(SheetOperationEdit {
                        sheet_id: action.sheet_id,
                        operation: back,
                    }));
                }
            }
            _ => return Err(wrong_format().into()),
        }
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
            FileEdit::Cell(_) | FileEdit::Sheet(_) | FileEdit::Common(_) => {
                return Err(wrong_format());
            }
        }
    }
    let groups = deck.slides.iter_mut().flat_map(|s| {
        s.blocks
            .iter_mut()
            .map(|g| &mut g.items)
            .chain(std::iter::once(&mut s.notes_blocks))
    });
    Ok(edit_blocks(groups, blocks)? || changed)
}

// Structural changes can intentionally remove keys. Verify the unedited source
// before performing such a change, including the original main file of a ZIP.
pub(crate) fn check_json_source(source: &[u8], mut original: Document) -> Result<(), SaveError> {
    original.package_slot().take();
    checked_json_save(Some(source), original).map(|_| ())
}

pub(crate) fn checked_json_save(
    source: Option<&[u8]>,
    mut expected: Document,
) -> Result<Vec<u8>, SaveError> {
    let contents = expected.package_slot().take();
    let bytes = save_text(&expected)?;
    let actual = load_text(&bytes).map_err(|e| SaveError(e.to_string()))?;
    *expected.version_mut() = CURRENT_VERSION.parse().expect("current version");
    expected.warnings_mut().clear();
    if expected != actual {
        return Err(SaveError("保存すると指定した編集以外の値が変わります。数式列の保存値と空セルを確認してください。".into()));
    }
    if let Some(source) = source {
        let read_json =
            |raw: &[u8]| serde_json::from_slice::<Value>(raw).map_err(|e| SaveError(e.to_string()));
        let mut original = read_json(&package::source_main(source, expected.format())?)?;
        crate::normalize_value(&mut original, "", &mut false).map_err(|e| SaveError(e.message))?;
        omit_source_defaults(&mut original, &actual);
        check_members(&original, &read_json(&bytes)?, "")?;
    }
    match contents {
        Some(contents) => package::write(actual.format(), &bytes, &contents),
        None => Ok(bytes),
    }
}

// For the source-key comparison only, apply the writer's canonical defaults.
// Follow typed owners so identically named keys in opaque payloads stay protected.
fn omit_source_defaults(source: &mut Value, doc: &Document) {
    omit_empty(&mut source["meta"], "tags");
    match doc {
        Document::Sheet(book) => {
            omit_empty(source, "named_ranges");
            for (raw, sheet) in items(source, "sheets").zip(&book.sheets) {
                if matches!(sheet, Sheet::Layout(_)) {
                    omit_empty(raw, "merges");
                    omit_empty(raw, "borders");
                    if let Some(grid) = raw.get_mut("grid").and_then(Value::as_object_mut)
                        && grid
                            .get("column_widths_px")
                            .and_then(Value::as_object)
                            .is_some_and(serde_json::Map::is_empty)
                    {
                        grid.remove("column_widths_px");
                    }
                }
            }
        }
        Document::Slides(deck) => {
            omit_empty(source, "layouts");
            for (raw, slide) in items(source, "slides").zip(&deck.slides) {
                omit_empty(raw, "notes_blocks");
                for (note, block) in items(raw, "notes_blocks").zip(&slide.notes_blocks) {
                    omit_block_defaults(note, block);
                }
                for (group, role) in items(raw, "blocks").zip(&slide.blocks) {
                    for (item, block) in items(group, "items").zip(&role.items) {
                        omit_block_defaults(item, block);
                    }
                }
            }
        }
        Document::Doc(_) => unreachable!("JMD has its own save check"),
    }
}

fn omit_block_defaults(raw: &mut Value, block: &Block) {
    if let Block::Known(block) = block {
        if block.attrs.is_empty()
            && let Some(fields) = raw.as_object_mut()
            && fields
                .get("attrs")
                .and_then(Value::as_object)
                .is_some_and(serde_json::Map::is_empty)
            && fields
                .get("type")
                .and_then(|ty| BlockKind::deserialize(ty).ok())
                == Some(block.kind)
        {
            fields.remove("attrs");
        }
        omit_empty(raw, "content");
        omit_empty(raw, "children");
        for (item, inline) in items(raw, "content").zip(&block.content) {
            omit_inline_defaults(item, inline);
        }
        for (item, child) in items(raw, "children").zip(&block.children) {
            omit_block_defaults(item, child);
        }
    }
}

fn omit_inline_defaults(raw: &mut Value, inline: &Inline) {
    match &inline.kind {
        InlineKind::Known(InlineValue::Text { .. }) => omit_empty(raw, "marks"),
        InlineKind::Known(InlineValue::Link { content, .. }) => {
            for (item, child) in items(raw, "content").zip(content) {
                omit_inline_defaults(item, child);
            }
        }
        _ => {}
    }
}

fn items<'a>(object: &'a mut Value, key: &str) -> impl Iterator<Item = &'a mut Value> {
    object
        .get_mut(key)
        .and_then(Value::as_array_mut)
        .into_iter()
        .flatten()
}

fn omit_empty(object: &mut Value, key: &str) {
    if let Some(fields) = object.as_object_mut()
        && fields
            .get(key)
            .and_then(Value::as_array)
            .is_some_and(Vec::is_empty)
    {
        fields.remove(key);
    }
}

fn check_members(before: &Value, after: &Value, path: &str) -> Result<(), SaveError> {
    match before {
        Value::Object(object) => {
            for (key, v) in object {
                let path = format!("{path}/{}", crate::json::escape_pointer(key));
                let next = after
                    .get(key)
                    .ok_or_else(|| SaveError(format!("保存すると項目 {path} が失われます。")))?;
                check_members(v, next, &path)?;
            }
        }
        Value::Array(items) => {
            for (i, v) in items.iter().enumerate() {
                let path = format!("{path}/{i}");
                let next = after
                    .get(i)
                    .ok_or_else(|| SaveError(format!("保存すると項目 {path} が失われます。")))?;
                check_members(v, next, &path)?;
            }
        }
        _ => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn empty_attrs_on_an_opaque_source_block_are_protected_even_if_retyped() {
        let mut deck: Value =
            serde_json::from_slice(include_bytes!("../../../../tests/fixtures/proposal.jslide"))
                .unwrap();
        let note = &mut deck["slides"][0]["notes_blocks"][0];
        note["type"] = json!("plugin.note");
        note["attrs"] = json!({});
        let source = serde_json::to_vec(&deck).unwrap();
        let note = &mut deck["slides"][0]["notes_blocks"][0];
        note["type"] = json!("quote");
        note.as_object_mut().unwrap().remove("attrs");
        let model = load(&serde_json::to_vec(&deck).unwrap()).unwrap();
        let err = checked_json_save(Some(&source), model).unwrap_err();
        assert_eq!(
            err.0,
            "保存すると項目 /slides/0/notes_blocks/0/attrs が失われます。"
        );
    }

    #[test]
    fn source_guard_rejects_lost_notes_and_opaque_members() {
        let mut deck: Value = serde_json::from_slice(include_bytes!(
            "../../../../tests/fixtures/extensions.jslide"
        ))
        .unwrap();
        deck["slides"][0]["x-original"] = json!({"notes_blocks": [], "value": null});
        deck["slides"][0]["blocks"][0]["items"][0]["attrs"] = json!({"style": "body"});
        deck["slides"][0]["notes_blocks"][0]["attrs"] = json!({});
        let source = serde_json::to_vec(&deck).unwrap();
        let note_path = "/slides/0/notes_blocks";
        for (parent, key) in [
            ("/slides/0", "notes_blocks"),
            ("/slides/0/notes_blocks/1", "content"),
            ("/slides/0/x-original", "notes_blocks"),
            ("/slides/0/x-original", "value"),
            ("/slides/0/blocks/0/items/0", "attrs"),
            ("/slides/0/notes_blocks/0", "attrs"),
        ] {
            let mut damaged = deck.clone();
            damaged
                .pointer_mut(parent)
                .unwrap()
                .as_object_mut()
                .unwrap()
                .remove(key)
                .unwrap();
            let model = load(&serde_json::to_vec(&damaged).unwrap()).unwrap();
            let err = checked_json_save(Some(&source), model).unwrap_err();
            assert_eq!(
                err.0,
                format!("保存すると項目 {parent}/{key} が失われます。")
            );
        }
        deck.pointer_mut(note_path)
            .unwrap()
            .as_array_mut()
            .unwrap()
            .pop();
        let model = load(&serde_json::to_vec(&deck).unwrap()).unwrap();
        let err = checked_json_save(Some(&source), model).unwrap_err();
        assert_eq!(
            err.0,
            format!("保存すると項目 {note_path}/1 が失われます。")
        );
    }
}

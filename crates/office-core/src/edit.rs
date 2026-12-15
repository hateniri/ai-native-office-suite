//! Text edits target a leaf of an existing block. Inline markup, attributes
//! and opaque source stay with the original model rather than coming from a UI.
use crate::{
    Block, BlockKind, CURRENT_VERSION, DocFile, Document, Id, Inline, InlineKind, InlineValue,
    KnownBlock, SaveError, load, save,
};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
mod structured;
pub use structured::{
    CellEdit, CellPatch, CellTarget, CellValue, CommonEdit, FileEdit, LayoutUndo, Referrer,
    SheetAxis, SheetEditError, SheetOperation, SheetOperationEdit, SheetSplice, SlideField,
    SlideTextEdit, StructureError, edit_file, edit_file_grouped, edit_file_with_inverse,
};
pub(crate) use structured::{check_json_source, checked_json_save};

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TextPart {
    #[default]
    Text,
    RubyBase,
    RubyReading,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TextEdit {
    pub block_id: Id,
    /// Content index followed by indices into nested link labels. A single
    /// terminal index appends plain text without replacing protected elements.
    pub inline_path: Vec<usize>,
    #[serde(default)]
    pub part: TextPart,
    pub text: String,
}

/// Apply the batch atomically and return bytes in the original container. None
/// means keep the original file verbatim, including its Markdown/YAML spelling.
pub fn edit_jmd_text(doc: &DocFile, edits: &[TextEdit]) -> Result<Option<Vec<u8>>, SaveError> {
    if edits.is_empty() {
        return Ok(None);
    }
    edit_jmd(doc.clone(), edits)
}

fn edit_jmd<'a>(
    mut expected: DocFile,
    edits: impl IntoIterator<Item = &'a TextEdit>,
) -> Result<Option<Vec<u8>>, SaveError> {
    if !edit_blocks([&mut expected.blocks], edits)? {
        return Ok(None);
    }
    checked_jmd_save(expected).map(Some)
}

pub(crate) fn checked_jmd_save(expected: DocFile) -> Result<Vec<u8>, SaveError> {
    let document = Document::Doc(expected);
    let bytes = save(&document, document.save_mode())?;
    let Document::Doc(mut actual) = load(&bytes).map_err(|e| SaveError(e.to_string()))? else {
        return Err(SaveError("JMD として再読込できません".into()));
    };
    let Document::Doc(mut expected) = document else {
        unreachable!()
    };
    // The writer upgrades the version and CommonMark may split escaped text
    // into adjacent runs. All other structure and unknown data must survive.
    expected.header.format_version = CURRENT_VERSION.parse().expect("current version");
    normalize_runs(&mut expected.blocks);
    normalize_runs(&mut actual.blocks);
    if expected.header != actual.header || expected.blocks != actual.blocks {
        return Err(SaveError("この編集は JMD に保存すると構造や書式が変わります。空の段落や書式の境界を確認してください。".into()));
    }
    Ok(bytes)
}

fn edit_blocks<'a, 'b>(
    groups: impl IntoIterator<Item = &'b mut Vec<Block>>,
    edits: impl IntoIterator<Item = &'a TextEdit>,
) -> Result<bool, SaveError> {
    let mut pending: HashMap<Id, Vec<&TextEdit>> = HashMap::new();
    let mut seen = HashSet::new();
    for edit in edits {
        if !seen.insert((edit.block_id, &edit.inline_path, edit.part)) {
            return Err(SaveError(format!(
                "同じ編集箇所が重複しています ({})",
                edit.block_id
            )));
        }
        pending.entry(edit.block_id).or_default().push(edit);
    }
    if pending.is_empty() {
        return Ok(false);
    }
    let mut found = HashSet::new();
    let mut changed = false;
    for group in groups {
        apply(group, &pending, &mut found, &mut changed)?;
    }
    if let Some(id) = pending.keys().find(|id| !found.contains(id)) {
        return Err(SaveError(format!("指定のブロックが見つかりません ({id})")));
    }
    Ok(changed)
}

fn apply(
    blocks: &mut [Block],
    pending: &HashMap<Id, Vec<&TextEdit>>,
    found: &mut HashSet<Id>,
    changed: &mut bool,
) -> Result<(), SaveError> {
    for block in blocks {
        if let Some(id) = block.id()
            && let Some(edits) = pending.get(&id)
        {
            if !found.insert(id) {
                return Err(SaveError(format!(
                    "指定のブロック ID が重複しています ({id})"
                )));
            }
            let Block::Known(block) = block else {
                return Err(SaveError(format!(
                    "未知のブロックは読み取り専用です ({id})"
                )));
            };
            match block.kind {
                BlockKind::Heading | BlockKind::Paragraph | BlockKind::TableCell => {
                    *changed |= edit_content(&mut block.content, edits)?;
                }
                BlockKind::ListItem if block.children.is_empty() => {
                    let mut content = Vec::new();
                    if edit_content(&mut content, edits)? {
                        let mut paragraph = KnownBlock::new(
                            Id::generate().map_err(|e| SaveError(e.to_string()))?,
                            BlockKind::Paragraph,
                        );
                        paragraph.content = content;
                        block.children.push(Block::Known(paragraph));
                        *changed = true;
                    }
                }
                _ => {
                    return Err(SaveError(format!(
                        "このブロックは読み取り専用です ({})",
                        block.id
                    )));
                }
            }
        }
        if let Block::Known(block) = block {
            apply(&mut block.children, pending, found, changed)?;
        }
    }
    Ok(())
}

fn edit_content(content: &mut Vec<Inline>, edits: &[&TextEdit]) -> Result<bool, SaveError> {
    let original_len = content.len();
    let mut changed = false;
    for edit in edits {
        let replacement = checked_text(&edit.text)?;
        // A terminal text slot lets an editor fill an empty heading or add
        // text beside a protected reference without replacing that reference.
        if edit.part == TextPart::Text && edit.inline_path == [original_len] {
            if !replacement.is_empty() {
                content.push(Inline::text(replacement));
                changed = true;
            }
            continue;
        }
        let text = text_slot(&mut content[..original_len], &edit.inline_path, edit.part)
            .ok_or_else(|| {
                SaveError(format!(
                    "このインライン要素は指定の方法で編集できません ({})",
                    edit.block_id
                ))
            })?;
        if *text != replacement {
            *text = replacement;
            changed = true;
        }
    }
    Ok(changed)
}

fn checked_text(text: &str) -> Result<String, SaveError> {
    let value = crate::normalize_string(text);
    if value.chars().any(crate::forbidden) {
        return Err(SaveError("使用できない制御文字があります".into()));
    }
    Ok(value)
}

fn text_slot<'a>(
    mut content: &'a mut [Inline],
    path: &[usize],
    part: TextPart,
) -> Option<&'a mut String> {
    let (last, parents) = path.split_last()?;
    for &index in parents {
        let InlineKind::Known(InlineValue::Link { content: label, .. }) =
            &mut content.get_mut(index)?.kind
        else {
            return None;
        };
        content = label;
    }
    match (&mut content.get_mut(*last)?.kind, part) {
        (InlineKind::Known(InlineValue::Text { text, .. }), TextPart::Text) => Some(text),
        (InlineKind::Known(InlineValue::Ruby { base, .. }), TextPart::RubyBase) => Some(base),
        (InlineKind::Known(InlineValue::Ruby { ruby, .. }), TextPart::RubyReading) => Some(ruby),
        _ => None,
    }
}

fn normalize_runs(blocks: &mut [Block]) {
    for block in blocks {
        if let Block::Known(b) = block {
            join_text(&mut b.content);
            normalize_runs(&mut b.children);
        }
    }
}

/// Merge neighboring text of the same style, including inside links.
pub(crate) fn join_text(items: &mut Vec<Inline>) {
    for mut item in std::mem::take(items) {
        if let InlineKind::Known(InlineValue::Link { content, .. }) = &mut item.kind {
            join_text(content);
        }
        if let InlineKind::Known(InlineValue::Text { text, marks }) = &item.kind
            && item.extra.is_empty()
        {
            if text.is_empty() && marks.is_empty() {
                continue;
            }
            if let Some(Inline {
                kind:
                    InlineKind::Known(InlineValue::Text {
                        text: previous,
                        marks: style,
                    }),
                extra,
            }) = items.last_mut()
                && extra.is_empty()
                && style == marks
            {
                previous.push_str(text);
                continue;
            }
        }
        items.push(item);
    }
}

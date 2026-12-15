use super::super::{checked_jmd_save, checked_text, edit_blocks, text_slot};
use super::{
    CellPatch, CommonEdit, FileEdit, SheetEditError, SheetOperation, SheetOperationEdit,
    SlideField, SlideTextEdit, common, sheet_ops, wrong_format,
};
use crate::{Block, Document, SaveError, load, save};
use base64::{Engine, engine::general_purpose::STANDARD};

pub type InverseGroups = Vec<Vec<FileEdit>>;

/// Each outer entry corresponds to one input, in submission order. Apply the
/// entries from last to first, keeping the operations inside an entry in order.
pub fn edit_file_grouped(
    source: &[u8],
    edits: &[FileEdit],
) -> Result<(Option<Vec<u8>>, InverseGroups), SheetEditError> {
    let mut groups = Vec::with_capacity(edits.len());
    if edits.is_empty() {
        return Ok((None, groups));
    }
    let original = load(source).map_err(|e| SaveError(e.to_string()))?;
    let mut doc = original.clone();
    let mut exact: Option<Vec<u8>> = None;
    let mut first_change = None;
    for (index, edit) in edits.iter().enumerate() {
        if let FileEdit::Common(CommonEdit::RestoreEncoding { original: spelling }) = edit {
            let raw = STANDARD
                .decode(spelling)
                .map_err(|_| SaveError("元のファイルの表記を確認できません。".into()))?;
            let before = load(&raw).map_err(|e| SaveError(e.to_string()))?;
            let current = save(&doc, doc.save_mode())?;
            if before.save_mode() != doc.save_mode()
                || save(&before, before.save_mode())? != current
            {
                return Err(SaveError("復元する表記と文書の内容が一致しません。".into()).into());
            }
            if !matches!(before, Document::Doc(_)) {
                super::check_json_source(&raw, before)?;
            }
            let outgoing = exact.as_deref().unwrap_or_else(|| {
                if first_change.is_none() {
                    source
                } else {
                    &current
                }
            });
            if outgoing == raw {
                groups.push(Vec::new());
            } else {
                groups.push(vec![encoding(outgoing)]);
                first_change.get_or_insert(index);
                exact = Some(raw);
            }
            continue;
        }
        let mut back = apply(&mut doc, edit)?.into_iter().collect::<Vec<_>>();
        if !back.is_empty() {
            if let Some(raw) = exact.take() {
                back.push(encoding(&raw));
            }
            first_change.get_or_insert(index);
        }
        groups.push(back);
    }
    let Some(first) = first_change else {
        return Ok((exact.filter(|b| b != source), groups));
    };
    if !matches!(original, Document::Doc(_)) {
        super::check_json_source(source, original.clone())?;
    }
    let canonical = save(&original, original.save_mode())?;
    if canonical != source
        && !matches!(
            edits[first],
            FileEdit::Common(CommonEdit::RestoreEncoding { .. })
        )
    {
        groups[first].push(encoding(source));
    }
    let bytes = match exact {
        Some(bytes) => bytes,
        None => {
            if doc == original {
                return Ok((None, groups));
            }
            match doc {
                Document::Doc(d) => checked_jmd_save(d)?,
                other => super::checked_json_save(None, other)?,
            }
        }
    };
    Ok(((bytes != source).then_some(bytes), groups))
}
fn encoding(raw: &[u8]) -> FileEdit {
    FileEdit::Common(CommonEdit::RestoreEncoding {
        original: STANDARD.encode(raw),
    })
}

fn apply(doc: &mut Document, edit: &FileEdit) -> Result<Option<FileEdit>, SheetEditError> {
    let id = doc.id();
    match edit {
        FileEdit::Common(op) => Ok(common::structural(doc, op)?),
        FileEdit::Sheet(action) => {
            let Document::Sheet(book) = doc else {
                return Err(wrong_format().into());
            };
            Ok(sheet_ops::apply(book, action)?.map(|operation| {
                FileEdit::Sheet(SheetOperationEdit {
                    sheet_id: action.sheet_id,
                    operation,
                })
            }))
        }
        FileEdit::Cell(edit) => {
            let Document::Sheet(book) = doc else {
                return Err(wrong_format().into());
            };
            let sheet = sheet_ops::sheet_mut(book, edit.sheet_id)?;
            let old = sheet_ops::previous(sheet, &edit.target)?;
            let changed = sheet_ops::write(sheet, &edit.target, Some(&edit.value))?;
            Ok(changed.then(|| {
                FileEdit::Sheet(SheetOperationEdit {
                    sheet_id: edit.sheet_id,
                    operation: SheetOperation::Paste {
                        cells: vec![CellPatch {
                            target: edit.target.clone(),
                            value: old,
                        }],
                    },
                })
            }))
        }
        FileEdit::Block(edit) => {
            let old = common::text_block(doc, edit.block_id)?.clone();
            let changed = match doc {
                Document::Doc(d) => edit_blocks([&mut d.blocks], [edit])?,
                Document::Slides(d) => edit_blocks(
                    d.slides.iter_mut().flat_map(|s| {
                        s.blocks
                            .iter_mut()
                            .map(|g| &mut g.items)
                            .chain(std::iter::once(&mut s.notes_blocks))
                    }),
                    [edit],
                )?,
                _ => return Err(wrong_format().into()),
            };
            if !changed {
                return Ok(None);
            }
            if let Block::Known(mut b) = old.clone()
                && let Some(text) = text_slot(&mut b.content, &edit.inline_path, edit.part)
            {
                return Ok(Some(FileEdit::Block(crate::TextEdit {
                    text: text.clone(),
                    ..edit.clone()
                })));
            }
            let current = common::text_block(doc, edit.block_id)?;
            Ok(Some(FileEdit::Common(common::text_undo(
                id,
                edit.block_id,
                old,
                current,
            )?)))
        }
        FileEdit::Slide(edit) => {
            let Document::Slides(d) = doc else {
                return Err(wrong_format().into());
            };
            let s = super::unique(
                d.slides.iter_mut().filter(|s| s.id == edit.slide_id),
                "スライド",
            )?;
            let next = checked_text(&edit.text)?;
            let back = match edit.field {
                SlideField::Title if s.title.as_deref().unwrap_or_default() != next => {
                    let previous = s.title.replace(next);
                    match previous {
                        Some(text) => FileEdit::Slide(SlideTextEdit {
                            slide_id: s.id,
                            field: edit.field,
                            text,
                        }),
                        None => FileEdit::Common(CommonEdit::RestoreSlideTitle {
                            id: s.id,
                            title: None,
                        }),
                    }
                }
                SlideField::Notes if s.notes != next => FileEdit::Slide(SlideTextEdit {
                    slide_id: s.id,
                    field: edit.field,
                    text: std::mem::replace(&mut s.notes, next),
                }),
                _ => return Ok(None),
            };
            Ok(Some(back))
        }
    }
}

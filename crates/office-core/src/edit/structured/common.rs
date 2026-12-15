use super::{FileEdit, seal, unique, wrong_format};
use crate::operations::{self, Change, Position};
use crate::{Block, BlockKind, Document, Id, KnownBlock, RoleBlocks, SaveError, Slide, SlidesFile};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::HashSet;

#[derive(Debug, Deserialize, Serialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum CommonEdit {
    SetTitle {
        title: String,
    },
    RestoreTitle {
        title: String,
        seal: String,
    },
    InsertParagraph {
        index: usize,
        id: Id,
    },
    DeleteBlock {
        id: Id,
    },
    MoveBlock {
        id: Id,
        to: usize,
    },
    RestoreBlock {
        index: usize,
        block: Box<Block>,
        seal: String,
    },
    InsertSlide {
        index: usize,
        id: Id,
        body_id: Id,
    },
    DeleteSlide {
        id: Id,
    },
    MoveSlide {
        id: Id,
        to: usize,
    },
    RestoreSlide {
        index: usize,
        slide: Box<Slide>,
        seal: String,
    },
    RestoreText {
        id: Id,
        block: Box<Block>,
        after: String,
        seal: String,
    },
    RestoreSlideTitle {
        id: Id,
        title: Option<String>,
    },
    RestoreEncoding {
        original: String,
    },
}

fn bad_position() -> SaveError {
    SaveError("編集する位置を確認してください。".into())
}
fn invalid_restore() -> SaveError {
    SaveError("元に戻せません。文書を開き直してください。".into())
}
fn fingerprint(value: &impl Serialize) -> Result<String, SaveError> {
    use sha2::{Digest, Sha256};
    Ok(format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(value).map_err(|e| SaveError(e.to_string()))?)
    ))
}
fn position(index: usize) -> Position {
    Position {
        index: Some(index),
        before_block_id: None,
        after_block_id: None,
        parent_block_id: None,
    }
}
pub(crate) fn signature(b: &Block) -> bool {
    matches!(b,Block::Known(b) if b.kind==BlockKind::Table && b.attrs.get("classes").and_then(|v|v.as_array()).is_some_and(|a|a.iter().any(|c|c=="signature")))
}
fn block_ids(blocks: &[Block], ids: &mut Vec<Id>) {
    operations::walk_blocks(blocks, &mut |b| ids.extend(b.id()));
}
fn slide_ids(slide: &Slide, ids: &mut Vec<Id>) {
    ids.push(slide.id);
    for role in &slide.blocks {
        block_ids(&role.items, ids);
    }
    block_ids(&slide.notes_blocks, ids);
}
fn check_ids(existing: Vec<Id>, new: Vec<Id>) -> Result<(), SaveError> {
    let mut used: HashSet<_> = existing.into_iter().collect();
    if new.into_iter().any(|id| !used.insert(id)) {
        return Err(SaveError("追加するIDは既に使用されています。".into()));
    }
    Ok(())
}
fn insert_block(
    d: &mut crate::DocFile,
    index: usize,
    block: &Block,
) -> Result<CommonEdit, SaveError> {
    let id = block.id().ok_or_else(bad_position)?;
    let mut used = vec![d.header.id];
    block_ids(&d.blocks, &mut used);
    let mut new = Vec::new();
    block_ids(std::slice::from_ref(block), &mut new);
    check_ids(used, new)?;
    if index > d.blocks.len() {
        return Err(bad_position());
    }
    operations::apply_doc(
        d,
        Change::DocInsertBlock {
            position: position(index),
            block: json!(block),
        },
    )
    .map_err(|e| SaveError(e.message))?;
    Ok(CommonEdit::DeleteBlock { id })
}
fn insert_slide(
    deck: &mut SlidesFile,
    index: usize,
    slide: &Slide,
) -> Result<CommonEdit, SaveError> {
    if index > deck.slides.len() {
        return Err(bad_position());
    }
    let mut used = vec![deck.id];
    for s in &deck.slides {
        slide_ids(s, &mut used);
    }
    let mut ids = Vec::new();
    slide_ids(slide, &mut ids);
    check_ids(used, ids)?;
    deck.slides.insert(index, slide.clone());
    Ok(CommonEdit::DeleteSlide { id: slide.id })
}
fn block_index(blocks: &[Block], id: Id) -> Result<usize, SaveError> {
    unique(
        blocks
            .iter()
            .enumerate()
            .filter_map(|(i, b)| (b.id() == Some(id)).then_some(i)),
        "ブロック",
    )
}
fn slide_index(deck: &SlidesFile, id: Id) -> Result<usize, SaveError> {
    unique(
        deck.slides
            .iter()
            .enumerate()
            .filter_map(|(i, s)| (s.id == id).then_some(i)),
        "スライド",
    )
}
fn adjacent(from: usize, to: usize, count: usize) -> Result<(), SaveError> {
    if to >= count || from.abs_diff(to) != 1 {
        Err(bad_position())
    } else {
        Ok(())
    }
}

pub(super) fn structural(
    doc: &mut Document,
    op: &CommonEdit,
) -> Result<Option<FileEdit>, SaveError> {
    use CommonEdit::*;
    let document_id = doc.id();
    let back = match (op, doc) {
        (SetTitle { title }, doc) => {
            let title = super::super::checked_text(title.trim())?;
            if title.is_empty() || title.chars().count() > 200 {
                return Err(SaveError("題名は1〜200文字で入力してください。".into()));
            }
            if doc.meta().title == title {
                return Ok(None);
            }
            let old = doc.meta().title.clone();
            operations::update_meta(
                doc.meta_mut(),
                serde_json::Map::from_iter([("title".into(), json!(title))]),
            )
            .map_err(|e| SaveError(e.message))?;
            if old.trim() != old || old.is_empty() || old.chars().count() > 200 {
                RestoreTitle {
                    seal: seal::issue("original title", &(document_id, &old))?,
                    title: old,
                }
            } else {
                SetTitle { title: old }
            }
        }
        (RestoreTitle { title, seal: tag }, doc) => {
            if !seal::valid("original title", &(document_id, title), Some(tag))? {
                return Err(invalid_restore());
            }
            let old = std::mem::replace(&mut doc.meta_mut().title, title.clone());
            RestoreTitle {
                seal: seal::issue("original title", &(document_id, &old))?,
                title: old,
            }
        }
        (InsertParagraph { index, id }, Document::Doc(d)) => insert_block(
            d,
            *index,
            &Block::Known(KnownBlock::new(*id, BlockKind::Paragraph)),
        )?,
        (DeleteBlock { id }, Document::Doc(d)) => {
            let index = block_index(&d.blocks, *id)?;
            if d.blocks.len() == 1 {
                return Err(SaveError("最後の1ブロックは削除できません。".into()));
            }
            let block = Box::new(d.blocks[index].clone());
            if signature(&block) {
                return Err(SaveError("記名押印欄は削除できません。".into()));
            }
            let seal = seal::issue("restore block", &(document_id, index, &block))?;
            operations::apply_doc(d, Change::DocDeleteBlock { block_id: *id })
                .map_err(|e| SaveError(e.message))?;
            RestoreBlock { index, block, seal }
        }
        (
            RestoreBlock {
                index,
                block,
                seal: tag,
            },
            Document::Doc(d),
        ) => {
            if !seal::valid("restore block", &(document_id, index, block), Some(tag))? {
                return Err(invalid_restore());
            }
            insert_block(d, *index, block)?
        }
        (MoveBlock { id, to }, Document::Doc(d)) => {
            let from = block_index(&d.blocks, *id)?;
            adjacent(from, *to, d.blocks.len())?;
            if signature(&d.blocks[from]) || signature(&d.blocks[*to]) {
                return Err(SaveError("記名押印欄は移動できません。".into()));
            }
            operations::apply_doc(
                d,
                Change::DocMoveBlock {
                    block_id: *id,
                    new_position: position(*to),
                },
            )
            .map_err(|e| SaveError(e.message))?;
            MoveBlock { id: *id, to: from }
        }
        (InsertSlide { index, id, body_id }, Document::Slides(deck)) => {
            let slide = Slide {
                id: *id,
                layout: "title-and-body".into(),
                title: Some(String::new()),
                notes: String::new(),
                blocks: vec![RoleBlocks {
                    role: "body".into(),
                    items: vec![Block::Known(KnownBlock::new(
                        *body_id,
                        BlockKind::Paragraph,
                    ))],
                    extra: Default::default(),
                }],
                notes_blocks: Vec::new(),
                hidden: None,
                extra: Default::default(),
            };
            insert_slide(deck, *index, &slide)?
        }
        (DeleteSlide { id }, Document::Slides(deck)) => {
            let index = slide_index(deck, *id)?;
            if deck.slides.len() == 1 {
                return Err(SaveError("最後の1枚は削除できません。".into()));
            }
            let slide = Box::new(deck.slides.remove(index));
            let seal = seal::issue("restore slide", &(document_id, index, &slide))?;
            RestoreSlide { index, slide, seal }
        }
        (
            RestoreSlide {
                index,
                slide,
                seal: tag,
            },
            Document::Slides(deck),
        ) => {
            if !seal::valid("restore slide", &(document_id, index, slide), Some(tag))? {
                return Err(invalid_restore());
            }
            insert_slide(deck, *index, slide)?
        }
        (MoveSlide { id, to }, Document::Slides(deck)) => {
            let from = slide_index(deck, *id)?;
            adjacent(from, *to, deck.slides.len())?;
            deck.slides.swap(from, *to);
            MoveSlide { id: *id, to: from }
        }
        (RestoreSlideTitle { id, title }, Document::Slides(deck)) => {
            let i = slide_index(deck, *id)?;
            let old = std::mem::replace(
                &mut deck.slides[i].title,
                title
                    .as_deref()
                    .map(super::super::checked_text)
                    .transpose()?,
            );
            RestoreSlideTitle {
                id: *id,
                title: old,
            }
        }
        (
            RestoreText {
                id,
                block,
                after,
                seal: tag,
            },
            doc,
        ) => {
            let current = text_block(doc, *id)?;
            if fingerprint(current)? != *after
                || !seal::valid("text slot", &(document_id, id, block, after), Some(tag))?
            {
                return Err(invalid_restore());
            }
            let old = std::mem::replace(current, *block.clone());
            text_undo(document_id, *id, old, current)?
        }
        _ => return Err(wrong_format()),
    };
    Ok(Some(FileEdit::Common(back)))
}

fn nested(blocks: &mut [Block], id: Id) -> Option<&mut Block> {
    for b in blocks {
        if b.id() == Some(id) {
            return Some(b);
        }
        if let Block::Known(known) = b
            && let Some(found) = nested(&mut known.children, id)
        {
            return Some(found);
        }
    }
    None
}
pub(super) fn text_block(doc: &mut Document, id: Id) -> Result<&mut Block, SaveError> {
    let block = match doc {
        Document::Doc(d) => nested(&mut d.blocks, id),
        Document::Slides(d) => d.slides.iter_mut().find_map(|s| {
            s.blocks
                .iter_mut()
                .find_map(|g| nested(&mut g.items, id))
                .or_else(|| nested(&mut s.notes_blocks, id))
        }),
        _ => None,
    };
    block.ok_or_else(|| SaveError("編集するブロックが見つかりません。".into()))
}
pub(super) fn text_undo(
    doc: Id,
    id: Id,
    old: Block,
    current: &Block,
) -> Result<CommonEdit, SaveError> {
    let after = fingerprint(current)?;
    let seal = seal::issue("text slot", &(doc, id, &old, &after))?;
    Ok(CommonEdit::RestoreText {
        id,
        block: Box::new(old),
        after,
        seal,
    })
}

use super::{invalid, text};
use crate::{Id, TextChange, YrsStore};
use office_core::{
    Block, BlockKind, Inline, InlineKind, InlineValue, KnownBlock, operations::block_text,
};
use std::io;
use unicode_normalization::UnicodeNormalization;

type Edits = Vec<(String, TextChange)>;

pub(super) fn editable_kind(b: &KnownBlock) -> bool {
    matches!(b.kind, BlockKind::Heading | BlockKind::Paragraph)
}

pub(super) fn rich(b: &KnownBlock) -> bool {
    editable_kind(b)
        && b.content.iter().any(|i| {
            !i.extra.is_empty()
                || match &i.kind {
                    InlineKind::Known(InlineValue::Text { marks, .. }) => !marks.is_empty(),
                    InlineKind::Known(InlineValue::Link { href, content }) => {
                        !href.is_empty() || !content.is_empty()
                    }
                    _ => true,
                }
        })
}

fn name(id: Id, index: usize) -> String {
    format!("run/{id}/{index}")
}

pub(super) fn seed(b: &KnownBlock) -> Edits {
    if !rich(b) {
        return vec![];
    }
    b.content
        .iter()
        .enumerate()
        .filter_map(|(index, i)| {
            if let InlineKind::Known(InlineValue::Text { text, .. }) = &i.kind {
                Some((name(b.id, index), TextChange::Create(text.clone())))
            } else {
                None
            }
        })
        .collect()
}

pub(super) fn empty_paragraph() -> Inline {
    Inline::new(InlineValue::Link {
        href: String::new(),
        content: Vec::new(),
    })
}

/// Canonical Markdown can coalesce neighbouring runs with identical marks
/// after an intervening run is deleted. All other inline metadata stays intact.
fn push_run(items: &mut Vec<Inline>, mut item: Inline, value: String) {
    if value.is_empty() {
        return;
    }
    let InlineKind::Known(InlineValue::Text { text, marks }) = &mut item.kind else {
        unreachable!()
    };
    if let Some(last) = items.last_mut()
        && last.extra == item.extra
        && let InlineKind::Known(InlineValue::Text {
            text: previous,
            marks: prev_marks,
        }) = &mut last.kind
        && marks == prev_marks
    {
        previous.push_str(&value);
        *previous = previous.nfc().collect();
    } else {
        *text = value.nfc().collect();
        items.push(item);
    }
}

pub(super) fn coalesce_blocks(blocks: &mut [Block]) {
    fn coalesce(items: &mut Vec<Inline>) {
        for mut item in std::mem::take(items) {
            match &mut item.kind {
                InlineKind::Known(InlineValue::Text { text, .. }) => {
                    let value = std::mem::take(text);
                    push_run(items, item, value);
                }
                InlineKind::Known(InlineValue::Link { content, .. }) => {
                    coalesce(content);
                    items.push(item);
                }
                _ => items.push(item),
            }
        }
    }
    for b in blocks {
        if let Block::Known(b) = b {
            coalesce(&mut b.content);
            coalesce_blocks(&mut b.children);
        }
    }
}

pub(super) fn content(b: &KnownBlock, store: &YrsStore) -> Vec<Inline> {
    let mut out = Vec::new();
    for (index, item) in b.content.iter().enumerate() {
        if matches!(item.kind, InlineKind::Known(InlineValue::Text { .. })) {
            push_run(&mut out, item.clone(), store.named_text(&name(b.id, index)));
        } else {
            out.push(item.clone());
        }
    }
    if out.is_empty() {
        out.push(empty_paragraph());
    }
    out
}

struct Span {
    index: usize,
    start: usize,
    end: usize,
    raw: Option<String>,
}

struct DisplayRun<'a> {
    // Empty templates are skipped, so this grouping matches content() after a
    // deleted run makes two equally styled runs adjacent.
    template: Option<&'a Inline>,
    raw: String,
}

fn same_style(a: &Inline, b: &Inline) -> bool {
    a.extra == b.extra
        && matches!((&a.kind,&b.kind),
        (InlineKind::Known(InlineValue::Text{marks:x,..}), InlineKind::Known(InlineValue::Text{marks:y,..})) if x==y)
}

fn visible_cut(runs: &[DisplayRun<'_>], offset: usize) -> io::Result<usize> {
    let (mut visible, mut native) = (0, 0);
    for run in runs {
        let width = run.raw.nfc().count();
        if offset <= visible + width {
            return Ok(native + text::boundary(&run.raw, offset - visible)?);
        }
        visible += width;
        native += run.raw.chars().count();
    }
    if offset == visible {
        Ok(native)
    } else {
        Err(invalid("range is outside the rich block"))
    }
}

pub(super) fn splice(
    b: &KnownBlock,
    store: &YrsStore,
    at: usize,
    delete: usize,
    input: &str,
) -> io::Result<Edits> {
    let input = text::normalized(input)?;
    let end = at
        .checked_add(delete)
        .ok_or_else(|| invalid("text range overflows"))?;
    let mut native = 0;
    let mut spans = Vec::new();
    let mut display: Vec<DisplayRun<'_>> = Vec::new();
    for (index, item) in b.content.iter().enumerate() {
        let (raw, editable) = match &item.kind {
            InlineKind::Known(InlineValue::Text { .. }) => {
                (store.named_text(&name(b.id, index)), true)
            }
            InlineKind::Unknown { .. } => {
                return Err(invalid("opaque inline has no editable position map"));
            }
            _ => {
                let mut atom = KnownBlock::new(b.id, BlockKind::Paragraph);
                atom.content.push(item.clone());
                (block_text(&Block::Known(atom)), false)
            }
        };
        let width = raw.chars().count();
        if !editable || width > 0 {
            if editable
                && let Some(last) = display.last_mut()
                && last.template.is_some_and(|other| same_style(other, item))
            {
                last.raw.push_str(&raw);
            } else {
                display.push(DisplayRun {
                    template: editable.then_some(item),
                    raw: raw.clone(),
                });
            }
        }
        spans.push(Span {
            index,
            start: native,
            end: native + width,
            raw: editable.then_some(raw),
        });
        native += width;
    }
    let at = visible_cut(&display, at)?;
    let end = visible_cut(&display, end)?;
    if spans
        .iter()
        .any(|s| s.raw.is_none() && at < s.end && s.start < end)
    {
        return Err(invalid("range intersects a protected inline"));
    }
    // At a replacement use the first removed character's marks; at an
    // insertion prefer the visible text on the left side of the boundary.
    let target = if delete > 0 {
        spans
            .iter()
            .find(|s| s.start <= at && at < s.end && s.raw.is_some())
    } else {
        spans
            .iter()
            .find(|s| s.start < at && at <= s.end && s.raw.is_some())
            .or_else(|| {
                spans
                    .iter()
                    .find(|s| s.start == at && s.end > at && s.raw.is_some())
            })
            .or_else(|| {
                spans
                    .iter()
                    .find(|s| s.start == at && s.end == at && s.raw.is_some())
            })
    }
    .ok_or_else(|| invalid("position requires an adjacent editable text run"))?;
    let mut edits = Vec::new();
    for span in &spans {
        let removed = end.min(span.end).saturating_sub(at.max(span.start));
        if removed == 0 && span.index != target.index {
            continue;
        }
        let raw = span.raw.as_ref().unwrap();
        let local = at.saturating_sub(span.start);
        let byte = |offset| raw.char_indices().nth(offset).map_or(raw.len(), |(i, _)| i);
        let start = byte(local);
        edits.push((
            name(b.id, span.index),
            TextChange::Splice {
                byte: start,
                remove_bytes: byte(local + removed) - start,
                insert: if span.index == target.index {
                    input.clone()
                } else {
                    String::new()
                },
            },
        ));
    }
    Ok(edits)
}

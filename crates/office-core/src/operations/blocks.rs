use super::{Change, Problem, Result, done, fresh_id, removed};
use crate::{Block, BlockKind, DocFile, Extra, Id, Inline, InlineKind, InlineValue};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BlockRange {
    pub block_id: Option<Id>,
    pub heading_id: Option<Id>,
    pub start_block_id: Option<Id>,
    pub end_block_id: Option<Id>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Position {
    pub before_block_id: Option<Id>,
    pub after_block_id: Option<Id>,
    pub parent_block_id: Option<Id>,
    pub index: Option<usize>,
}
pub fn walk_blocks<'a>(blocks: &'a [Block], visit: &mut impl FnMut(&'a Block)) {
    for block in blocks {
        visit(block);
        walk_blocks(block.children(), visit);
    }
}
pub fn count_blocks(blocks: &[Block]) -> usize {
    let mut count = 0;
    walk_blocks(blocks, &mut |_| count += 1);
    count
}
pub fn heading_level(b: &Block) -> Option<u64> {
    if let Block::Known(b) = b
        && b.kind == BlockKind::Heading
    {
        b.attrs.get("level")?.as_u64()
    } else {
        None
    }
}
/// Append visible text and report whether it still contains a template field.
fn inline_text(inlines: &[Inline], out: &mut String) -> bool {
    let mut has_field = false;
    for i in inlines {
        if let InlineKind::Known(k) = &i.kind {
            match k {
                InlineValue::Text { text, .. } => out.push_str(text),
                InlineValue::Ruby { base, .. } => out.push_str(base),
                InlineValue::Link { content, .. } => has_field |= inline_text(content, out),
                InlineValue::Image { alt, .. } => out.push_str(alt),
                InlineValue::Ref { target, .. } => out.push_str(target),
                InlineValue::Break => out.push('\n'),
                InlineValue::Field { name } => {
                    has_field = true;
                    out.push_str(name);
                }
                InlineValue::Footnote { name } => out.push_str(name),
            }
        }
    }
    has_field
}
fn append_block_text(
    kind: BlockKind,
    content: &[Inline],
    attrs: Option<&Extra>,
    out: &mut String,
) -> bool {
    let has_field = inline_text(content, out);
    if matches!(kind, BlockKind::Embed | BlockKind::Image)
        && let Some(caption) = attrs
            .and_then(|a| a.get("caption").or_else(|| a.get("alt")))
            .and_then(Value::as_str)
    {
        out.push_str(caption);
    }
    has_field
}
pub fn block_text(b: &Block) -> String {
    let mut out = String::new();
    if let Block::Known(b) = b {
        append_block_text(b.kind, &b.content, Some(&b.attrs), &mut out);
    }
    out
}

pub(crate) enum CellText {
    Filled(String),
    Unfilled,
}

// Layout cells store raw JSON. Only the displayed content matters here, so a
// paragraph can be read even when the template omitted its editing ID.
fn cell_blocks_text(blocks: &[Value], lines: &mut Vec<String>) -> Option<bool> {
    let mut has_field = false;
    for block in blocks {
        let kind = block.get("type")?.as_str()?;
        let Ok(kind) = BlockKind::deserialize(Value::String(kind.into())) else {
            continue;
        };
        let content = match block.get("content") {
            Some(v) => crate::json::typed::<Vec<Inline>>(v).ok()?,
            None => Vec::new(),
        };
        let mut line = String::new();
        has_field |= append_block_text(
            kind,
            &content,
            block.get("attrs").and_then(Value::as_object),
            &mut line,
        );
        if !line.is_empty() {
            lines.push(line);
        }
        if let Some(children) = block.get("children") {
            has_field |= cell_blocks_text(children.as_array()?, lines)?;
        }
    }
    Some(has_field)
}

/// A textual cell is a string, an inline sequence, or a sequence of blocks.
/// Keep an unfilled field distinct from its visible name, including in links.
pub(crate) fn cell_text(v: &Value) -> Option<CellText> {
    if let Some(s) = v.as_str() {
        return Some(CellText::Filled(s.to_owned()));
    }
    let items = v.as_array()?;
    let mut out = String::new();
    let has_field = if let Ok(inlines) = crate::json::typed::<Vec<Inline>>(v) {
        inline_text(&inlines, &mut out)
    } else {
        let mut lines = Vec::new();
        let has_field = cell_blocks_text(items, &mut lines)?;
        out = lines.join("\n");
        has_field
    };
    Some(if has_field {
        CellText::Unfilled
    } else {
        CellText::Filled(out)
    })
}
/// The printed text of a rich cell. None for a value that has no such text,
/// including one with a template field that is still to be filled.
pub fn rich_cell_text(v: &Value) -> Option<String> {
    match cell_text(v)? {
        CellText::Filled(text) => Some(text),
        CellText::Unfilled => None,
    }
}
fn locate(blocks: &[Block], id: Id) -> Result<Vec<usize>> {
    fn visit(
        blocks: &[Block],
        id: Id,
        path: &mut Vec<usize>,
        found: &mut Option<Vec<usize>>,
    ) -> Result<()> {
        for (i, b) in blocks.iter().enumerate() {
            path.push(i);
            if b.id() == Some(id) && found.replace(path.clone()).is_some() {
                return Err(Problem::invalid(
                    "/block_id",
                    "ブロック ID が重複しています。",
                ));
            }
            visit(b.children(), id, path, found)?;
            path.pop();
        }
        Ok(())
    }
    let mut found = None;
    visit(blocks, id, &mut Vec::new(), &mut found)?;
    found.ok_or_else(|| Problem::missing("/block_id", id))
}
fn siblings<'a>(mut blocks: &'a [Block], parent: &[usize]) -> &'a [Block] {
    for &i in parent {
        blocks = blocks[i].children();
    }
    blocks
}
fn siblings_mut<'a>(
    mut blocks: &'a mut Vec<Block>,
    parent: &[usize],
) -> Result<&'a mut Vec<Block>> {
    for &i in parent {
        let Block::Known(b) = &mut blocks[i] else {
            return Err(Problem::invalid(
                "/position",
                "未知ブロックに挿入できません。",
            ));
        };
        blocks = &mut b.children;
    }
    Ok(blocks)
}
fn span(blocks: &[Block], range: &BlockRange) -> Result<(Vec<usize>, std::ops::Range<usize>)> {
    let BlockRange {
        block_id,
        heading_id,
        start_block_id,
        end_block_id,
    } = *range;
    let invalid = || {
        Problem::invalid(
            "/range",
            "単一ブロック、見出し、または同じ親の開始・終了 ID を指定してください。",
        )
    };
    if block_id.is_some()
        && (heading_id.is_some() || start_block_id.is_some() || end_block_id.is_some())
        || heading_id.is_some() && (start_block_id.is_some() || end_block_id.is_some())
    {
        return Err(invalid());
    }
    let Some(anchor) = block_id.or(heading_id).or(start_block_id).or(end_block_id) else {
        return Ok((vec![], 0..blocks.len()));
    };
    let mut parent = locate(blocks, anchor)?;
    let i = parent.pop().unwrap();
    let group = siblings(blocks, &parent);
    let selection = if block_id.is_some() {
        i..i + 1
    } else if heading_id.is_some() {
        let level = heading_level(&group[i]).ok_or_else(invalid)?;
        let end = group[i + 1..]
            .iter()
            .position(|b| heading_level(b).is_some_and(|n| n <= level))
            .map_or(group.len(), |n| i + 1 + n);
        i..end
    } else {
        let start = if start_block_id.is_some() { i } else { 0 };
        let end = if let Some(last) = end_block_id {
            let mut path = locate(blocks, last)?;
            let j = path.pop().unwrap();
            if path != parent || j < start {
                return Err(invalid());
            }
            j + 1
        } else {
            group.len()
        };
        start..end
    };
    Ok((parent, selection))
}
pub fn select_blocks<'a>(blocks: &'a [Block], range: &BlockRange) -> Result<&'a [Block]> {
    let (parent, selection) = span(blocks, range)?;
    Ok(&siblings(blocks, &parent)[selection])
}
fn position(blocks: &[Block], pos: &Position) -> Result<(Vec<usize>, usize)> {
    if let Some(anchor) = pos.before_block_id.or(pos.after_block_id) {
        if pos.parent_block_id.is_some()
            || pos.index.is_some()
            || (pos.before_block_id.is_some() && pos.after_block_id.is_some())
        {
            return Err(Problem::invalid(
                "/position",
                "挿入位置の指定が重複しています。",
            ));
        }
        let mut path = locate(blocks, anchor)?;
        let index = path.pop().unwrap() + usize::from(pos.after_block_id.is_some());
        return Ok((path, index));
    }
    let parent = pos
        .parent_block_id
        .map(|id| locate(blocks, id))
        .transpose()?
        .unwrap_or_default();
    let n = siblings(blocks, &parent).len();
    let index = pos.index.unwrap_or(n);
    if index > n {
        return Err(Problem::invalid(
            "/position/index",
            "挿入位置が範囲外です。",
        ));
    }
    Ok((parent, index))
}
fn make_block(mut raw: Value, id: Option<Id>) -> Result<Block> {
    fn ids(raw: &mut Value, fixed: Option<Id>) -> Result<()> {
        let obj = raw
            .as_object_mut()
            .ok_or_else(|| Problem::invalid("/block", "ブロックはオブジェクトで指定します。"))?;
        if let Some(expected) = fixed
            && obj.get("id").is_some_and(|v| v != &json!(expected))
        {
            return Err(Problem::invalid(
                "/block/id",
                "既存ブロックの ID は変更できません。",
            ));
        }
        if !obj.contains_key("id") {
            obj.insert(
                "id".into(),
                json!(match fixed {
                    Some(id) => id,
                    None => fresh_id()?,
                }),
            );
        }
        if let Some(children) = obj.get_mut("children").and_then(Value::as_array_mut) {
            for child in children {
                ids(child, None)?;
            }
        }
        Ok(())
    }
    ids(&mut raw, id)?;
    crate::json::typed(&raw).map_err(|e| Problem::invalid("/block", e))
}
fn replace_items(items: &mut [Inline], find: &str, replace: &str) -> usize {
    let mut n = 0;
    for item in items {
        if let InlineKind::Known(value) = &mut item.kind {
            let mut apply = |s: &mut String| {
                let count = s.matches(find).count();
                if count > 0 {
                    *s = s.replace(find, replace);
                    n += count;
                }
            };
            match value {
                InlineValue::Text { text, .. } => apply(text),
                InlineValue::Ruby { base, ruby } => {
                    apply(base);
                    apply(ruby);
                }
                InlineValue::Link { content, .. } => n += replace_items(content, find, replace),
                _ => {}
            }
        }
    }
    n
}
fn replace_blocks(blocks: &mut [Block], find: &str, replace: &str) -> Result<usize> {
    let mut count = 0;
    for b in blocks {
        if let Block::Known(k) = b {
            let mut visible = String::new();
            inline_text(&k.content, &mut visible);
            let expected = visible.replace(find, replace);
            count += replace_items(&mut k.content, find, replace);
            visible.clear();
            inline_text(&k.content, &mut visible);
            if visible != expected {
                return Err(Problem::invalid(
                    "/find",
                    "書式境界や保護された参照をまたぐ置換です。",
                ));
            }
            count += replace_blocks(&mut k.children, find, replace)?;
        }
    }
    Ok(count)
}

pub(crate) fn apply(d: &mut DocFile, change: Change) -> Result<(Value, Option<Value>)> {
    let blocks = &mut d.blocks;
    Ok(match change {
        Change::DocInsertBlock {
            position: pos,
            block,
        } => {
            let block = make_block(block, None)?;
            let id = block.id();
            let (parent, i) = position(blocks, &pos)?;
            siblings_mut(blocks, &parent)?.insert(i, block);
            done(json!({"new_block_id":id}))
        }
        Change::DocUpdateBlock { block_id, block } => {
            let mut parent = locate(blocks, block_id)?;
            let i = parent.pop().unwrap();
            siblings_mut(blocks, &parent)?[i] = make_block(block, Some(block_id))?;
            done(json!({}))
        }
        Change::DocMoveBlock {
            block_id,
            new_position,
        } => {
            let mut old = locate(blocks, block_id)?;
            let i = old.pop().unwrap();
            let block = siblings_mut(blocks, &old)?.remove(i);
            let (parent, j) = position(blocks, &new_position)?;
            siblings_mut(blocks, &parent)?.insert(j, block);
            done(json!({}))
        }
        Change::DocDeleteBlock { block_id } => {
            let mut old = locate(blocks, block_id)?;
            let i = old.pop().unwrap();
            let block = siblings_mut(blocks, &old)?.remove(i);
            removed(
                json!({"block":block,"index":i,"parent_block_id":old.split_last().and_then(|(&last,p)|siblings(blocks,p)[last].id())}),
            )
        }
        Change::DocReplaceText {
            find,
            replace,
            scope,
        } => {
            if find.is_empty() {
                return Err(Problem::invalid(
                    "/find",
                    "空の検索文字列は指定できません。",
                ));
            }
            let replacement = super::super::normalize_string(&replace);
            let (parent, selection) = span(blocks, &scope)?;
            let n = replace_blocks(
                &mut siblings_mut(blocks, &parent)?[selection],
                &find,
                &replacement,
            )?;
            done(json!({"replaced_count":n}))
        }
        Change::DocUpdateMeta { meta } => {
            update_meta(&mut d.header.meta, meta)?;
            done(json!({}))
        }
        _ => {
            return Err(Problem::unsupported(
                "文書には文書用の変更を指定してください。",
            ));
        }
    })
}

pub(crate) fn update_meta(
    target: &mut crate::Meta,
    meta: serde_json::Map<String, Value>,
) -> Result<()> {
    let mut current = json!(*target);
    for (key, v) in meta {
        if !matches!(
            key.as_str(),
            "title" | "description" | "ai_notes" | "language" | "tags" | "source"
        ) && !key.starts_with("x-")
        {
            return Err(Problem::invalid(
                "/meta",
                format!("更新できないメタデータです: {key}"),
            ));
        }
        current[&key] = v;
    }
    *target = crate::json::typed(&current).map_err(|e| Problem::invalid("/meta", e))?;
    Ok(())
}

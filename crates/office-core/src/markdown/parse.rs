use super::attrs;
use crate::{Block, BlockKind, Extra, Id, Inline, InlineKind, InlineValue, KnownBlock, LoadError};
use comrak::{
    Arena, Node, Options,
    nodes::{ListType, NodeValue, TableAlignment},
    parse_document,
};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use ulid::Ulid;

fn new_block(kind: BlockKind) -> KnownBlock {
    KnownBlock::new(Id(Ulid::nil()), kind)
}

fn opaque(name: &str, source: &str) -> Block {
    Block::Unknown {
        raw: Extra::from_iter([
            ("type".into(), json!(name)),
            ("markdown".into(), json!(source)),
            ("id".into(), json!(Ulid::nil().to_string())),
        ]),
    }
}

#[derive(Clone)]
enum Marker {
    Open(String, Option<Extra>),
    Close,
    Attrs(Extra),
}

fn marker(line: &str) -> Option<Marker> {
    let line = line.trim_end();
    if line == ":::" {
        return Some(Marker::Close);
    }
    if let Some(rest) = line
        .strip_prefix(":::")
        .filter(|s| s.starts_with(char::is_whitespace))
    {
        let mut fields = rest.trim().splitn(2, char::is_whitespace);
        let name = fields.next()?.to_owned();
        return Some(Marker::Open(
            name,
            attrs::parse(fields.next().unwrap_or("")),
        ));
    }
    let inside = line.strip_prefix('{')?.strip_suffix('}')?;
    if inside.starts_with('{') || inside.is_empty() {
        return None;
    }
    Some(Marker::Attrs(attrs::parse(inside)?))
}

enum Part {
    Block(Block),
    Mark(Marker),
}
struct Piece {
    start: usize,
    end: usize,
    part: Part,
}

fn list_prefix(line: &str) -> Option<usize> {
    let trimmed = line.trim_start_matches([' ', '\t']);
    let marker = if trimmed.starts_with(['-', '+', '*']) {
        1
    } else {
        let digits = trimmed.bytes().take_while(u8::is_ascii_digit).count();
        if !(1..=9).contains(&digits) || !trimmed[digits..].starts_with(['.', ')']) {
            return None;
        }
        digits + 1
    };
    trimmed[marker..]
        .starts_with([' ', '\t'])
        .then(|| line.len() - trimmed.len() + marker + 1)
}

// Keep the container prefix in the masked source. Comrak then places the
// marker in its real parent, even in a list nested inside a block quote.
fn content_start(mut line: &str) -> usize {
    let len = line.len();
    loop {
        line = line.trim_start_matches([' ', '\t']);
        if let Some(rest) = line.strip_prefix('>') {
            line = rest;
        } else if let Some(prefix) = list_prefix(line) {
            line = &line[prefix..];
        } else {
            return len - line.len();
        }
    }
}

pub(super) fn body(text: &str) -> Result<Vec<Block>, LoadError> {
    let lines: Vec<_> = text.lines().collect();
    let mut options = Options::default();
    options.extension.table = true;
    options.extension.footnotes = true;
    options.extension.strikethrough = true;
    options.extension.cjk_friendly_emphasis = true;
    options.parse.leave_footnote_definitions = true;
    options.parse.escaped_char_spans = true;
    let arena = Arena::new();
    let initial = parse_document(&arena, text, &options);
    #[derive(Clone, Copy, PartialEq)]
    enum Region {
        Text,
        Code,
        Html(usize),
        HtmlUntilBlank(usize),
    }
    let mut regions = vec![Region::Text; lines.len()];
    for node in initial.descendants() {
        let data = node.data.borrow();
        let p = data.sourcepos;
        let range = p.start.line.saturating_sub(1)..p.end.line.min(lines.len());
        let region = match &data.value {
            NodeValue::CodeBlock(_) | NodeValue::Code(_) => Region::Code,
            NodeValue::HtmlBlock(h) if h.block_type >= 6 => Region::HtmlUntilBlank(p.start.line),
            NodeValue::HtmlBlock(_) => Region::Html(p.start.line),
            _ => continue,
        };
        regions[range].fill(region);
    }
    let mut markers = BTreeMap::new();
    let mut masked = String::new();
    let mut original_lines = Vec::new();
    let mut opaque_depth: usize = 0;
    let mut directive_depth: usize = 0;
    let mut interrupted_html = Region::Text;
    for (i, line) in lines.iter().enumerate() {
        let (prefix, content) = line.split_at(content_start(line));
        let mark = marker(content);
        let region = regions[i];
        let inside_html = matches!(region, Region::HtmlUntilBlank(_)) && region != interrupted_html;
        let closes_directive = matches!(mark, Some(Marker::Close)) && directive_depth > 0;
        if opaque_depth > 0 {
            if region != Region::Code {
                match mark {
                    Some(Marker::Open(..)) => opaque_depth += 1,
                    Some(Marker::Close) => opaque_depth -= 1,
                    _ => {}
                }
            }
            masked.push_str(prefix);
            // Keep a quoted or indented opaque region in its container.
            masked.push_str("<!-- office-markdown-marker -->");
            if opaque_depth == 0 {
                markers.insert(i, Marker::Close);
                directive_depth -= 1;
                interrupted_html = region;
            }
        } else if (matches!(region, Region::Text | Region::HtmlUntilBlank(_))
            || region == interrupted_html)
            && (!inside_html || closes_directive)
            && let Some(mark) = mark
        {
            if inside_html {
                // CommonMark HTML types 6 and 7 need a blank line to end.
                masked.push_str(prefix);
                masked.push('\n');
                original_lines.push(i + 1);
                interrupted_html = region;
            }
            match &mark {
                Marker::Open(name, attrs) => {
                    crate::json::check_block_type_name(name).map_err(|message| {
                        LoadError::new(i + 1, prefix.chars().count() + 1, "/body", message)
                    })?;
                    directive_depth += 1;
                    if attrs.is_none() || !matches!(name.as_str(), "callout" | "columns" | "quote")
                    {
                        opaque_depth = 1;
                    }
                }
                Marker::Close => directive_depth = directive_depth.saturating_sub(1),
                Marker::Attrs(_) => {}
            }
            markers.insert(i, mark);
            masked.push_str(prefix);
            masked.push_str("<!-- office-markdown-marker -->");
        } else {
            masked.push_str(line);
        }
        masked.push('\n');
        original_lines.push(i + 1);
    }
    let arena = Arena::new();
    let root = parse_document(&arena, &masked, &options);
    for node in root.descendants() {
        let pos = &mut node.data.borrow_mut().sourcepos;
        for line in [&mut pos.start.line, &mut pos.end.line] {
            if *line > 0 {
                *line = original_lines
                    .get(*line - 1)
                    .copied()
                    .unwrap_or(lines.len());
            }
        }
    }
    Ok(children(root, &lines, &markers))
}

fn children(parent: Node<'_>, lines: &[&str], markers: &BTreeMap<usize, Marker>) -> Vec<Block> {
    let document = matches!(parent.data.borrow().value, NodeValue::Document);
    let mut pieces = Vec::new();
    let mut used = 0;
    for node in parent.children() {
        let p = node.data.borrow().sourcepos;
        let start = p.start.line.saturating_sub(1).min(lines.len());
        let end = node
            .descendants()
            .map(|n| n.data.borrow().sourcepos.end.line)
            .max()
            .unwrap_or(p.end.line)
            .min(lines.len())
            .max(start);
        // Keep invisible document-wide reference definitions in their source position.
        if document && used < start {
            add_gap(&mut pieces, lines, used, start)
        }
        let mark = matches!(&node.data.borrow().value, NodeValue::HtmlBlock(_))
            .then(|| markers.get(&start))
            .flatten();
        let part = match mark {
            Some(m) => Part::Mark(m.clone()),
            None => Part::Block(block(node, lines, markers)),
        };
        pieces.push(Piece { start, end, part });
        used = used.max(end);
    }
    if document {
        add_gap(&mut pieces, lines, used, lines.len())
    }
    fold(pieces, lines, parent)
}

fn add_gap(pieces: &mut Vec<Piece>, lines: &[&str], mut start: usize, mut end: usize) {
    while start < end && lines[start].trim().is_empty() {
        start += 1
    }
    while start < end && lines[end - 1].trim().is_empty() {
        end -= 1
    }
    if start < end {
        pieces.push(Piece {
            start,
            end,
            part: Part::Block(opaque("markdown.raw", &lines[start..end].join("\n"))),
        })
    }
}

struct Frame {
    name: String,
    attrs: Option<Extra>,
    start: usize,
    blocks: Vec<Block>,
}

// Store opaque Markdown relative to its container, so rendering adds the
// quote/list indentation exactly once. All AST positions still refer to the document.
fn fragment(parent: Node<'_>, lines: &[&str], start: usize, end: usize) -> String {
    let ancestors: Vec<_> = parent.ancestors().collect();
    lines[start..end]
        .iter()
        .enumerate()
        .map(|(i, &original)| {
            let mut line = original;
            for ancestor in ancestors.iter().rev() {
                let data = ancestor.data.borrow();
                match &data.value {
                    NodeValue::BlockQuote => {
                        if let Some(rest) = line.trim_start().strip_prefix('>') {
                            line = rest.strip_prefix(' ').unwrap_or(rest);
                        }
                    }
                    NodeValue::Item(item) => {
                        let prefix = if start + i + 1 == data.sourcepos.start.line {
                            list_prefix(line).unwrap_or(0)
                        } else {
                            (line.len() - line.trim_start_matches(' ').len())
                                .min(item.padding + item.marker_offset)
                        };
                        line = &line[prefix..];
                    }
                    _ => {}
                }
            }
            line
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn fold(pieces: Vec<Piece>, lines: &[&str], parent: Node<'_>) -> Vec<Block> {
    let mut root = Vec::new();
    let mut stack: Vec<Frame> = Vec::new();
    for piece in pieces {
        let in_directive = !stack.is_empty();
        let blocks = stack.last_mut().map(|f| &mut f.blocks).unwrap_or(&mut root);
        match piece.part {
            Part::Block(b) => blocks.push(b),
            Part::Mark(Marker::Open(name, attrs)) => stack.push(Frame {
                name,
                attrs,
                start: piece.start,
                blocks: Vec::new(),
            }),
            Part::Mark(Marker::Close) if in_directive => {
                let f = stack.pop().unwrap();
                let kind = match f.name.as_str() {
                    "callout" => Some(BlockKind::Callout),
                    "quote" => Some(BlockKind::Quote),
                    "columns" => Some(BlockKind::Columns),
                    _ => None,
                };
                let b = if let (Some(k), Some(attrs)) = (kind, f.attrs) {
                    let mut b = new_block(k);
                    b.attrs = attrs;
                    b.children = f.blocks;
                    Block::Known(b)
                } else {
                    opaque(&f.name, &fragment(parent, lines, f.start, piece.end))
                };
                stack
                    .last_mut()
                    .map(|f| &mut f.blocks)
                    .unwrap_or(&mut root)
                    .push(b);
            }
            // An anchored attribute line after an empty paragraph is the spelling
            // already emitted by the JMD writer. Attribute lines immediately
            // following nonempty Markdown still belong to that block.
            Part::Mark(Marker::Attrs(attrs))
                if matches!(parent.data.borrow().value, NodeValue::Document)
                    && (piece.start == 0 || lines[piece.start - 1].trim().is_empty())
                    && ["anchor", "x-office:id"].iter().any(|k| {
                        attrs
                            .get(*k)
                            .and_then(Value::as_str)
                            .is_some_and(|id| id.parse::<crate::Id>().is_ok())
                    }) =>
            {
                let mut blank = new_block(BlockKind::Paragraph);
                blank.attrs = attrs;
                blocks.push(Block::Known(blank));
            }
            Part::Mark(Marker::Attrs(attrs)) => match blocks.last_mut() {
                Some(Block::Known(b)) => b.attrs.extend(attrs),
                _ => blocks.push(opaque(
                    "markdown.raw",
                    &fragment(parent, lines, piece.start, piece.end),
                )),
            },
            Part::Mark(Marker::Close) => blocks.push(opaque(
                "markdown.raw",
                &fragment(parent, lines, piece.start, piece.end),
            )),
        }
    }
    if let Some(unclosed) = stack.first() {
        root.push(opaque(
            &unclosed.name,
            &fragment(
                parent,
                lines,
                unclosed.start,
                parent
                    .data
                    .borrow()
                    .sourcepos
                    .end
                    .line
                    .max(unclosed.start)
                    .min(lines.len()),
            ),
        ))
    }
    root
}

fn source(node: Node<'_>, lines: &[&str]) -> String {
    let pos = node.data.borrow().sourcepos;
    let start = pos.start.line.saturating_sub(1).min(lines.len());
    let end = pos.end.line.min(lines.len()).max(start);
    let mut body = lines[start..end].to_vec();
    if let Some(last) = body.last_mut() {
        *last = last.get(..pos.end.column.min(last.len())).unwrap_or(last);
    }
    if let Some(first) = body.first_mut() {
        *first = first
            .get(pos.start.column.saturating_sub(1)..)
            .unwrap_or(first);
    }
    body.join("\n")
}

fn block(node: Node<'_>, lines: &[&str], markers: &BTreeMap<usize, Marker>) -> Block {
    let data = node.data.borrow();
    let mut b = match &data.value {
        NodeValue::Heading(h) => {
            let mut b = new_block(BlockKind::Heading);
            b.attrs.insert("level".into(), json!(h.level));
            b
        }
        NodeValue::Paragraph => {
            let raw = source(node, lines);
            if let Some(s) = raw
                .strip_prefix("{{embed:")
                .and_then(|s| s.strip_suffix("}}"))
                && !s.contains('\n')
                && let Some(fields) = attrs::parse(s)
            {
                if fields.contains_key("sheet") && fields.contains_key("source") {
                    return opaque("markdown.raw", &raw);
                }
                let mut b = new_block(BlockKind::Embed);
                b.attrs = fields;
                return Block::Known(b);
            }
            new_block(BlockKind::Paragraph)
        }
        NodeValue::List(list) => {
            let mut b = new_block(BlockKind::List);
            let ordered = list.list_type == ListType::Ordered;
            b.attrs.insert("ordered".into(), json!(ordered));
            if ordered && list.start != 1 {
                b.attrs.insert("start".into(), json!(list.start));
            }
            b
        }
        NodeValue::Item(_) => new_block(BlockKind::ListItem),
        NodeValue::BlockQuote => new_block(BlockKind::Quote),
        NodeValue::ThematicBreak => new_block(BlockKind::Divider),
        NodeValue::Table(t) => {
            let mut b = new_block(BlockKind::Table);
            b.attrs.insert(
                "alignment".into(),
                json!(
                    t.alignments
                        .iter()
                        .map(|a| match a {
                            TableAlignment::None => "none",
                            TableAlignment::Left => "left",
                            TableAlignment::Right => "right",
                            TableAlignment::Center => "center",
                        })
                        .collect::<Vec<_>>()
                ),
            );
            b
        }
        NodeValue::TableRow(header) => {
            let mut b = new_block(BlockKind::TableRow);
            b.attrs.insert("header".into(), json!(header));
            b
        }
        NodeValue::TableCell => new_block(BlockKind::TableCell),
        NodeValue::FootnoteDefinition(f) => {
            let mut b = new_block(BlockKind::Footnote);
            b.attrs.insert("name".into(), json!(f.name));
            b
        }
        NodeValue::CodeBlock(code) => {
            let mut b = new_block(BlockKind::Code);
            b.attrs.insert("language".into(), json!(code.info));
            b.content.push(Inline::text(code.literal.clone()));
            return Block::Known(b);
        }
        NodeValue::HtmlBlock(h) => {
            return opaque("markdown.html", h.literal.trim_end_matches('\n'));
        }
        _ => return opaque("markdown.raw", &source(node, lines)),
    };
    if matches!(
        b.kind,
        BlockKind::Paragraph | BlockKind::Heading | BlockKind::TableCell
    ) {
        b.content = inlines(node, lines, &[]);
        // An escaped character is a node of its own in CommonMark. Left apart,
        // "13:30" would come back from a save as three runs to edit.
        crate::edit::join_text(&mut b.content);
    } else {
        b.children = children(node, lines, markers);
    }
    Block::Known(b)
}

fn inlines(parent: Node<'_>, lines: &[&str], marks: &[String]) -> Vec<Inline> {
    let mut out = Vec::new();
    for node in parent.children() {
        let data = node.data.borrow();
        let (value, title) = match &data.value {
            NodeValue::Text(s) => {
                out.extend(extensions(s, marks));
                continue;
            }
            NodeValue::Escaped => {
                let text = node
                    .children()
                    .filter_map(|n| match &n.data.borrow().value {
                        NodeValue::Text(s) => Some(s.to_string()),
                        _ => None,
                    })
                    .collect::<String>();
                out.push(marked_text(text, marks));
                continue;
            }
            NodeValue::Strong | NodeValue::Emph | NodeValue::Strikethrough => {
                let mut nested = marks.to_vec();
                nested.push(
                    match data.value {
                        NodeValue::Strong => "bold",
                        NodeValue::Emph => "italic",
                        _ => "strike",
                    }
                    .into(),
                );
                out.extend(inlines(node, lines, &nested));
                continue;
            }
            NodeValue::Code(code) => {
                let mut m = marks.to_vec();
                m.push("code".into());
                out.push(marked_text(code.literal.clone(), &m));
                continue;
            }
            NodeValue::Link(l) => (
                InlineValue::Link {
                    href: l.url.clone(),
                    content: inlines(node, lines, &[]),
                },
                Some(&l.title),
            ),
            NodeValue::Image(l) => {
                let alt = node
                    .descendants()
                    .filter_map(|n| match &n.data.borrow().value {
                        NodeValue::Text(s) => Some(s.to_string()),
                        NodeValue::Code(c) => Some(c.literal.clone()),
                        _ => None,
                    })
                    .collect::<String>();
                (
                    InlineValue::Image {
                        src: l.url.clone(),
                        alt,
                    },
                    Some(&l.title),
                )
            }
            NodeValue::SoftBreak => {
                let mut i = Inline::new(InlineValue::Break);
                i.extra.insert("soft".into(), json!(true));
                out.push(i);
                continue;
            }
            NodeValue::LineBreak => (InlineValue::Break, None),
            NodeValue::FootnoteReference(r) => (
                InlineValue::Footnote {
                    name: r.name.clone(),
                },
                None,
            ),
            _ => {
                let raw = if let NodeValue::HtmlInline(html) = &data.value {
                    html.clone()
                } else {
                    source(node, lines)
                };
                out.push(Inline {
                    kind: InlineKind::Unknown {
                        name: "markdown.raw".into(),
                    },
                    extra: Extra::from_iter([("markdown".into(), json!(raw))]),
                });
                continue;
            }
        };
        let mut i = Inline::new(value);
        if let Some(t) = title
            && !t.is_empty()
        {
            i.extra.insert("title".into(), json!(t));
        }
        if !marks.is_empty() {
            i.extra.insert("marks".into(), json!(marks));
        }
        out.push(i);
    }
    out
}

fn marked_text(text: impl Into<String>, marks: &[String]) -> Inline {
    Inline::new(InlineValue::Text {
        text: text.into(),
        marks: marks.to_vec(),
    })
}

fn extensions(text: &str, marks: &[String]) -> Vec<Inline> {
    let mut out = Vec::new();
    let mut cursor = 0;
    let mut literal = 0;
    while let Some(offset) = text[cursor..].find('{') {
        let start = cursor + offset;
        cursor = start + 1;
        let tail = &text[start..];
        // Attribute spans use brackets to bound a phrase; an unbracketed
        // suffix applies to the preceding word.
        if let Some((name, syntax)) = [
            ("emphasis", "{.emphasis}"),
            ("tcy", "{.tcy}"),
            ("underline", "{.underline}"),
        ]
        .into_iter()
        .find(|(_, tag)| tail.starts_with(tag))
        {
            let before = &text[literal..start];
            let span = if let Some(prefix) = before.strip_suffix(']') {
                prefix.rfind('[').map(|i| (&prefix[..i], &prefix[i + 1..]))
            } else {
                let word = before.split_whitespace().next_back().unwrap_or("");
                before
                    .strip_suffix(word)
                    .filter(|_| !word.is_empty())
                    .map(|prefix| (prefix, word))
            };
            if let Some((prefix, word)) = span {
                if !prefix.is_empty() {
                    out.push(marked_text(prefix, marks))
                }
                let mut nested = marks.to_vec();
                nested.push(name.into());
                out.push(marked_text(word, &nested));
                cursor = start + syntax.len();
                literal = cursor;
                continue;
            }
        }
        let parsed = if let Some(t) = tail.strip_prefix("{{") {
            t.split_once("}}").and_then(|(expr, _)| {
                let value = if let Some(name) = expr.strip_prefix("field:") {
                    InlineValue::Field { name: name.into() }
                } else {
                    let (kind, target) = expr.strip_prefix("ref:")?.split_once(':')?;
                    InlineValue::Ref {
                        target: target.into(),
                        kind: kind.into(),
                    }
                };
                Some((Inline::new(value), expr.len() + 4))
            })
        } else {
            tail[1..].split_once('}').and_then(|(expr, _)| {
                let (base, ruby) = expr.split_once('|')?;
                if base.is_empty() || ruby.is_empty() || expr.contains('{') {
                    return None;
                }
                Some((
                    Inline::new(InlineValue::Ruby {
                        base: base.into(),
                        ruby: ruby.into(),
                    }),
                    expr.len() + 2,
                ))
            })
        };
        if let Some((mut inline, len)) = parsed {
            if start > literal {
                out.push(marked_text(&text[literal..start], marks))
            }
            if !marks.is_empty() {
                inline
                    .extra
                    .insert("marks".into(), Value::from(marks.to_vec()));
            }
            out.push(inline);
            cursor = start + len;
            literal = cursor;
        }
    }
    if literal < text.len() {
        out.push(marked_text(&text[literal..], marks))
    }
    out
}

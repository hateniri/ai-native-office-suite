use super::attrs;
use crate::{Block, BlockKind, Extra, Inline, InlineKind, InlineValue, KnownBlock, SaveError};
use serde_json::Value;

pub(super) fn document(items: &[Block]) -> Result<String, SaveError> {
    let mut parts = Vec::new();
    for item in items {
        let mut text = block(item, false)?;
        if let Block::Known(b) = item {
            let id = if b.attrs.contains_key("anchor") {
                format!("x-office:id={}", b.id)
            } else {
                format!("#{}", b.id)
            };
            if let Some((_, last)) = text.rsplit_once('\n')
                && last.starts_with('{')
                && !last.starts_with("{{")
                && last.ends_with('}')
                && attrs::parse(&last[1..last.len() - 1]).is_some()
            {
                text.pop();
                text.push_str(&format!(" {id}}}"));
            } else {
                text.push_str(&format!("\n{{{id}}}"))
            }
        }
        parts.push(text);
    }
    Ok(parts.join("\n\n"))
}

pub(super) fn blocks(items: &[Block]) -> Result<String, SaveError> {
    let mut previous = None;
    let mut alternate = false;
    let mut parts = Vec::new();
    for item in items {
        let family = match item {
            Block::Known(b) if b.kind == BlockKind::List => {
                Some(b.attrs.get("ordered") == Some(&Value::Bool(true)))
            }
            _ => None,
        };
        alternate = family.is_some() && family == previous && !alternate;
        parts.push(block(item, alternate)?);
        previous = family;
    }
    Ok(parts.join("\n\n"))
}

fn block(item: &Block, alternate: bool) -> Result<String, SaveError> {
    let b = match item {
        Block::Known(b) => b,
        Block::Unknown { raw } => {
            return raw
                .get("markdown")
                .and_then(Value::as_str)
                .map(str::to_owned)
                .ok_or_else(|| SaveError("unknown block has no Markdown source".into()));
        }
    };
    use BlockKind::*;
    let (mut s, skip): (String, &[&str]) = match b.kind {
        Heading => {
            let level = b
                .attrs
                .get("level")
                .and_then(Value::as_u64)
                .filter(|v| (1..=6).contains(v))
                .ok_or_else(|| SaveError("invalid heading level".into()))?;
            (
                format!("{} {}", "#".repeat(level as usize), inlines(&b.content)?),
                &["level"],
            )
        }
        Paragraph | TableCell => (inlines(&b.content)?, &[]),
        List => {
            let ordered = b.attrs.get("ordered") == Some(&Value::Bool(true));
            let start = b.attrs.get("start").and_then(Value::as_u64).unwrap_or(1);
            let mut items = Vec::new();
            for (i, child) in b.children.iter().enumerate() {
                let prefix = if ordered {
                    format!(
                        "{}{} ",
                        start.saturating_add(i as u64),
                        if alternate { ')' } else { '.' }
                    )
                } else {
                    if alternate { "+ " } else { "- " }.into()
                };
                items.push(indent(
                    &block(child, false)?,
                    &prefix,
                    &" ".repeat(prefix.len()),
                ));
            }
            (items.join("\n"), &["ordered", "start"])
        }
        ListItem => (blocks(&b.children)?, &[]),
        Quote => (indent(&blocks(&b.children)?, "> ", "> "), &[]),
        Divider => ("---".into(), &[]),
        Table => (table(b)?, &["alignment"]),
        TableRow => return Err(SaveError("table row outside a table".into())),
        Code => {
            let mut text = String::new();
            for i in &b.content {
                if let InlineKind::Known(InlineValue::Text { text: t, .. }) = &i.kind {
                    text.push_str(t)
                } else {
                    return Err(SaveError("code blocks require text".into()));
                }
            }
            let info = string(&b.attrs, "language");
            let c = if info.contains('\x60') { '~' } else { '\x60' };
            let fence = fence(&text, c, 3);
            if !text.is_empty() && !text.ends_with('\n') {
                text.push('\n')
            }
            (format!("{fence}{info}\n{text}{fence}"), &["language"])
        }
        Callout | Columns => {
            let ty = if b.kind == Callout {
                "callout"
            } else {
                "columns"
            };
            let fields = attrs::render(&b.attrs, &[]);
            let fields = if fields.is_empty() {
                fields
            } else {
                format!(" {fields}")
            };
            return Ok(format!("::: {ty}{fields}\n{}\n:::", blocks(&b.children)?));
        }
        Embed => {
            if b.attrs.contains_key("sheet") && b.attrs.contains_key("source") {
                return Err(SaveError("embed has both sheet and source".into()));
            }
            let mut attrs = b.attrs.clone();
            if let Some(source) = attrs.remove("source") {
                attrs.insert("sheet".into(), source);
            }
            return Ok(format!("{{{{embed:{}}}}}", attrs::render(&attrs, &[])));
        }
        Footnote => {
            let name = string(&b.attrs, "name");
            (
                indent(&blocks(&b.children)?, &format!("[^{name}]: "), "    "),
                &["name"],
            )
        }
        Image => (
            format!(
                "![{}]({})",
                escape(string(&b.attrs, "alt")),
                destination(string(&b.attrs, "src"), "")
            ),
            &["alt", "src"],
        ),
    };
    let attributes = attrs::render(&b.attrs, skip);
    if !attributes.is_empty() {
        s.push_str(&format!("\n{{{attributes}}}"))
    }
    Ok(s)
}

fn table(b: &KnownBlock) -> Result<String, SaveError> {
    let alignment = b.attrs.get("alignment").and_then(Value::as_array);
    let mut lines = Vec::new();
    for (i, row) in b.children.iter().enumerate() {
        let Block::Known(row) = row else {
            return Err(SaveError("invalid table row".into()));
        };
        let mut cells = Vec::new();
        for cell in &row.children {
            // The GFM table scanner consumes one backslash before each pipe.
            cells.push(block(cell, false)?.replace("\\|", "|").replace('|', "\\|"));
        }
        lines.push(format!("| {} |", cells.join(" | ")));
        if i == 0 {
            let rules = (0..cells.len())
                .map(
                    |i| match alignment.and_then(|a| a.get(i)).and_then(Value::as_str) {
                        Some("left") => ":---",
                        Some("right") => "---:",
                        Some("center") => ":---:",
                        _ => "---",
                    },
                )
                .collect::<Vec<_>>();
            lines.push(format!("| {} |", rules.join(" | ")));
        }
    }
    Ok(lines.join("\n"))
}

fn indent(text: &str, first: &str, rest: &str) -> String {
    text.split('\n')
        .enumerate()
        .map(|(i, l)| format!("{}{l}", if i == 0 { first } else { rest }))
        .collect::<Vec<_>>()
        .join("\n")
}
fn string<'a>(attrs: &'a Extra, key: &str) -> &'a str {
    attrs.get(key).and_then(Value::as_str).unwrap_or("")
}
fn fence(text: &str, c: char, min: usize) -> String {
    let longest = text.split(|v| v != c).map(str::len).max().unwrap_or(0);
    c.to_string().repeat(min.max(longest + 1))
}
fn escape(s: &str) -> String {
    let mut out = String::new();
    for (i, c) in s.char_indices() {
        if c == '.'
            && s.as_bytes()[..i].last().is_some_and(u8::is_ascii_digit)
            && s.as_bytes().get(i + 1).is_some_and(u8::is_ascii_digit)
        {
            out.push(c);
            continue;
        }
        if "\\\x60*_~[]!<>|&{}#-+.):=".contains(c) {
            out.push('\\')
        }
        out.push(c);
    }
    out
}
fn literal_text(text: &str, line_start: bool, line_end: bool) -> String {
    let escaped = escape(&text.replace("\r\n", "\n"));
    let leading = if line_start {
        escaped.len() - escaped.trim_start_matches(' ').len()
    } else {
        0
    };
    let trailing = if line_end {
        escaped.trim_end_matches(' ').len()
    } else {
        escaped.len()
    };
    let mut output = String::new();
    for (i, c) in escaped.char_indices() {
        match c {
            ' ' if i < leading || i >= trailing => output.push_str("&#32;"),
            '\n' => output.push_str("&#10;"),
            '\t' => output.push_str("&#9;"),
            _ => output.push(c),
        }
    }
    output
}

fn destination(url: &str, title: &str) -> String {
    let url = url
        .replace('\\', "\\\\")
        .replace('<', "\\<")
        .replace('>', "\\>")
        .replace('&', "&amp;");
    if title.is_empty() {
        format!("<{url}>")
    } else {
        format!(
            "<{url}> \"{}\"",
            title
                .replace('\\', "\\\\")
                .replace('"', "\\\"")
                .replace('&', "&amp;")
        )
    }
}
fn mark(name: &str, closing: bool) -> &str {
    match name {
        "bold" => "**",
        "italic" => "*",
        "strike" => "~~",
        "emphasis" if closing => "]{.emphasis}",
        "tcy" if closing => "]{.tcy}",
        "underline" if closing => "]{.underline}",
        "emphasis" | "tcy" | "underline" => "[",
        _ => "",
    }
}

fn inlines(items: &[Inline]) -> Result<String, SaveError> {
    let mut out = String::new();
    let mut open: Vec<&str> = Vec::new();
    for (index, i) in items.iter().enumerate() {
        let marks: Vec<_> = match &i.kind {
            InlineKind::Known(InlineValue::Text { marks, .. }) => {
                marks.iter().map(String::as_str).collect()
            }
            _ => i
                .extra
                .get("marks")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect(),
        };
        if let Some(name) = marks
            .iter()
            .find(|name| **name != "code" && mark(name, false).is_empty())
        {
            return Err(SaveError(format!(
                "no JMD representation for inline mark {name}"
            )));
        }
        let styled: Vec<_> = marks
            .iter()
            .copied()
            .filter(|m| !mark(m, false).is_empty())
            .collect();
        let prefix = open.iter().zip(&styled).take_while(|(a, b)| a == b).count();
        for old in open[prefix..].iter().rev() {
            out.push_str(mark(old, true))
        }
        for new in &styled[prefix..] {
            out.push_str(mark(new, false))
        }
        open = styled;
        match &i.kind {
            InlineKind::Unknown { .. } => out.push_str(
                i.extra
                    .get("markdown")
                    .and_then(Value::as_str)
                    .ok_or_else(|| SaveError("unknown inline has no Markdown source".into()))?,
            ),
            InlineKind::Known(v) => match v {
                InlineValue::Text { text, .. } if marks.contains(&"code") => {
                    let f = fence(text, '\x60', 1);
                    let pad = if text.starts_with('\x60')
                        || text.ends_with('\x60')
                        || (text.starts_with(' ') && text.ends_with(' ') && !text.trim().is_empty())
                    {
                        " "
                    } else {
                        ""
                    };
                    out.push_str(&format!("{f}{pad}{text}{pad}{f}"))
                }
                InlineValue::Text { text, .. } => {
                    let line_end = items.get(index + 1).is_none_or(|next| {
                        matches!(next.kind, InlineKind::Known(InlineValue::Break))
                    });
                    out.push_str(&literal_text(
                        text,
                        out.is_empty() || out.ends_with('\n'),
                        line_end,
                    ));
                }
                InlineValue::Ruby { base, ruby } => out.push_str(&format!("{{{base}|{ruby}}}")),
                InlineValue::Field { name } => out.push_str(&format!("{{{{field:{name}}}}}")),
                InlineValue::Ref { target, kind } => {
                    out.push_str(&format!("{{{{ref:{kind}:{target}}}}}"))
                }
                InlineValue::Break => {
                    out.push_str(if i.extra.get("soft") == Some(&Value::Bool(true)) {
                        "\n"
                    } else {
                        "\\\n"
                    })
                }
                InlineValue::Footnote { name } => out.push_str(&format!("[^{name}]")),
                InlineValue::Link { href, content } => out.push_str(&format!(
                    "[{}]({})",
                    inlines(content)?,
                    destination(href, string(&i.extra, "title"))
                )),
                InlineValue::Image { src, alt } => out.push_str(&format!(
                    "![{}]({})",
                    escape(alt),
                    destination(src, string(&i.extra, "title"))
                )),
            },
        }
    }
    for old in open.iter().rev() {
        out.push_str(mark(old, true))
    }
    Ok(out)
}

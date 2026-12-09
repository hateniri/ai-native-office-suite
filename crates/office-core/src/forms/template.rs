use crate::{
    Block, BlockKind, Document, Extra, Format, Id, Inline, InlineKind, InlineValue, Sheet,
    SheetFile, edit,
    operations::{self, Problem, Result},
    validate,
};
use serde::Deserialize;
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet, HashSet},
    time::SystemTime,
};

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct Data {
    #[serde(default)]
    fields: Extra,
    #[serde(default)]
    tables: BTreeMap<String, TableData>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TableData {
    mode: Mode,
    rows: Vec<Extra>,
}
#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Mode {
    Replace,
    Append,
}

pub struct Generated {
    pub id: Id,
    pub format: Format,
    pub bytes: Vec<u8>,
}

fn scalar(fields: &Extra, name: &str) -> Result<Value> {
    fields.get(name).cloned().ok_or_else(|| {
        Problem::invalid(
            &format!("/data/fields/{name}"),
            "差込データが不足しています。",
        )
    })
}
fn text(value: &Value) -> String {
    if let Some(v) = value.as_str() {
        v.to_owned()
    } else {
        value.to_string()
    }
}
type Lookup<'a> = dyn FnMut(&str) -> Result<Value> + 'a;

fn fill_inlines(items: &mut [Inline], fields: &mut Lookup<'_>) -> Result<()> {
    for item in items {
        match &mut item.kind {
            InlineKind::Known(InlineValue::Field { name }) => {
                item.kind = Inline::text(text(&fields(name)?)).kind;
            }
            InlineKind::Known(InlineValue::Link { content, .. }) => fill_inlines(content, fields)?,
            _ => {}
        }
    }
    Ok(())
}
// CommonMark drops a paragraph with no content. Keep a field-only blank
// paragraph editable with the same block ID. Its logical field value is "".
pub(crate) const BLANK_PARAGRAPH: &str = "\u{200b}";

fn fill_blocks(blocks: &mut [Block], fields: &mut Lookup<'_>) -> Result<()> {
    for block in blocks {
        if let Block::Known(b) = block {
            let field_paragraph = b.kind == BlockKind::Paragraph
                && !b.content.is_empty()
                && b.content
                    .iter()
                    .all(|i| matches!(i.kind, InlineKind::Known(InlineValue::Field { .. })));
            fill_inlines(&mut b.content, fields)?;
            if field_paragraph && b.content.iter().all(|i| {
                matches!(
                    &i.kind, InlineKind::Known(InlineValue::Text { text, .. }) if text.is_empty()
                )
            }) {
                b.content[0].kind = Inline::text(BLANK_PARAGRAPH).kind;
            }
            fill_blocks(&mut b.children, fields)?;
        }
    }
    Ok(())
}
fn layout_string(src: &str, fields: &mut Lookup<'_>, loc: &str) -> Result<Value> {
    if src.trim_start().starts_with('=') {
        return Err(Problem::invalid(
            loc,
            "式は別セルの差込値を参照してください。",
        ));
    }
    let mut rendered = String::new();
    let mut tail = src;
    while let Some((before, rest)) = tail.split_once("{{field:") {
        rendered.push_str(before);
        let (name, after) = rest
            .split_once("}}")
            .ok_or_else(|| Problem::invalid(loc, "差込欄が閉じていません。"))?;
        let value = fields(name)?;
        if before.is_empty() && tail == src && after.is_empty() && !value.is_string() {
            return Ok(value);
        }
        rendered.push_str(&text(&value));
        tail = after;
    }
    rendered.push_str(tail);
    // A field containing a literal equals sign is text, even at the start of
    // a layout cell. Keep it as a rich text run so it cannot become a formula.
    if rendered.trim_start().starts_with('=') {
        return Ok(serde_json::json!([Inline::text(rendered)]));
    }
    Ok(Value::String(rendered))
}
// Layout cells keep their rich content as raw JSON. Rewrite only field nodes,
// including ones inside links and known blocks, preserving extension members.
fn fill_rich(items: &mut [Value], fields: &mut Lookup<'_>, loc: &str) -> Result<()> {
    for item in items {
        let Some(obj) = item.as_object_mut() else {
            continue;
        };
        let children: &[&str] = match obj.get("t").and_then(Value::as_str) {
            Some("field") => {
                let name = obj
                    .get("name")
                    .and_then(Value::as_str)
                    .ok_or_else(|| Problem::invalid(loc, "差込欄の名前を指定してください。"))?;
                let replacement = text(&fields(name)?);
                obj.remove("name");
                obj.insert("t".into(), Value::String("text".into()));
                obj.insert("text".into(), Value::String(replacement));
                continue;
            }
            Some("link") => &["content"],
            None if obj
                .get("type")
                .is_some_and(|t| BlockKind::deserialize(t).is_ok()) =>
            {
                &["content", "children"]
            }
            _ => continue,
        };
        for &key in children {
            if let Some(nested) = obj.get_mut(key).and_then(Value::as_array_mut) {
                fill_rich(nested, fields, loc)?;
            }
        }
    }
    Ok(())
}

fn fill_layout(value: &mut Value, fields: &mut Lookup<'_>, loc: &str) -> Result<()> {
    match value {
        Value::String(s) if s.contains("{{field:") => *value = layout_string(s, fields, loc)?,
        Value::Array(a) => fill_rich(a, fields, loc)?,
        _ => {}
    }
    Ok(())
}
fn fill_cells(book: &mut SheetFile, fields: &mut Lookup<'_>) -> Result<()> {
    for sheet in &mut book.sheets {
        if let Sheet::Layout(s) = sheet {
            for c in &mut s.cells {
                fill_layout(
                    &mut c.value,
                    fields,
                    &format!("/sheets/{}/cells/{}", s.id, c.reference),
                )?;
            }
        }
    }
    Ok(())
}

pub(crate) fn template_fields(doc: &Document) -> Result<BTreeSet<String>> {
    let mut names = BTreeSet::new();
    let mut record = |name: &str| {
        names.insert(name.to_owned());
        Ok(Value::String(String::new()))
    };
    map_template_fields(doc, &mut record)?;
    Ok(names)
}

pub(crate) fn map_template_fields(doc: &Document, fields: &mut Lookup<'_>) -> Result<Document> {
    let mut copy = doc.clone();
    match &mut copy {
        Document::Doc(d) => fill_blocks(&mut d.blocks, fields)?,
        Document::Sheet(s) => fill_cells(s, fields)?,
        _ => return Err(Problem::unsupported("unsupported template")),
    }
    Ok(copy)
}

fn fill_book(book: &mut SheetFile, data: Data) -> Result<()> {
    fill_cells(book, &mut |name| scalar(&data.fields, name))?;
    let mut seen = HashSet::new();
    for (name, table) in data.tables {
        let loc = format!("/data/tables/{name}");
        let id = match operations::find_sheet(book, &name) {
            Ok(Sheet::Table(t)) => t.id,
            _ => {
                return Err(Problem::invalid(
                    &loc,
                    "指定した table シートを特定できません。",
                ));
            }
        };
        if !seen.insert(id) {
            return Err(Problem::invalid(&loc, "同じ表が二重に指定されています。"));
        }
        if table.rows.len() > operations::MAX_BATCH
            || table.rows.iter().map(Extra::len).sum::<usize>() > operations::MAX_BATCH
        {
            return Err(Problem::invalid(
                &loc,
                "明細は1,000行・1,000セル以内で指定してください。",
            ));
        }
        let Some(t) = book.sheets.iter_mut().find_map(|s| match s {
            Sheet::Table(t) if t.id == id => Some(t),
            _ => None,
        }) else {
            unreachable!()
        };
        if matches!(table.mode, Mode::Replace) {
            t.rows.clear();
        }
        for (i, input) in table.rows.into_iter().enumerate() {
            let row = operations::new_row(t, input, true).map_err(|p| {
                Problem::invalid(&format!("{loc}/rows/{i}{}", p.location), p.message)
            })?;
            t.rows.push(row);
        }
    }
    Ok(())
}

pub fn generate_from_template(
    source: &[u8],
    template: &Document,
    mut data: Value,
    title: &str,
    actor: &str,
) -> Result<Generated> {
    if title.trim().is_empty() {
        return Err(Problem::invalid("/title", "題名を指定してください。"));
    }
    crate::normalize_value(&mut data, "/data", &mut false)
        .map_err(|e| Problem::invalid(&e.location, e.message))?;
    let data: Data = serde_path_to_error::deserialize(data)
        .map_err(|e| Problem::invalid(&format!("/data/{}", e.path()), e.inner()))?;
    for (name, v) in &data.fields {
        if !matches!(v, Value::String(_) | Value::Number(_) | Value::Bool(_)) {
            return Err(Problem::invalid(
                &format!("/data/fields/{name}"),
                "文字列・数値・真偽値を指定してください。",
            ));
        }
    }
    let id = Id::generate().map_err(|e| Problem::invalid("/id", e))?;
    let mut doc = template.clone();
    let meta = doc.meta_mut();
    let now = chrono::DateTime::<chrono::Utc>::from(SystemTime::now()).fixed_offset();
    meta.title = crate::normalize_string(title);
    meta.created_at = now;
    meta.updated_at = now;
    meta.created_by = Some(actor.into());
    meta.updated_by = Some(actor.into());
    let format = doc.format();
    match &mut doc {
        Document::Doc(d) => {
            if !data.tables.is_empty() {
                return Err(Problem::invalid(
                    "/data/tables",
                    "文書テンプレートには明細表がありません。",
                ));
            }
            d.header.id = id;
            fill_blocks(&mut d.blocks, &mut |name| scalar(&data.fields, name))?;
        }
        Document::Sheet(s) => {
            edit::check_json_source(source, template.clone())?;
            s.id = id;
            fill_book(s, data)?;
        }
        Document::Slides(_) => {
            return Err(Problem::unsupported(
                "テンプレートは .jmd または .jsheet です。",
            ));
        }
    }
    if let Some(issue) = validate(&doc).into_iter().find(|i| i.code != "non_nfc") {
        return Err(Problem::invalid(&issue.location, issue.message));
    }
    let bytes = match doc {
        Document::Doc(d) => edit::checked_jmd_save(d)?,
        book => edit::checked_json_save(None, book)?,
    };
    Ok(Generated { id, format, bytes })
}

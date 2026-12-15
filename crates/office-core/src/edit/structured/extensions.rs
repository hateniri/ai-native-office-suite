use super::problem::StructureError;
use crate::{Extra, Id, Sheet, SheetFile, json::escape_pointer};
use serde_json::Value;

fn entry(path: &str, key: &str) -> String {
    format!("{path}/{}", escape_pointer(key))
}

fn first_field(map: &Extra, path: &str) -> Result<(), StructureError> {
    match map.keys().next() {
        Some(key) => Err(StructureError::unknown(entry(path, key))),
        None => Ok(()),
    }
}

pub(super) fn layout(book: &SheetFile, index: usize) -> Result<(), StructureError> {
    first_field(&book.extra, "")?;
    for (i, n) in book.named_ranges.iter().enumerate() {
        let path = format!("/named_ranges/{i}");
        first_field(&n.extra, &path)?;
        if let Some(t) = &n.target {
            first_field(&t.extra, &format!("{path}/target"))?;
        }
    }
    let Sheet::Layout(l) = &book.sheets[index] else {
        unreachable!()
    };
    let path = format!("/sheets/{index}");
    first_field(&l.extra, &path)?;
    first_field(&l.grid.extra, &format!("{path}/grid"))?;
    for (field, styles) in [("merges", &l.merges), ("borders", &l.borders)] {
        for (i, s) in styles.iter().enumerate() {
            first_field(&s.extra, &format!("{path}/{field}/{i}"))?;
        }
    }
    if let Some(p) = &l.print {
        first_field(&p.extra, &format!("{path}/print"))?;
    }
    Ok(())
}

struct Needle<'a> {
    name: &'a str,
    id: String,
}
impl Needle<'_> {
    fn value(&self, value: &Value, path: &str) -> Result<(), StructureError> {
        match value {
            Value::String(s) if s == self.name || s == &self.id => {
                Err(StructureError::unknown(path.into()))
            }
            Value::Object(o) => self.fields(o, path),
            Value::Array(items) => {
                for (i, v) in items.iter().enumerate() {
                    self.value(v, &format!("{path}/{i}"))?;
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }
    fn cell(&self, value: &Value, path: &str) -> Result<(), StructureError> {
        let Some(items) = value.as_array() else {
            return if value.is_object() {
                self.value(value, path)
            } else {
                Ok(())
            };
        };
        for (i, item) in items.iter().enumerate() {
            let path = format!("{path}/{i}");
            if let Ok(inline) = crate::json::typed::<crate::Inline>(item)
                && matches!(inline.kind, crate::InlineKind::Known(_))
            {
                self.inline(&inline, &path)?;
            } else if let Ok(crate::Block::Known(block)) = crate::json::typed::<crate::Block>(item)
            {
                self.block(&block, &path)?;
            } else {
                self.value(item, &path)?;
            }
        }
        Ok(())
    }
    fn inline(&self, inline: &crate::Inline, path: &str) -> Result<(), StructureError> {
        self.fields(&inline.extra, path)?;
        if let crate::InlineKind::Known(crate::InlineValue::Link { content, .. }) = &inline.kind {
            for (i, child) in content.iter().enumerate() {
                self.inline(child, &format!("{path}/content/{i}"))?;
            }
        }
        Ok(())
    }
    fn block(&self, block: &crate::KnownBlock, path: &str) -> Result<(), StructureError> {
        self.fields(&block.extra, path)?;
        self.fields(&block.attrs, &format!("{path}/attrs"))?;
        for (i, v) in block.content.iter().enumerate() {
            self.inline(v, &format!("{path}/content/{i}"))?;
        }
        for (i, child) in block.children.iter().enumerate() {
            let path = format!("{path}/children/{i}");
            match child {
                crate::Block::Known(b) => self.block(b, &path)?,
                crate::Block::Unknown { raw } => self.fields(raw, &path)?,
            }
        }
        Ok(())
    }
    fn fields(&self, map: &Extra, path: &str) -> Result<(), StructureError> {
        for (k, v) in map {
            self.value(v, &entry(path, k))?;
        }
        Ok(())
    }
}

pub(super) fn table_column(
    book: &SheetFile,
    sheet: Id,
    id: Id,
    name: &str,
) -> Result<(), StructureError> {
    let n = Needle {
        name,
        id: id.to_string(),
    };
    n.fields(&book.extra, "")?;
    n.fields(&book.meta.extra, "/meta")?;
    if let Some(package) = &book.package {
        n.fields(&package.manifest_extra, "/manifest")?;
        for (member, fields) in &package.member_extra {
            n.fields(fields, &entry("/manifest/members", member))?;
        }
    }
    if let Some(themes) = &book.themes {
        n.fields(themes, "/themes")?;
    }
    if let Some(source) = &book.meta.source {
        n.fields(source, "/meta/source")?;
    }
    for (i, r) in book.named_ranges.iter().enumerate() {
        let path = format!("/named_ranges/{i}");
        n.fields(&r.extra, &path)?;
        if let Some(t) = &r.target {
            n.fields(&t.extra, &format!("{path}/target"))?;
        }
    }
    for (i, s) in book.sheets.iter().enumerate() {
        let p = format!("/sheets/{i}");
        match s {
            Sheet::Unknown { raw } => n.fields(raw, &p)?,
            Sheet::Layout(l) => {
                n.fields(&l.extra, &p)?;
                n.fields(&l.grid.extra, &format!("{p}/grid"))?;
                if let Some(page) = &l.grid.page {
                    n.fields(&page.extra, &format!("{p}/grid/page"))?;
                }
                if let Some(print) = &l.print {
                    n.fields(&print.extra, &format!("{p}/print"))?;
                }
                for (field, styles) in [("merges", &l.merges), ("borders", &l.borders)] {
                    for (i, s) in styles.iter().enumerate() {
                        n.fields(&s.extra, &format!("{p}/{field}/{i}"))?;
                    }
                }
                for (i, c) in l.cells.iter().enumerate() {
                    let path = format!("{p}/cells/{i}");
                    n.fields(&c.extra, &path)?;
                    if c.value.is_object() || c.value.is_array() {
                        n.cell(&c.value, &format!("{path}/value"))?;
                    }
                }
            }
            Sheet::Table(t) => {
                n.fields(&t.extra, &p)?;
                let keys: std::collections::HashSet<_> = t
                    .columns
                    .iter()
                    .filter(|c| c.allows_scalar_edit() || c.is_computed())
                    .map(|c| c.id.to_string())
                    .collect();
                for (i, c) in t.columns.iter().enumerate() {
                    if t.id != sheet || c.id != id {
                        n.fields(&c.extra, &format!("{p}/columns/{i}"))?;
                    }
                }
                for (i, r) in t.rows.iter().enumerate() {
                    let path = format!("{p}/rows/{i}");
                    n.fields(&r.extra, &path)?;
                    for (key, v) in &r.cells {
                        if t.id == sheet && key == &n.id {
                            continue;
                        }
                        let path = entry(&format!("{path}/cells"), key);
                        if keys.contains(key) {
                            n.cell(v, &path)?;
                        } else {
                            n.value(v, &path)?;
                        }
                    }
                }
            }
        }
    }
    Ok(())
}

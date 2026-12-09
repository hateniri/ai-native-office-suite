//! Save the original input rules and the document locations they checked.
//! Submission and resubmission never depend on the current pack registry.
use super::{
    Bindings, Error, Resolved, Result, Template, check_invoice,
    definitions::{Definitions, Field, Rule},
};
use crate::{
    Document, Extra, Sheet,
    operations::{CellText, block_text, cell_text, walk_blocks},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;

// These two controls are forbidden by the document codec, even when escaped.
const OPEN: char = '\u{1f}';
const CLOSE: char = '\u{1e}';

fn locations(doc: &Document) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    match doc {
        Document::Doc(d) => walk_blocks(&d.blocks, &mut |b| {
            if let Some(id) = b.id() {
                out.insert(format!("/blocks/{id}"), block_text(b));
            }
        }),
        Document::Sheet(s) => {
            for sheet in &s.sheets {
                if let Sheet::Layout(s) = sheet {
                    for c in &s.cells {
                        let value = match cell_text(&c.value) {
                            Some(CellText::Filled(s)) => s,
                            _ if c.value.is_number() || c.value.is_boolean() => c.value.to_string(),
                            _ => String::new(),
                        };
                        out.insert(format!("/sheets/{}/cells/{}", s.id, c.reference), value);
                    }
                }
            }
        }
        _ => (),
    }
    out
}
impl Template {
    pub fn submission_data(&self, resolved: &Resolved) -> Result<Value> {
        let marked = crate::forms::map_template_fields(&self.document, &mut |name| {
            Ok(json!(format!("{OPEN}{name}{CLOSE}")))
        })
        .map_err(|e| Error::at(&e.location, e.message))?;
        let mut slots = locations(&marked);
        slots.retain(|_, v| v.contains(OPEN));
        Ok(
            json!({"fields":self.definitions.fields,"rules":self.definitions.rules,"values":resolved.fields,"slots":slots}),
        )
    }
}

#[derive(Deserialize)]
struct Saved {
    fields: Vec<Field>,
    rules: Vec<Rule>,
    values: Extra,
    slots: BTreeMap<String, String>,
}
fn display(v: &Value) -> String {
    v.as_str()
        .map(str::to_owned)
        .unwrap_or_else(|| v.to_string())
}

impl Saved {
    fn read_location(
        &self,
        path: &str,
        pattern: &str,
        text: &str,
        inputs: &mut Extra,
    ) -> Result<()> {
        let invalid = || Error::at(path, "差込欄と固定文の境界を特定できません。");
        let mut parts = pattern.split(OPEN);
        let prefix = parts.next().unwrap();
        let fields = parts
            .map(|part| part.split_once(CLOSE).ok_or_else(invalid))
            .collect::<Result<Vec<_>>>()?;
        let blank_paragraph = path.starts_with("/blocks/")
            && prefix.is_empty()
            && fields.iter().all(|(name, literal)| {
                literal.is_empty() && self.values.get(*name).and_then(Value::as_str) == Some("")
            });
        let text = if blank_paragraph {
            text.strip_suffix(crate::forms::BLANK_PARAGRAPH)
                .or_else(|| text.strip_prefix(crate::forms::BLANK_PARAGRAPH))
                .unwrap_or(text)
        } else {
            text
        };
        let mut rest = text.strip_prefix(prefix).ok_or_else(invalid)?;
        for (i, &(name, following)) in fields.iter().enumerate() {
            let old = self.values.get(name).ok_or_else(invalid)?;
            let original = display(old);
            let captured = if let Some(tail) = rest
                .strip_prefix(&original)
                .and_then(|s| s.strip_prefix(following))
                && (i + 1 < fields.len() || tail.is_empty())
            {
                rest = tail;
                old.clone()
            } else {
                let (raw, tail) = if i + 1 == fields.len() {
                    (rest.strip_suffix(following).ok_or_else(invalid)?, "")
                } else if !following.is_empty() {
                    rest.split_once(following).ok_or_else(invalid)?
                } else {
                    // Adjacent fields have no textual separator. Preserve a known
                    // suffix if only the leading value changed.
                    let mut suffix = String::new();
                    for &(next, literal) in &fields[i + 1..] {
                        suffix.push_str(&display(self.values.get(next).ok_or_else(invalid)?));
                        suffix.push_str(literal);
                    }
                    let leading = rest.strip_suffix(&suffix).ok_or_else(invalid)?;
                    (leading, &rest[leading.len()..])
                };
                rest = tail;
                self.fields
                    .iter()
                    .find(|f| f.name == name)
                    .ok_or_else(invalid)?
                    .displayed(raw)
            };
            if inputs
                .insert(name.to_owned(), captured.clone())
                .is_some_and(|v| v != captured)
            {
                return Err(Error::at(
                    path,
                    format!("同じ差込欄「{name}」の値が一致しません。"),
                ));
            }
        }
        if !rest.is_empty() {
            return Err(invalid());
        }
        Ok(())
    }
}
pub fn validate_saved(doc: &Document, data: Value) -> Result<Resolved> {
    let saved: Saved = serde_json::from_value(data).map_err(|e| Error::at("/form", e))?;
    let contents = locations(doc);
    let mut inputs = Extra::new();
    for (path, pattern) in &saved.slots {
        let text = contents
            .get(path)
            .ok_or_else(|| Error::at(path, "生成時の差込欄がありません。"))?;
        saved.read_location(path, pattern, text, &mut inputs)?;
    }
    let definitions = Definitions {
        fields: saved.fields,
        rules: saved.rules,
        presets: Vec::new(),
    };
    let resolved = definitions.resolve(&json!({"fields":inputs}), &Bindings::default())?;
    if definitions.invoice() {
        check_invoice(doc)?;
    }
    Ok(resolved)
}

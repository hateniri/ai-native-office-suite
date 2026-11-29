use crate::Extra;
use serde_json::{Value, json};

/// A quoted value may contain spaces and backslash-escaped quotes.
pub(super) fn parse(input: &str) -> Option<Extra> {
    let mut result = Extra::new();
    let mut words = Vec::new();
    let mut token = String::new();
    let mut quote = None;
    let mut chars = input.chars();
    while let Some(c) = chars.next() {
        match quote {
            Some(q) if c == q => quote = None,
            Some(_) if c == '\\' => token.push(chars.next()?),
            Some(_) => token.push(c),
            None if matches!(c, '\'' | '"') => quote = Some(c),
            None if c.is_whitespace() => {
                if !token.is_empty() {
                    words.push(std::mem::take(&mut token));
                }
            }
            None => token.push(c),
        }
    }
    if quote.is_some() {
        return None;
    }
    if !token.is_empty() {
        words.push(token)
    }
    let mut classes = Vec::new();
    for word in words {
        if let Some(s) = word.strip_prefix('.').filter(|s| !s.is_empty()) {
            classes.push(s.to_owned());
        } else if let Some(s) = word.strip_prefix('#').filter(|s| !s.is_empty()) {
            result.insert("anchor".into(), json!(s));
        } else {
            let (k, v) = word.split_once('=')?;
            if k.is_empty() {
                return None;
            }
            result.insert(k.into(), json!(v));
        }
    }
    if !classes.is_empty() {
        result.insert("classes".into(), json!(classes));
    }
    Some(result)
}

pub(super) fn render(attrs: &Extra, skip: &[&str]) -> String {
    let mut fields = Vec::new();
    for (key, value) in attrs {
        if skip.contains(&key.as_str()) {
            continue;
        }
        match (key.as_str(), value) {
            ("classes", Value::Array(classes)) => fields.extend(
                classes
                    .iter()
                    .filter_map(Value::as_str)
                    .map(|s| format!(".{s}")),
            ),
            ("anchor", Value::String(s)) => fields.push(format!("#{s}")),
            (_, Value::String(s)) => {
                let value = if s.is_empty()
                    || s.chars()
                        .any(|c| c.is_whitespace() || matches!(c, '\'' | '"' | '\\'))
                {
                    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
                } else {
                    s.clone()
                };
                fields.push(format!("{key}={value}"));
            }
            _ => fields.push(format!("{key}={value}")),
        }
    }
    fields.join(" ")
}

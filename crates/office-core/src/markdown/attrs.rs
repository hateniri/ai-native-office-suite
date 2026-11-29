use crate::Extra;
use serde_json::{Value, json};

// Pandoc key=value attributes are strings. Store typed model values in one
// namespaced, quoted JSON object so old key=3 inputs remain strings.
const TYPED: &str = "x-office:attrs";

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
    let mut typed = Extra::new();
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
            if k == TYPED
                && let Ok(Value::Object(values)) = serde_json::from_str(v)
            {
                typed = values;
            } else {
                result.insert(k.into(), json!(v));
            }
        }
    }
    if !classes.is_empty() {
        result.insert("classes".into(), json!(classes));
    }
    result.extend(typed);
    Some(result)
}

fn plain(s: &str) -> bool {
    !s.is_empty()
        && !s
            .chars()
            .any(|c| c.is_whitespace() || matches!(c, '\'' | '"' | '\\' | '{' | '}'))
}

fn quoted(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

pub(super) fn render(attrs: &Extra, skip: &[&str]) -> String {
    let mut fields = Vec::new();
    let mut typed = Extra::new();
    for (key, value) in attrs {
        if skip.contains(&key.as_str()) {
            continue;
        }
        match (key.as_str(), value) {
            ("classes", Value::Array(classes))
                if !classes.is_empty() && classes.iter().all(|v| v.as_str().is_some_and(plain)) =>
            {
                fields.extend(
                    classes
                        .iter()
                        .filter_map(Value::as_str)
                        .map(|s| format!(".{s}")),
                )
            }
            ("anchor", Value::String(s)) if plain(s) => fields.push(format!("#{s}")),
            (k, Value::String(s))
                if k != TYPED
                    && plain(k)
                    && !k.contains('=')
                    && !k.starts_with(['.', '#'])
                    && !s.contains(['\n', '\r']) =>
            {
                fields.push(format!(
                    "{k}={}",
                    if plain(s) { s.clone() } else { quoted(s) }
                ));
            }
            _ => {
                typed.insert(key.clone(), value.clone());
            }
        }
    }
    if !typed.is_empty() {
        fields.push(format!(
            "{TYPED}={}",
            quoted(&Value::Object(typed).to_string())
        ));
    }
    fields.join(" ")
}

//! Deterministic readers and writers for JMD, JSheet and JSlide.
mod error;
mod json;
pub mod model;
mod package;
mod validation;

pub use error::{Issue, LoadError, SaveError};
pub use model::*;
use serde_json::Value;
use sha2::{Digest, Sha256};
use unicode_normalization::{UnicodeNormalization, is_nfc};
pub use validation::validate;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SaveMode {
    SingleText,
    Package,
}

/// Detect the container and format from the bytes, independently of the filename.
pub fn load(bytes: &[u8]) -> Result<Document, LoadError> {
    if bytes.starts_with(b"PK\x03\x04") {
        package::read(bytes)
    } else {
        load_text(bytes)
    }
}

fn forbidden(c: char) -> bool {
    c < ' ' && !matches!(c, '\n' | '\t')
}

fn normalize_string(s: &str) -> String {
    s.replace("\r\n", "\n").nfc().collect()
}

/// Normalize decoded JSON as well as its source (JSON escapes can encode decomposed text).
fn normalize_value(
    value: &mut Value,
    path: &str,
    text: &str,
    changed: &mut bool,
) -> Result<(), LoadError> {
    match value {
        Value::String(s) => {
            let n = normalize_string(s);
            if n.chars().any(forbidden) {
                return Err(json::error(text, path, "forbidden control character"));
            }
            if !is_nfc(s) {
                *changed = true
            }
            *s = n;
        }
        Value::Array(items) => {
            for (i, item) in items.iter_mut().enumerate() {
                normalize_value(item, &format!("{path}/{i}"), text, changed)?;
            }
        }
        Value::Object(map) => {
            for (key, mut item) in std::mem::take(map) {
                let pointer = format!("{path}/{}", key.replace('~', "~0").replace('/', "~1"));
                let normalized = normalize_string(&key);
                if normalized.chars().any(forbidden) {
                    return Err(json::error(
                        text,
                        &pointer,
                        "forbidden control character in key",
                    ));
                }
                if !is_nfc(&key) {
                    *changed = true
                }
                normalize_value(&mut item, &pointer, text, changed)?;
                if map.insert(normalized, item).is_some() {
                    return Err(json::error(
                        text,
                        &pointer,
                        "keys coincide after normalization",
                    ));
                }
            }
        }
        _ => {}
    }
    Ok(())
}

fn load_text(bytes: &[u8]) -> Result<Document, LoadError> {
    let text = std::str::from_utf8(bytes).map_err(|e| {
        let prefix = std::str::from_utf8(&bytes[..e.valid_up_to()]).expect("valid UTF-8 prefix");
        LoadError::at(prefix, prefix.len(), "/", e)
    })?;
    if text.starts_with('\u{feff}') {
        return Err(LoadError::new(1, 1, "/", "UTF-8 BOM is forbidden"));
    }
    let text = text.replace("\r\n", "\n");
    if let Some((i, _)) = text.char_indices().find(|(_, c)| forbidden(*c)) {
        return Err(LoadError::at(&text, i, "/", "forbidden control character"));
    }
    let mut changed = !is_nfc(&text);
    let mut doc = if text.starts_with("---\n") {
        return Err(LoadError::new(1, 1, "/", "JMD reader is pending"));
    } else {
        let mut value = json::parse(&text)?;
        normalize_value(&mut value, "", &text, &mut changed)?;
        json::decode(&text, value)?
    };
    if changed {
        doc.warnings_mut()
            .push(Issue::new("non_nfc", "/", "text normalized to Unicode NFC"))
    }
    Ok(doc)
}

/// Produce UTF-8/NFC text, with LF line endings and exactly one final newline.
pub fn save(doc: &Document, mode: SaveMode) -> Result<Vec<u8>, SaveError> {
    if mode == SaveMode::Package {
        return Err(SaveError(
            "package writing is unavailable in batch 1".into(),
        ));
    }
    let text = match doc {
        Document::Doc(_) => return Err(SaveError("JMD writer is pending".into())),
        Document::Sheet(s) => {
            serde_json::to_string_pretty(s).map_err(|e| SaveError(e.to_string()))?
        }
        Document::Slides(s) => {
            serde_json::to_string_pretty(s).map_err(|e| SaveError(e.to_string()))?
        }
    };
    let normalized = normalize_string(&text);
    if normalized.chars().any(forbidden) {
        return Err(SaveError("forbidden control character".into()));
    }
    let mut bytes = normalized.trim_end_matches('\n').as_bytes().to_vec();
    bytes.push(b'\n');
    Ok(bytes)
}

/// SHA-256 over exactly the bytes returned by SingleText.
pub fn content_hash(doc: &Document) -> Result<[u8; 32], SaveError> {
    Ok(Sha256::digest(save(doc, SaveMode::SingleText)?).into())
}

/// Both supported majors currently share the batch-1 structure.
pub fn migrate(mut doc: Document, from_version: &str) -> Result<Document, LoadError> {
    let from: Version = from_version
        .parse()
        .map_err(|e| LoadError::new(1, 1, "/format_version", e))?;
    if &from != doc.version() {
        return Err(LoadError::new(
            1,
            1,
            "/format_version",
            "source version differs from document",
        ));
    }
    let current = CURRENT_VERSION.parse().expect("valid current version");
    match &mut doc {
        Document::Doc(d) => d.header.format_version = current,
        Document::Sheet(s) => s.format_version = current,
        Document::Slides(s) => s.format_version = current,
    }
    Ok(doc)
}

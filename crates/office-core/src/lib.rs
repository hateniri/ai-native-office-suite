//! Deterministic readers and writers for JMD, JSheet and JSlide.
pub mod auth;
mod edit;
mod error;
pub mod fonts;
pub mod forms;
mod json;
mod markdown;
mod migration;
pub mod model;
pub mod operations;
pub mod pack;
mod package;
mod resource_limits;
pub mod snapshot;
#[cfg(all(feature = "stress-hooks", debug_assertions))]
pub mod stress_hooks;
mod validation;

pub use edit::{
    CellEdit, CellPatch, CellTarget, CellValue, CommonEdit, FileEdit, LayoutUndo, Referrer,
    SheetAxis, SheetEditError, SheetOperation, SheetOperationEdit, SheetSplice, SlideField,
    SlideTextEdit, StructureError, TextEdit, TextPart, edit_file, edit_file_grouped,
    edit_file_with_inverse, edit_jmd_text,
};
pub use error::{Issue, IssueTarget, LoadError, SaveError};
pub use migration::migrate;
pub use model::*;
use serde_json::Value;
use sha2::{Digest, Sha256};
use unicode_normalization::{UnicodeNormalization, is_nfc};
pub use validation::validate;

/// Render a selected part of a JMD document using the canonical Markdown writer.
pub fn markdown_body(blocks: &[Block]) -> Result<String, SaveError> {
    markdown::body(blocks)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SaveMode {
    SingleText,
    Package,
}

/// Detect the container and format from the bytes, independently of the filename.
pub fn load(bytes: &[u8]) -> Result<Document, LoadError> {
    if package::is_package(bytes) {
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
fn normalize_value(value: &mut Value, path: &str, changed: &mut bool) -> Result<(), Issue> {
    match value {
        Value::String(s) => {
            let n = normalize_string(s);
            if n.chars().any(forbidden) {
                return Err(Issue::new(
                    "control_character",
                    path,
                    "forbidden control character",
                ));
            }
            if !is_nfc(s) {
                *changed = true
            }
            *s = n;
        }
        Value::Array(items) => {
            for (i, item) in items.iter_mut().enumerate() {
                normalize_value(item, &format!("{path}/{i}"), changed)?;
            }
        }
        Value::Object(map) => {
            for (key, mut item) in std::mem::take(map) {
                let pointer = format!("{path}/{}", key.replace('~', "~0").replace('/', "~1"));
                let normalized = normalize_string(&key);
                if normalized.chars().any(forbidden) {
                    return Err(Issue::new(
                        "invalid_key",
                        &pointer,
                        "forbidden control character in key",
                    ));
                }
                if !is_nfc(&key) {
                    *changed = true
                }
                normalize_value(&mut item, &pointer, changed)?;
                if map.insert(normalized, item).is_some() {
                    return Err(Issue::new(
                        "invalid_key",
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

// Normalize the *decoded* fields of a model supplied by an editor. Restore
// the typed representation before writing so schema-defined key order is retained.
fn normalized_model<T: serde::Serialize + serde::de::DeserializeOwned>(
    model: &T,
) -> Result<T, SaveError> {
    let mut value = serde_json::to_value(model).map_err(|e| SaveError(e.to_string()))?;
    normalize_value(&mut value, "", &mut false)
        .map_err(|e| SaveError(format!("{}: {}", e.location, e.message)))?;
    if let Err((path, message)) = json::check_structure(&value) {
        return Err(SaveError(format!("{path}: {message}")));
    }
    json::typed(&value).map_err(|e| SaveError(e.to_string()))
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
        markdown::decode(&text, &mut changed)?
    } else {
        let mut value = json::parse(&text)?;
        normalize_value(&mut value, "", &mut changed)
            .map_err(|e| json::error(&text, &e.location, e.message))?;
        let mut doc = json::decode(&text, value)?;
        if let Document::Sheet(book) = &mut doc {
            book.read_width_spellings(&text)
                .map_err(|e| json::error(&text, "/sheets", e))?;
        }
        doc
    };
    if changed {
        doc.warnings_mut()
            .push(Issue::new("non_nfc", "/", "text normalized to Unicode NFC"))
    }
    Ok(doc)
}

/// Write the canonical main file, optionally accompanied by its Package sidecars.
pub fn save(doc: &Document, mode: SaveMode) -> Result<Vec<u8>, SaveError> {
    let main = save_text(doc)?;
    match mode {
        SaveMode::SingleText => Ok(main),
        SaveMode::Package => package::write(
            doc.format(),
            &main,
            doc.package().unwrap_or(&Default::default()),
        ),
    }
}

/// Produce UTF-8/NFC text, with LF line endings and exactly one final newline.
fn save_text(doc: &Document) -> Result<Vec<u8>, SaveError> {
    let text = match doc {
        Document::Doc(d) => markdown::encode(d)?,
        Document::Sheet(s) => {
            let mut book = normalized_model(s)?;
            book.copy_width_spellings(s);
            book.prepare_cells_for_save();
            serde_json::to_string_pretty(&book).map_err(|e| SaveError(e.to_string()))?
        }
        Document::Slides(s) => serde_json::to_string_pretty(&normalized_model(s)?)
            .map_err(|e| SaveError(e.to_string()))?,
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

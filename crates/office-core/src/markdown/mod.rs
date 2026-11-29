mod attrs;
mod parse;
mod render;

use crate::{Block, DocFile, DocHeader, Document, Format, Id, LoadError, SaveError};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use ulid::Ulid;
use unicode_normalization::UnicodeNormalization;

#[derive(Serialize, Deserialize)]
struct FrontMatter {
    #[serde(flatten)]
    header: DocHeader,
    // CommonMark has no attribute line for e.g. each cell of a pipe table.
    #[serde(
        rename = "x-office:block_ids",
        default,
        skip_serializing_if = "Vec::is_empty"
    )]
    block_ids: Vec<Id>,
}

pub(crate) fn decode(text: &str, changed: &mut bool) -> Result<Document, LoadError> {
    let tail = &text[4..];
    let mut end = 0;
    let mut closing = None;
    for line in tail.split_inclusive('\n') {
        if line.trim_end_matches('\n') == "---" {
            closing = Some(end + line.len());
            break;
        }
        end += line.len();
    }
    let body_start =
        closing.ok_or_else(|| LoadError::new(1, 1, "/", "unclosed YAML front matter"))?;
    let yaml = &tail[..end];
    let mut value: Value = serde_yaml_ng::from_str(yaml).map_err(|e| {
        let location = e.location();
        LoadError::new(
            location.as_ref().map_or(2, |p| p.line() + 1),
            location.as_ref().map_or(1, |p| p.column()),
            "/front_matter",
            e,
        )
    })?;
    crate::normalize_value(&mut value, "", yaml, changed)?;
    let position = |field: &str, msg: String| {
        let line = yaml
            .lines()
            .position(|l| l.split_once(':').is_some_and(|(k, _)| k == field))
            .map_or(2, |i| i + 2);
        LoadError::new(line, 1, format!("/{field}"), msg)
    };
    if value["format"] != "jmd" {
        return Err(position(
            "format",
            "expected jmd in YAML front matter".into(),
        ));
    }
    for key in [
        "title",
        "language",
        "created_at",
        "updated_at",
        "id",
        "format_version",
    ] {
        if !value[key].as_str().is_some_and(|s| !s.is_empty()) {
            return Err(position(key, "a nonempty string is required".into()));
        }
    }
    value["format_version"]
        .as_str()
        .unwrap()
        .parse::<crate::Version>()
        .map_err(|e| position("format_version", e.into()))?;
    value["id"]
        .as_str()
        .unwrap()
        .parse::<Id>()
        .map_err(|e| position("id", e.into()))?;
    for key in ["created_at", "updated_at"] {
        chrono::DateTime::parse_from_rfc3339(value[key].as_str().unwrap())
            .map_err(|e| position(key, e.to_string()))?;
    }
    let wire: FrontMatter =
        serde_json::from_value(value).map_err(|e| position("front_matter", e.to_string()))?;
    let body: String = tail[body_start..].nfc().collect();
    let mut blocks = parse::body(&body);
    let mut ordinal = 0;
    assign_ids(&mut blocks, wire.header.id, &wire.block_ids, &mut ordinal);
    Ok(Document::Doc(DocFile {
        header: wire.header,
        blocks,
        warnings: Vec::new(),
    }))
}

fn assign_ids(blocks: &mut [Block], document: Id, saved: &[Id], ordinal: &mut usize) {
    for block in blocks {
        let id = saved.get(*ordinal).copied().unwrap_or_else(|| {
            // Unsaved hand-written Markdown must have the same hash on independent loads.
            let mut hash = Sha256::new();
            hash.update(document.0.to_bytes());
            hash.update((*ordinal as u64).to_be_bytes());
            let digest = hash.finalize();
            let mut bytes = document.0.to_bytes();
            bytes[6..].copy_from_slice(&digest[..10]);
            Id(Ulid::from_bytes(bytes))
        });
        *ordinal += 1;
        match block {
            Block::Known(b) => {
                b.id = b
                    .attrs
                    .get("anchor")
                    .and_then(Value::as_str)
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(id);
                assign_ids(&mut b.children, document, saved, ordinal);
            }
            Block::Unknown { raw } => {
                raw.insert("id".into(), Value::String(id.to_string()));
            }
        }
    }
}

pub(crate) fn encode(doc: &DocFile) -> Result<String, SaveError> {
    fn collect(blocks: &[Block], ids: &mut Vec<Id>) -> Result<(), SaveError> {
        for b in blocks {
            ids.push(
                b.id()
                    .ok_or_else(|| SaveError("block has no valid ULID".into()))?,
            );
            collect(b.children(), ids)?;
        }
        Ok(())
    }
    if doc.header.format != Format::Jmd {
        return Err(SaveError("JMD header has a different format".into()));
    }
    let mut block_ids = Vec::new();
    collect(&doc.blocks, &mut block_ids)?;
    let yaml = serde_yaml_ng::to_string(&FrontMatter {
        header: doc.header.clone(),
        block_ids,
    })
    .map_err(|e| SaveError(e.to_string()))?;
    let body = render::blocks(&doc.blocks)?;
    Ok(format!("---\n{yaml}---\n\n{body}"))
}

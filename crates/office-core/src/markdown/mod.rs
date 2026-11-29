mod attrs;
mod parse;
mod render;

use crate::{Block, DocFile, DocHeader, Document, Format, Id, LoadError, SaveError};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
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
    let position = |path: &str, msg: String| {
        // Top-level front matter keys are also the useful anchor for nested values.
        let field = path.trim_start_matches('/').split('/').next().unwrap_or("");
        let line = yaml
            .lines()
            .position(|l| {
                l.strip_prefix(field)
                    .is_some_and(|rest| rest.starts_with(':'))
            })
            .map_or(2, |i| i + 2);
        LoadError::new(line, 1, path, msg)
    };
    crate::normalize_value(&mut value, "", changed)
        .map_err(|e| position(&e.location, e.message))?;
    if value["format"] != "jmd" {
        return Err(position(
            "/format",
            "expected jmd in YAML front matter".into(),
        ));
    }
    crate::json::check_structure(&value).map_err(|(path, msg)| position(&path, msg))?;
    serde_json::from_value::<crate::Version>(value["format_version"].clone())
        .map_err(|e| position("/format_version", e.to_string()))?;
    let wire: FrontMatter = crate::json::typed(&value).map_err(|e| position("/", e.to_string()))?;
    let body: String = tail[body_start..].nfc().collect();
    let mut blocks = parse::body(&body);
    assign_ids(&mut blocks, wire.header.id, &wire.block_ids);
    Ok(Document::Doc(DocFile {
        header: wire.header,
        blocks,
        warnings: Vec::new(),
    }))
}

fn explicit_id(b: &Block) -> Option<Id> {
    let Block::Known(b) = b else { return None };
    ["x-office:id", "anchor"]
        .iter()
        .find_map(|k| b.attrs.get(*k)?.as_str()?.parse().ok())
}

struct ImportedIds {
    document: Id,
    next: u64,
    reserved: HashSet<Id>,
}

impl ImportedIds {
    fn fresh(&mut self) -> Id {
        loop {
            let mut hash = Sha256::new();
            hash.update(self.document.0.to_bytes());
            hash.update(self.next.to_be_bytes());
            self.next += 1;
            let mut bytes = self.document.0.to_bytes();
            bytes[6..].copy_from_slice(&hash.finalize()[..10]);
            let id = Id(Ulid::from_bytes(bytes));
            if self.reserved.insert(id) {
                return id;
            }
        }
    }
    fn assign(&mut self, b: &mut Block, saved: &[Id], cursor: &mut usize) {
        let id = explicit_id(b)
            .or_else(|| saved.get(*cursor).copied())
            .unwrap_or_else(|| self.fresh());
        *cursor += 1;
        match b {
            Block::Known(b) => {
                b.id = id;
                if b.attrs
                    .get("x-office:id")
                    .and_then(Value::as_str)
                    .is_some_and(|s| s.parse::<Id>().is_ok())
                {
                    b.attrs.remove("x-office:id");
                }
                if b.attrs
                    .get("anchor")
                    .and_then(Value::as_str)
                    .is_some_and(|s| s.parse::<Id>().is_ok())
                {
                    b.attrs.remove("anchor");
                }
                for child in &mut b.children {
                    self.assign(child, saved, cursor)
                }
            }
            Block::Unknown { raw } => {
                raw.insert("id".into(), Value::String(id.to_string()));
            }
        }
    }
}

fn assign_ids(blocks: &mut [Block], document: Id, saved: &[Id]) {
    fn reserve(blocks: &[Block], ids: &mut HashSet<Id>) {
        for b in blocks {
            if let Some(id) = explicit_id(b) {
                ids.insert(id);
            }
            reserve(b.children(), ids);
        }
    }
    let mut ids = ImportedIds {
        document,
        next: 0,
        reserved: saved.iter().copied().collect(),
    };
    ids.reserved.insert(document);
    reserve(blocks, &mut ids.reserved);
    let positions: HashMap<_, _> = saved.iter().enumerate().map(|(i, &id)| (id, i)).collect();
    let anchored = blocks
        .iter()
        .filter_map(explicit_id)
        .any(|id| positions.contains_key(&id));
    let mut cursor = 0;
    for block in blocks {
        // A top-level anchor travels with text edited outside the core. Its own
        // preorder slice identifies nested cells/items even after moving a section.
        if let Some(position) = explicit_id(block).and_then(|id| positions.get(&id)) {
            cursor = *position;
        } else if anchored && matches!(block, Block::Known(_)) {
            ids.assign(block, &[], &mut 0);
            continue;
        }
        ids.assign(block, saved, &mut cursor);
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
    let front = crate::normalized_model(&FrontMatter {
        header: doc.header.clone(),
        block_ids,
    })?;
    let yaml = serde_yaml_ng::to_string(&front).map_err(|e| SaveError(e.to_string()))?;
    let body = render::document(&doc.blocks)?;
    Ok(format!("---\n{yaml}---\n\n{body}"))
}

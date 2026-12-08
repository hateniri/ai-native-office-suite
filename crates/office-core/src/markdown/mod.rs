mod attrs;
mod parse;
mod render;
mod yaml;

pub(crate) fn body(blocks: &[crate::Block]) -> Result<String, crate::SaveError> {
    render::document(blocks)
}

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
    let position = |path: &str, message: String| yaml::error(yaml, path, message);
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
    let wire: FrontMatter =
        crate::json::typed_at(&value).map_err(|(path, msg)| position(&path, msg))?;
    let body: String = tail[body_start..].nfc().collect();
    let mut blocks = parse::body(&body).map_err(|mut error| {
        error.line += 1 + tail[..body_start].lines().count();
        error
    })?;
    assign_ids(&mut blocks, wire.header.id, &wire.block_ids);
    Ok(Document::Doc(DocFile {
        header: wire.header,
        blocks,
        warnings: Vec::new(),
        package: None,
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
    anchors: HashSet<Id>,
    used: HashSet<Id>,
}

impl ImportedIds {
    // Imported text has no creation timestamp for its new nodes. Reuse the
    // document timestamp for a reproducible import; editors use Id::generate().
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
    fn assign(&mut self, b: &mut Block, saved: &mut std::slice::Iter<'_, Id>) {
        let candidate = match explicit_id(b) {
            Some(anchor) => Some(anchor),
            None => saved
                .by_ref()
                .copied()
                .find(|id| !self.anchors.contains(id) && !self.used.contains(id)),
        };
        let id = candidate
            .filter(|id| !self.used.contains(id))
            .unwrap_or_else(|| self.fresh());
        self.used.insert(id);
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
                    self.assign(child, saved)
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
    let mut anchors = HashSet::new();
    reserve(blocks, &mut anchors);
    let mut reserved = anchors.clone();
    reserved.extend(saved);
    reserved.insert(document);
    let mut ids = ImportedIds {
        document,
        next: 0,
        reserved,
        anchors,
        used: HashSet::from([document]),
    };
    let positions: HashMap<_, _> = saved.iter().enumerate().map(|(i, &id)| (id, i)).collect();
    let mut boundaries: Vec<_> = blocks
        .iter()
        .filter_map(explicit_id)
        .filter_map(|id| positions.get(&id).copied())
        .collect();
    boundaries.sort_unstable();
    boundaries.dedup();
    let anchored = !boundaries.is_empty();
    boundaries.push(saved.len());
    let mut pool = saved[..boundaries[0]].iter();
    let mut blocks = blocks.iter_mut().peekable();
    while let Some(block) = blocks.next() {
        if let Some(anchor) = explicit_id(block) {
            pool = match positions.get(&anchor) {
                Some(&start) if !ids.used.contains(&anchor) => {
                    let end = boundaries[boundaries.partition_point(|&b| b <= start)];
                    saved[start + 1..end].iter()
                }
                _ => [].iter(),
            };
            ids.assign(block, &mut pool);
        } else if matches!(block, Block::Known(_)) {
            if anchored {
                ids.assign(block, &mut [].iter())
            } else {
                ids.assign(block, &mut pool)
            }
        } else {
            // Opaque siblings have no written anchor. Align them at the end of
            // the old slice, so inserting a comment before one keeps its ID.
            let mut run = vec![block];
            while blocks
                .peek()
                .is_some_and(|b| matches!(b, Block::Unknown { .. }))
            {
                run.push(blocks.next().unwrap());
            }
            let new_count = run.len().saturating_sub(pool.len());
            for (i, b) in run.into_iter().enumerate() {
                if i < new_count {
                    ids.assign(b, &mut [].iter())
                } else {
                    ids.assign(b, &mut pool)
                }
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
    let front = crate::normalized_model(&FrontMatter {
        header: doc.header.clone(),
        block_ids,
    })?;
    let yaml = yaml::encode(&front)?;
    let body = render::document(&doc.blocks)?;
    Ok(format!("---\n{yaml}---\n\n{body}"))
}

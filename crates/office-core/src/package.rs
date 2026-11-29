use crate::{Document, Extra, Format, LoadError, Version};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeSet,
    io::{Cursor, Read},
};
use zip::ZipArchive;

#[derive(Deserialize)]
struct Manifest {
    format: Format,
    format_version: Version,
    #[serde(alias = "main_file")]
    main: String,
    files: Vec<Member>,
    #[serde(flatten)]
    _extra: Extra,
}

#[derive(Deserialize)]
struct Member {
    path: String,
    sha256: String,
    #[serde(flatten)]
    _extra: Extra,
}

pub(crate) fn read(bytes: &[u8]) -> Result<Document, LoadError> {
    let at = |path: &str, msg: String| LoadError::new(1, 1, path, msg);
    let mut zip = ZipArchive::new(Cursor::new(bytes)).map_err(|e| at("ZIP", e.to_string()))?;
    let manifest: Manifest = {
        let file = zip
            .by_name("manifest.json")
            .map_err(|e| at("manifest.json", e.to_string()))?;
        serde_json::from_reader(file)
            .map_err(|e| LoadError::new(e.line(), e.column(), "manifest.json", e))?
    };
    let main = &manifest.main;
    if main != manifest.format.main_file() {
        return Err(at(
            "manifest.json/main",
            format!("expected {}", manifest.format.main_file()),
        ));
    }
    let mut remaining: BTreeSet<_> = zip
        .file_names()
        .filter(|n| *n != "manifest.json" && !n.ends_with('/'))
        .map(str::to_owned)
        .collect();
    if !remaining.contains(main) {
        return Err(at(main, "main file is missing".into()));
    }
    let mut main_bytes = Vec::new();
    for member in &manifest.files {
        let path = &member.path;
        if !remaining.remove(path)
            || !(path == main || path.starts_with("assets/") || path.starts_with("meta/"))
            || path
                .split('/')
                .any(|s| matches!(s, "" | "." | "..") || s.contains('\\'))
        {
            return Err(at(
                path,
                "unexpected, missing or duplicate manifest entry".into(),
            ));
        }
        let mut file = zip.by_name(path).map_err(|e| at(path, e.to_string()))?;
        let mut hash = Sha256::new();
        if path == main {
            file.read_to_end(&mut main_bytes)
                .map_err(|e| at(path, e.to_string()))?;
            hash.update(&main_bytes);
        } else {
            std::io::copy(&mut file, &mut hash).map_err(|e| at(path, e.to_string()))?;
        }
        if !format!("{:x}", hash.finalize()).eq_ignore_ascii_case(&member.sha256) {
            return Err(at(path, "SHA-256 differs from manifest".into()));
        }
    }
    if let Some(path) = remaining.first() {
        return Err(at(path, "file missing from manifest".into()));
    }
    let doc = crate::load_text(&main_bytes).map_err(|mut e| {
        e.location = format!("{}{}", main, e.location);
        e
    })?;
    if doc.format() != manifest.format || doc.version() != &manifest.format_version {
        return Err(at(main, "format or version differs from manifest".into()));
    }
    Ok(doc)
}

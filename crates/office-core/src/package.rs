use crate::{Document, Extra, Format, Id, LoadError, Version};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeSet,
    io::{Cursor, Read, Write},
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

struct Limits {
    manifest: u64,
    main: u64,
    total: u64,
}

const DEFAULT_LIMITS: Limits = Limits {
    manifest: 1024 * 1024,
    main: 64 * 1024 * 1024,
    total: 256 * 1024 * 1024,
};

pub(crate) fn read(bytes: &[u8]) -> Result<Document, LoadError> {
    read_with_limits(bytes, DEFAULT_LIMITS)
}

fn at(path: &str, message: impl std::fmt::Display) -> LoadError {
    LoadError::new(1, 1, path, message)
}

// zip 4 indexes the central directory by name and silently coalesces duplicates.
// Compare its index with the number of actual central records. These three
// 16-bit lengths (name, extra, comment) also delimit ZIP64 central records.
fn check_directory(mut directory: &[u8], unique: usize) -> Result<(), LoadError> {
    let mut records = 0;
    while directory.starts_with(b"PK\x01\x02") {
        let fields = directory
            .get(28..34)
            .ok_or_else(|| at("ZIP", "truncated central header"))?;
        let size = 46
            + fields
                .as_chunks::<2>()
                .0
                .iter()
                .map(|&v| usize::from(u16::from_le_bytes(v)))
                .sum::<usize>();
        directory = directory
            .get(size..)
            .ok_or_else(|| at("ZIP", "truncated central record"))?;
        records += 1;
    }
    if records != unique {
        return Err(at(
            "ZIP",
            "duplicate ZIP member name or inconsistent directory",
        ));
    }
    Ok(())
}

fn permitted_member(path: &str, main: &str) -> bool {
    if path.split('/').any(|part| {
        matches!(part, "" | "." | "..") || part.contains('\\') || part.chars().any(char::is_control)
    }) {
        return false;
    }
    if let Some(asset) = path.strip_prefix("assets/") {
        return asset.split_once('.').is_some_and(|(id, ext)| {
            id.parse::<Id>().is_ok() && !ext.contains('/') && ext.split('.').all(|s| !s.is_empty())
        });
    }
    path == main || path.starts_with("meta/")
}

/// Enforce the limit on both the declared length and the bytes actually read.
fn copy_member(
    zip: &mut ZipArchive<Cursor<&[u8]>>,
    path: &str,
    limit: u64,
    dest: &mut impl Write,
) -> Result<u64, LoadError> {
    let file = zip.by_name(path).map_err(|e| at(path, e))?;
    let too_large = || {
        at(
            path,
            format!("uncompressed data exceeds the {limit}-byte limit"),
        )
    };
    if file.size() > limit {
        return Err(too_large());
    }
    let n = std::io::copy(&mut file.take(limit + 1), dest).map_err(|e| at(path, e))?;
    if n > limit { Err(too_large()) } else { Ok(n) }
}

fn read_with_limits(bytes: &[u8], limits: Limits) -> Result<Document, LoadError> {
    let mut zip = ZipArchive::new(Cursor::new(bytes)).map_err(|e| at("ZIP", e))?;
    let start = usize::try_from(zip.central_directory_start())
        .ok()
        .and_then(|i| bytes.get(i..))
        .ok_or_else(|| at("ZIP", "invalid central directory offset"))?;
    check_directory(start, zip.len())?;
    let mut manifest_bytes = Vec::new();
    let used = copy_member(
        &mut zip,
        "manifest.json",
        limits.manifest.min(limits.total),
        &mut manifest_bytes,
    )?;
    let mut budget = limits.total - used;
    let text = std::str::from_utf8(&manifest_bytes).map_err(|e| at("manifest.json", e))?;
    let manifest: Manifest = crate::json::parse(text)
        .and_then(|v| {
            crate::json::typed_at(&v)
                .map_err(|(path, message)| crate::json::error(text, &path, message))
        })
        .map_err(|mut e| {
            e.location = format!("manifest.json{}", e.location);
            e
        })?;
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
        return Err(at(main, "main file is missing"));
    }
    let mut main_bytes = Vec::new();
    for member in &manifest.files {
        let path = &member.path;
        if !permitted_member(path, main) || !remaining.remove(path) {
            return Err(at(path, "unexpected, missing or duplicate manifest entry"));
        }
        let mut hash = Sha256::new();
        let used = if path == main {
            let used = copy_member(&mut zip, path, limits.main.min(budget), &mut main_bytes)?;
            hash.update(&main_bytes);
            used
        } else {
            copy_member(&mut zip, path, budget, &mut hash)?
        };
        budget -= used;
        if !format!("{:x}", hash.finalize()).eq_ignore_ascii_case(&member.sha256) {
            return Err(at(path, "SHA-256 differs from manifest"));
        }
    }
    if let Some(path) = remaining.first() {
        return Err(at(path, "file missing from manifest"));
    }
    let doc = crate::load_text(&main_bytes).map_err(|mut e| {
        e.location = format!("{}{}", main, e.location);
        e
    })?;
    if doc.format() != manifest.format || doc.version() != &manifest.format_version {
        return Err(at(main, "format or version differs from manifest"));
    }
    Ok(doc)
}

#[cfg(test)]
mod tests {
    use super::*;
    use zip::{ZipWriter, write::SimpleFileOptions};

    #[test]
    fn member_names_require_package_relative_paths_and_asset_ids() {
        let main = "sheet.jsheet";
        for allowed in [
            main,
            "meta/source/info",
            "assets/01J9Z3K7Q8M2N4P6R8T0V2X4Z0.png",
        ] {
            assert!(permitted_member(allowed, main));
        }
        for invalid in [
            "meta/../note.txt",
            "meta/./x",
            "meta//x",
            "meta/a\\b",
            "assets/name.png",
            "assets/01J9Z3K7Q8M2N4P6R8T0V2X4Z0.",
            "assets/subdir/image.png",
        ] {
            assert!(!permitted_member(invalid, main), "{invalid}");
        }
    }

    #[test]
    fn manifest_main_and_aggregate_limits_are_enforced() {
        let doc = include_bytes!("../../../tests/fixtures/invoice.jsheet");
        let main = "sheet.jsheet";
        let manifest =
            serde_json::json!({"format":"jsheet","format_version":"1.0","main":main,"files":[
                {"path":main,"sha256":format!("{:x}", Sha256::digest(doc))},
                {"path":"meta/note","sha256":format!("{:x}", Sha256::digest(b"note"))}
            ]})
            .to_string();
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        for (name, bytes) in [
            ("manifest.json", manifest.as_bytes()),
            (main, doc.as_slice()),
            ("meta/note", b"note"),
        ] {
            zip.start_file(name, SimpleFileOptions::default()).unwrap();
            zip.write_all(bytes).unwrap();
        }
        let bytes = zip.finish().unwrap().into_inner();
        let m = manifest.len() as u64;
        let d = doc.len() as u64;
        for (manifest, main_limit, total, path) in [
            (m - 1, d, m + d + 4, "manifest.json"),
            (m, d - 1, m + d + 4, main),
            (m, d, m + d + 3, "meta/note"),
        ] {
            let err = read_with_limits(
                &bytes,
                Limits {
                    manifest,
                    main: main_limit,
                    total,
                },
            )
            .unwrap_err();
            assert_eq!(err.location, path);
            assert!(err.message.contains("limit"));
        }
        assert!(
            read_with_limits(
                &bytes,
                Limits {
                    manifest: m,
                    main: d,
                    total: m + d + 4
                }
            )
            .is_ok()
        );
    }
}

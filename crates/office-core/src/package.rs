mod references;
pub(crate) use references::missing_assets;

use crate::{Document, Extra, Format, Id, LoadError, PackageContents, SaveError, Version};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    borrow::Cow,
    collections::BTreeSet,
    io::{Cursor, Read, Write},
};
use zip::{CompressionMethod, ZipArchive, ZipWriter, write::SimpleFileOptions};

#[derive(Deserialize, Serialize)]
struct Manifest {
    format: Format,
    format_version: Version,
    #[serde(alias = "main_file")]
    main: String,
    files: Vec<Member>,
    #[serde(flatten)]
    extra: Extra,
}

#[derive(Deserialize, Serialize)]
struct Member {
    path: String,
    sha256: String,
    #[serde(flatten)]
    extra: Extra,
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

pub(crate) fn is_package(bytes: &[u8]) -> bool {
    bytes.starts_with(b"PK\x03\x04")
}

fn at(path: &str, message: impl std::fmt::Display) -> LoadError {
    LoadError::new(1, 1, path, message)
}

// zip 4 indexes the central directory by name and silently coalesces duplicates.
// Compare its index with the number of actual central records. These three
// 16-bit lengths (name, extra, comment) also delimit ZIP64 central records.
pub(crate) fn check_directory(mut directory: &[u8], unique: usize) -> Result<(), LoadError> {
    let mut records = 0;
    let mut names = BTreeSet::new();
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
        let name_len = usize::from(u16::from_le_bytes([fields[0], fields[1]]));
        let name = directory
            .get(46..46 + name_len)
            .ok_or_else(|| at("ZIP", "truncated member name"))?;
        if !names.insert(name) {
            return Err(at(
                "ZIP",
                format!(
                    "duplicate ZIP member name: {}",
                    String::from_utf8_lossy(name)
                ),
            ));
        }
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

fn safe_path(path: &str) -> bool {
    !path.split('/').any(|part| {
        matches!(part, "" | "." | "..") || part.contains('\\') || part.chars().any(char::is_control)
    })
}

fn permitted_sidecar(path: &str) -> bool {
    if !safe_path(path) {
        return false;
    }
    if let Some(asset) = path.strip_prefix("assets/") {
        return asset.split_once('.').is_some_and(|(id, ext)| {
            id.parse::<Id>().is_ok() && !ext.contains('/') && ext.split('.').all(|s| !s.is_empty())
        });
    }
    path.starts_with("meta/")
}

fn permitted_member(path: &str, main: &str) -> bool {
    path == main || permitted_sidecar(path)
}

/// Enforce the limit on both the declared length and the bytes actually read.
fn copy_member(
    zip: &mut ZipArchive<Cursor<&[u8]>>,
    path: &str,
    limit: u64,
    prior: u64,
    dest: &mut impl Write,
) -> Result<u64, LoadError> {
    let file = zip.by_name(path).map_err(|e| at(path, e))?;
    let too_large = |n: u64| {
        let kind = if prior == 0 {
            "展開後サイズ"
        } else {
            "展開後合計サイズ"
        };
        at(
            path,
            format!(
                "{kind} {} B、上限 {} B (uncompressed byte limit)",
                prior.saturating_add(n),
                prior + limit
            ),
        )
    };
    if file.size() > limit {
        return Err(too_large(file.size()));
    }
    let n = std::io::copy(&mut file.take(limit + 1), dest).map_err(|e| at(path, e))?;
    if n > limit { Err(too_large(n)) } else { Ok(n) }
}

fn read_with_limits(bytes: &[u8], limits: Limits) -> Result<Document, LoadError> {
    let mut zip = ZipArchive::new(Cursor::new(bytes)).map_err(|e| at("ZIP", e))?;
    let start = usize::try_from(zip.central_directory_start())
        .ok()
        .and_then(|i| bytes.get(i..))
        .ok_or_else(|| at("ZIP", "invalid central directory offset"))?;
    check_directory(start, zip.len())?;
    // The ZIP reader indexes by the central directory. Require the local
    // header of every member to identify the same input before decoding it.
    for index in 0..zip.len() {
        let file = zip.by_index_raw(index).map_err(|e| at("ZIP", e))?;
        let path = file.name();
        let header = |offset: u64, min: usize| {
            usize::try_from(offset)
                .ok()
                .and_then(|i| bytes.get(i..))
                .filter(|h| h.len() >= min)
                .ok_or_else(|| at(path, "truncated ZIP header"))
        };
        let local = header(file.header_start(), 30)?;
        let central = header(file.central_header_start(), 46)?;
        let len = usize::from(u16::from_le_bytes([local[26], local[27]]));
        if local.get(30..30 + len) != Some(file.name_raw()) {
            return Err(at(path, "local and central ZIP member names differ"));
        }
        if local[8..10] != central[10..12] {
            return Err(at(path, "local and central ZIP compression methods differ"));
        }
    }
    let mut manifest_bytes = Vec::new();
    let used = copy_member(
        &mut zip,
        "manifest.json",
        limits.manifest.min(limits.total),
        0,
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
    let mut remaining = BTreeSet::new();
    for name in zip.file_names() {
        if let Some(dir) = name.strip_suffix('/') {
            if !safe_path(dir) || !(dir == "assets" || dir == "meta" || dir.starts_with("meta/")) {
                return Err(at(name, "unexpected ZIP directory"));
            }
        } else if name != "manifest.json" {
            remaining.insert(name.to_owned());
        }
    }
    if !remaining.contains(main) {
        return Err(at(main, "main file is missing"));
    }
    let mut main_bytes = Vec::new();
    let mut contents = PackageContents {
        manifest_extra: manifest.extra,
        ..Default::default()
    };
    let mut images = crate::resource_limits::Images::default();
    for member in manifest.files {
        let path = &member.path;
        if !permitted_member(path, main) || !remaining.remove(path) {
            return Err(at(path, "unexpected, missing or duplicate manifest entry"));
        }
        let limit = if path == main {
            limits.main.min(budget)
        } else {
            budget
        };
        let mut data = Vec::new();
        let prior = if limit == budget {
            limits.total - budget
        } else {
            0
        };
        budget -= copy_member(&mut zip, path, limit, prior, &mut data)?;
        if !format!("{:x}", Sha256::digest(&data)).eq_ignore_ascii_case(&member.sha256) {
            return Err(at(path, "SHA-256 differs from manifest"));
        }
        images.check(path, &data)?;
        if !member.extra.is_empty() {
            contents.member_extra.insert(path.clone(), member.extra);
        }
        if path == main {
            main_bytes = data;
        } else {
            contents.files.insert(member.path, data.into());
        }
    }
    if let Some(path) = remaining.first() {
        return Err(at(path, "file missing from manifest"));
    }
    let mut doc = crate::load_text(&main_bytes).map_err(|mut e| {
        e.location = format!("{}{}", main, e.location);
        e
    })?;
    if doc.format() != manifest.format || doc.version() != &manifest.format_version {
        return Err(at(main, "format or version differs from manifest"));
    }
    *doc.package_slot() = Some(contents);
    Ok(doc)
}

/// Original main bytes for the editor's explicit-null/omitted-member guard.
/// Callers have already opened and verified the source with load.
pub(crate) fn source_main(bytes: &[u8], format: Format) -> Result<Cow<'_, [u8]>, SaveError> {
    if !is_package(bytes) {
        return Ok(Cow::Borrowed(bytes));
    }
    let mut zip = ZipArchive::new(Cursor::new(bytes)).map_err(|e| SaveError(e.to_string()))?;
    let mut main = Vec::new();
    copy_member(
        &mut zip,
        format.main_file(),
        DEFAULT_LIMITS.main,
        0,
        &mut main,
    )
    .map_err(|e| SaveError(e.to_string()))?;
    Ok(Cow::Owned(main))
}

pub(crate) fn write(
    format: Format,
    main: &[u8],
    contents: &PackageContents,
) -> Result<Vec<u8>, SaveError> {
    write_with_limits(format, main, contents, DEFAULT_LIMITS)
}

fn write_with_limits(
    format: Format,
    main: &[u8],
    contents: &PackageContents,
    limits: Limits,
) -> Result<Vec<u8>, SaveError> {
    let main_name = format.main_file();
    for path in contents.files.keys() {
        if !permitted_sidecar(path) || path.len() > usize::from(u16::MAX) {
            return Err(SaveError(format!("{path}: invalid package sidecar path")));
        }
    }
    let entries = std::iter::once((main_name, main)).chain(
        contents
            .files
            .iter()
            .map(|(path, data)| (path.as_str(), data.as_ref())),
    );
    let mut budget = limits.total;
    let mut files = Vec::new();
    for (path, data) in entries.clone() {
        let limit = if path == main_name {
            limits.main.min(budget)
        } else {
            budget
        };
        if data.len() as u64 > limit {
            return Err(SaveError(format!(
                "{path}: uncompressed data exceeds the {limit}-byte limit"
            )));
        }
        budget -= data.len() as u64;
        files.push(Member {
            path: path.to_owned(),
            sha256: format!("{:x}", Sha256::digest(data)),
            extra: contents.member_extra.get(path).cloned().unwrap_or_default(),
        });
    }
    // Check the actual serialized references after Unicode normalization and
    // the format of the main file before publishing its manifest.
    let canonical = crate::load_text(main).map_err(|e| SaveError(e.to_string()))?;
    if canonical.format() != format {
        return Err(SaveError(format!(
            "{main_name}: incorrect main file format"
        )));
    }
    if let Some(issue) = missing_assets(&canonical, contents).first() {
        return Err(SaveError(format!("{}: {}", issue.location, issue.message)));
    }
    let manifest = Manifest {
        format,
        format_version: canonical.version().clone(),
        main: main_name.to_owned(),
        files,
        extra: contents.manifest_extra.clone(),
    };
    let mut json = serde_json::to_vec_pretty(&manifest).map_err(|e| SaveError(e.to_string()))?;
    json.push(b'\n');
    if json.len() as u64 > limits.manifest.min(budget) {
        return Err(SaveError(
            "manifest.json: uncompressed data exceeds package limit".into(),
        ));
    }
    let options = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Stored)
        .last_modified_time(zip::DateTime::default())
        .unix_permissions(0o644);
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (path, data) in std::iter::once(("manifest.json", json.as_slice())).chain(entries) {
        zip.start_file(path, options)
            .map_err(|e| SaveError(e.to_string()))?;
        zip.write_all(data).map_err(|e| SaveError(e.to_string()))?;
    }
    Ok(zip
        .finish()
        .map_err(|e| SaveError(e.to_string()))?
        .into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writer_obeys_reader_size_limits_including_manifest_bytes() {
        let doc =
            crate::load_text(include_bytes!("../../../tests/fixtures/invoice.jsheet")).unwrap();
        let main = crate::save_text(&doc).unwrap();
        let mut contents = PackageContents::default();
        contents
            .files
            .insert("meta/info".into(), b"note".as_slice().into());
        let bytes = write(doc.format(), &main, &contents).unwrap();
        let mut zip = ZipArchive::new(Cursor::new(bytes.as_slice())).unwrap();
        let m = zip.by_name("manifest.json").unwrap().size();
        let d = main.len() as u64;
        for (manifest, main_limit, total) in [
            (m - 1, d, m + d + 4),
            (m, d - 1, m + d + 4),
            (m, d, m + d + 3),
        ] {
            assert!(
                write_with_limits(
                    doc.format(),
                    &main,
                    &contents,
                    Limits {
                        manifest,
                        main: main_limit,
                        total
                    }
                )
                .unwrap_err()
                .0
                .contains("limit")
            );
        }
        let limits = || Limits {
            manifest: m,
            main: d,
            total: m + d + 4,
        };
        assert_eq!(
            write_with_limits(doc.format(), &main, &contents, limits()).unwrap(),
            bytes
        );
        assert_eq!(
            read_with_limits(&bytes, limits()).unwrap().package(),
            Some(&contents)
        );
    }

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

//! Build bounded, reproducible ZIPs. Large members exist as a prefix plus a
//! count of spaces. Hashing and compression use the same streaming writer.
use crate::{JMD, MIB, Result, mutate::fill};
use sha2::{Digest, Sha256};
use std::io::{Cursor, Read, Write};
use zip::{CompressionMethod, DateTime, ZipArchive, ZipWriter, write::SimpleFileOptions};

const MANIFEST: &str = "manifest.json";
const MAIN: &str = "document.jmd";
const PACK: &[u8] = include_bytes!("../../seeds/example.choba-pack");

struct Member {
    name: String,
    data: Vec<u8>,
    padding: usize,
    mode: u32,
}

impl Member {
    fn new(name: &str, data: impl Into<Vec<u8>>) -> Self {
        Self {
            name: name.into(),
            data: data.into(),
            padding: 0,
            mode: 0o644,
        }
    }

    fn pad_to(&mut self, size: usize) -> Result<()> {
        self.padding = size.checked_sub(self.data.len()).ok_or("member too long")?;
        Ok(())
    }

    fn write(&self, out: &mut impl Write) -> Result<()> {
        out.write_all(&self.data)?;
        fill(out, b' ', self.padding)?;
        Ok(())
    }

    fn digest(&self) -> Result<String> {
        let mut hash = Sha256::new();
        self.write(&mut hash)?;
        Ok(format!("{:x}", hash.finalize()))
    }
}

fn archive(members: &[Member]) -> Result<Vec<u8>> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for member in members {
        let mut options = SimpleFileOptions::default()
            .last_modified_time(DateTime::default())
            .unix_permissions(member.mode)
            .compression_method(CompressionMethod::Stored);
        if member.padding != 0 {
            options = options
                .compression_method(CompressionMethod::Deflated)
                .compression_level(Some(1));
        }
        zip.start_file(&member.name, options)?;
        member.write(&mut zip)?;
    }
    Ok(zip.finish()?.into_inner())
}

// Only fixed ASCII member names are inserted here.
fn listing(path: &str, digest: &str) -> String {
    format!(r#"{{"path":"{path}","sha256":"{digest}"}}"#)
}

pub fn document(variant: &str) -> Result<Vec<u8>> {
    let mut main = Member::new(MAIN, JMD);
    let mut sidecar = None;
    let mut version = "1.0";
    let mut declared_main = MAIN;
    let mut extra = "";
    match variant {
        "main-limit" => main.pad_to(64 * MIB + 1)?,
        "total-limit" => sidecar = Some(Member::new("meta/data.bin", [])),
        "metadata" => {
            sidecar = Some(Member::new("meta/note.bin", [0, 1, 255]));
            extra = r#","x-note":{"v":2}"#;
        }
        "parent" => sidecar = Some(Member::new("meta/../note.txt", "sample")),
        "main-name" => declared_main = "sheet.jsheet",
        "version" => version = "1.1",
        "no-main" | "duplicate" | "no-manifest" | "bad-utf8" | "digest" | "unlisted"
        | "repeated" | "manifest-limit" | "local-name" | "local-method" => (),
        _ => return Err("unknown document ZIP variant".into()),
    }

    let digest = if variant == "digest" {
        "0".repeat(64)
    } else {
        main.digest()?
    };
    let mut files = listing(MAIN, &digest);
    if variant == "repeated" {
        files.push(',');
        files.push_str(&listing(MAIN, &digest));
    }
    let manifest = |files: &str| {
        format!(
            r#"{{"format":"jmd","format_version":"{version}","main":"{declared_main}","files":[{files}]{extra}}}"#
        )
    };
    if let Some(member) = &mut sidecar {
        files.push(',');
        if variant == "total-limit" {
            // The final digest occupies exactly as many bytes as this placeholder.
            let placeholder = listing(&member.name, &"0".repeat(64));
            let overhead = manifest(&files).len() + placeholder.len() + main.data.len();
            member.pad_to(256 * MIB + 1 - overhead)?;
        }
        files.push_str(&listing(&member.name, &member.digest()?));
    }
    let mut index = Member::new(MANIFEST, manifest(&files));
    match variant {
        "bad-utf8" => index.data[0] = 0xff,
        "manifest-limit" => index.pad_to(MIB + 1)?,
        _ => (),
    }

    let mut members = Vec::new();
    if variant != "no-manifest" {
        members.push(index);
    }
    if variant != "no-main" {
        members.push(main);
    }
    members.extend(sidecar);
    if variant == "unlisted" {
        members.push(Member::new("meta/extra.txt", "note"));
    }
    if variant == "duplicate" {
        members.push(Member::new("documenz.jmd", JMD));
    }
    let mut bytes = archive(&members)?;
    match variant {
        // zip's writer requires distinct names. Rename the equal-length alias
        // in both its local header and its central directory entry.
        "duplicate" => {
            let positions: Vec<_> = bytes
                .windows(MAIN.len())
                .enumerate()
                .filter_map(|(i, name)| (name == b"documenz.jmd").then_some(i))
                .collect();
            if positions.len() != 2 {
                return Err("unexpected alias count".into());
            }
            for offset in positions {
                bytes[offset..offset + MAIN.len()].copy_from_slice(MAIN.as_bytes());
            }
        }
        "local-name" => bytes[30] = b'x',
        "local-method" => bytes[8..10].copy_from_slice(&8u16.to_le_bytes()),
        _ => (),
    }
    Ok(bytes)
}

pub fn pack(variant: &str) -> Result<Vec<u8>> {
    let mut seed = ZipArchive::new(Cursor::new(PACK))?;
    let mut members = Vec::new();
    for i in 0..seed.len() {
        let mut file = seed.by_index(i)?;
        let mut data = Vec::new();
        file.read_to_end(&mut data)?;
        members.push(Member::new(file.name(), data));
    }
    let [manifest, template, ..] = members.as_mut_slice() else {
        return Err("incomplete seed pack".into());
    };
    if manifest.name != MANIFEST || template.name != "templates/delegation.jmd" {
        return Err("unexpected seed pack member order".into());
    }
    match variant {
        "missing" => {
            members.remove(0);
        }
        "missing-file" => {
            members.remove(1);
        }
        "kind" => {
            let text = std::str::from_utf8(&manifest.data)?;
            manifest.data = text.replacen("choba-pack", "other", 1).into_bytes();
        }
        "digest" => template.data.push(b'\n'),
        "path" => template.name = "other/delegation.jmd".into(),
        "unlisted" => members.push(Member::new("ai/extra.txt", "note")),
        "executable" => template.mode = 0o755,
        "manifest-limit" => manifest.pad_to(MIB + 1)?,
        "payload-limit" => template.pad_to(64 * MIB + 1)?,
        "magic" | "tail" | "local-name" => (),
        _ => return Err("unknown pack variant".into()),
    }
    let mut bytes = archive(&members)?;
    match variant {
        "magic" => bytes[0] = 0,
        "tail" => bytes.truncate(bytes.len() - 8),
        "local-name" => bytes[30] = b'x',
        _ => (),
    }
    Ok(bytes)
}

use super::{Error, Result, member_path};
use std::{
    collections::BTreeMap,
    io::{Cursor, Read, Write},
};
use zip::{CompressionMethod, ZipArchive, ZipWriter, write::SimpleFileOptions};

pub(super) type Members = BTreeMap<String, Vec<u8>>;

#[derive(Clone, Copy)]
pub(super) struct Limits {
    pub manifest: u64,
    pub payload: u64,
    pub total: u64,
}
pub(super) const LIMITS: Limits = Limits {
    manifest: 1 << 20,
    payload: 64 << 20,
    total: 256 << 20,
};

pub(super) fn unpack(name: &str, bytes: &[u8], limits: Limits) -> Result<Members> {
    if !name.ends_with(".choba-pack") {
        return Err(Error::at(name, "拡張子 .choba-pack が必要です。"));
    }
    if !crate::package::is_package(bytes) {
        return Err(Error::at(name, "ZIP マジックがありません。"));
    }
    let mut archive =
        ZipArchive::new(Cursor::new(bytes)).map_err(|e| directory_error(name, bytes, e))?;
    let central = archive.central_directory_start() as usize;
    let directory = bytes
        .get(central..)
        .ok_or_else(|| Error::at(name, "invalid directory"))?;
    crate::package::check_directory(directory, archive.len())
        .map_err(|e| Error::at(name, e.message))?;

    let mut spans = Vec::new();
    let mut budget = limits.total;
    for index in 0..archive.len() {
        let path = archive.name_for_index(index).unwrap().to_owned();
        let file = archive
            .by_index_raw(index)
            .map_err(|e| Error::at(&path, e))?;
        if path != "manifest.json" && member_path(&path).is_none() {
            return Err(Error::at(&path, "許可されていない収録パスです。"));
        }
        if file.is_dir()
            || file.encrypted()
            || file
                .unix_mode()
                .is_some_and(|m| !matches!(m & 0o170000, 0 | 0o100000) || m & 0o111 != 0)
            || !matches!(
                file.compression(),
                CompressionMethod::Stored | CompressionMethod::Deflated
            )
        {
            return Err(Error::at(
                &path,
                "通常ファイル・stored/Deflate のみ収録できます。",
            ));
        }

        let start = file.header_start() as usize;
        let local = bytes
            .get(start..)
            .filter(|b| b.len() >= 30 && b.starts_with(b"PK\x03\x04"))
            .ok_or_else(|| Error::at(&path, "invalid local ZIP header"))?;
        let central_header = &bytes[file.central_header_start() as usize..];
        let attrs = u32::from_le_bytes(central_header[38..42].try_into().unwrap());
        let mode = attrs >> 16;
        if attrs & 0x458 != 0 || !matches!(mode & 0o170000, 0 | 0o100000) || mode & 0o111 != 0 {
            return Err(Error::at(
                &path,
                "ディレクトリ・リンク・特殊ファイル・実行ビットは収録できません。",
            ));
        }
        let flags = u16::from_le_bytes([local[6], local[7]]);
        let name_len = u16::from_le_bytes([local[26], local[27]]) as usize;
        if local.get(30..30 + name_len) != Some(path.as_bytes())
            || local[6..10] != central_header[8..12]
            || flags & 0x2041 != 0
            || (flags & 8 == 0
                && (local[14..18] != central_header[16..20]
                    || !size_matches(&local[18..22], file.compressed_size())
                    || !size_matches(&local[22..26], file.size())))
        {
            return Err(Error::at(
                &path,
                "ZIP ヘッダーの名前・暗号化・圧縮指定が不正です。",
            ));
        }
        let declared = file.size();
        let limit = budget.min(if path == "manifest.json" {
            limits.manifest
        } else {
            limits.payload
        });
        if declared > limit {
            return Err(Error::at(&path, "宣言サイズが展開上限を超えています。"));
        }
        let end = file
            .data_start()
            .checked_add(file.compressed_size())
            .filter(|&n| n <= central as u64)
            .ok_or_else(|| Error::at(&path, "ZIP member outside data area"))?
            as usize;
        let descriptor =
            (flags & 8 != 0).then_some((file.crc32(), file.compressed_size(), declared));
        spans.push((start, end, descriptor, path));
        budget -= declared;
    }
    spans.sort_unstable_by_key(|s| s.0);
    let mut next = central;
    for (start, end, descriptor, path) in spans.into_iter().rev() {
        let gap = bytes
            .get(end..next)
            .ok_or_else(|| Error::at(&path, "overlapping ZIP records"))?;
        let valid = match descriptor {
            None => gap.is_empty(),
            Some((crc, compressed, expanded)) => {
                let data = if matches!(gap.len(), 16 | 24) {
                    gap.strip_prefix(b"PK\x07\x08").unwrap_or(&[])
                } else {
                    gap
                };
                let sizes_match = match data.len() {
                    12 => read_u32(&data[4..8]) == compressed && read_u32(&data[8..]) == expanded,
                    20 => {
                        u64::from_le_bytes(data[4..12].try_into().unwrap()) == compressed
                            && u64::from_le_bytes(data[12..].try_into().unwrap()) == expanded
                    }
                    _ => false,
                };
                sizes_match && data[..4] == crc.to_le_bytes()
            }
        };
        if !valid {
            return Err(Error::at(
                &path,
                "ZIP 目録にないデータまたは不正なデータ記述子です。",
            ));
        }
        next = start;
    }
    if next != 0 {
        return Err(Error::at(name, "ZIP 目録にないローカルエントリです。"));
    }
    let mut members = Members::new();
    let mut budget = limits.total;
    for index in 0..archive.len() {
        let path = archive.name_for_index(index).unwrap().to_owned();
        let file = archive.by_index(index).map_err(|e| Error::at(&path, e))?;
        let declared = file.size();
        let limit = budget.min(if path == "manifest.json" {
            limits.manifest
        } else {
            limits.payload
        });
        let mut data = Vec::new();
        let n = file
            .take(limit + 1)
            .read_to_end(&mut data)
            .map_err(|e| Error::at(&path, e))? as u64;
        if n > limit || n != declared {
            return Err(Error::at(
                &path,
                "実際の展開サイズが上限または宣言と一致しません。",
            ));
        }
        budget -= n;
        members.insert(path, data);
    }
    Ok(members)
}

// Some unsupported features (e.g. malformed AES records) make zip reject
// the entire directory before it exposes any filenames. Use a bounded ZIP32
// directory walk solely to locate that diagnostic; this cannot accept a file.
fn directory_error(name: &str, bytes: &[u8], cause: zip::result::ZipError) -> Error {
    fn unsupported(bytes: &[u8]) -> Option<&str> {
        let tail = &bytes[bytes.len().saturating_sub(22 + u16::MAX as usize)..];
        let end = tail.windows(4).rposition(|s| s == b"PK\x05\x06")?;
        let eocd = tail.get(end..)?;
        if eocd.len() != 22 + usize::from(u16::from_le_bytes(eocd.get(20..22)?.try_into().ok()?)) {
            return None;
        }
        let start = u32::from_le_bytes(eocd.get(16..20)?.try_into().ok()?) as usize;
        let mut dir = bytes.get(start..)?;
        while dir.starts_with(b"PK\x01\x02") {
            let header = dir.get(..46)?;
            let word = |n| usize::from(u16::from_le_bytes([header[n], header[n + 1]]));
            let name = dir.get(46..46 + word(28))?;
            if word(8) & 0x2041 != 0 || !matches!(word(10), 0 | 8) {
                return std::str::from_utf8(name).ok();
            }
            dir = dir.get(46 + name.len() + word(30) + word(32)..)?;
        }
        None
    }
    match unsupported(bytes) {
        Some(path) => Error::at(path, "暗号化または未対応の圧縮方式です。"),
        None => Error::at(name, cause),
    }
}

fn read_u32(bytes: &[u8]) -> u64 {
    u64::from(u32::from_le_bytes(
        bytes.try_into().expect("four-byte ZIP field"),
    ))
}

fn size_matches(field: &[u8], size: u64) -> bool {
    let value = u32::from_le_bytes(field.try_into().expect("four-byte ZIP size"));
    value == u32::MAX || u64::from(value) == size
}

pub(super) fn write(manifest: &[u8], members: &Members) -> Result<Vec<u8>> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Stored)
        .unix_permissions(0o644);
    for (path, bytes) in std::iter::once(("manifest.json", manifest))
        .chain(members.iter().map(|(p, b)| (p.as_str(), b.as_slice())))
    {
        zip.start_file(path, options)
            .map_err(|e| Error::at(path, e))?;
        zip.write_all(bytes).map_err(|e| Error::at(path, e))?;
    }
    Ok(zip.finish().map_err(|e| Error::at("ZIP", e))?.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    const PACK: &[u8] = include_bytes!("../../../../docs/examples/power-of-attorney.choba-pack");

    #[test]
    fn declared_and_actual_lengths_share_per_member_and_cumulative_budgets() {
        let mut zip = ZipArchive::new(Cursor::new(PACK)).unwrap();
        let count = zip.len();
        let total: u64 = (0..count).map(|i| zip.by_index(i).unwrap().size()).sum();
        for limits in [
            Limits {
                manifest: 1,
                ..LIMITS
            },
            Limits {
                payload: 1,
                ..LIMITS
            },
            Limits {
                total: total - 1,
                ..LIMITS
            },
        ] {
            assert!(unpack("x.choba-pack", PACK, limits).is_err());
        }
        assert!(unpack("x.choba-pack", PACK, Limits { total, ..LIMITS }).is_ok());
        // Stored content still has its original bytes when a size declaration is smaller.
        let member = zip.by_name("manifest.json").unwrap();
        let c = member.central_header_start() as usize;
        let l = member.header_start() as usize;
        let mut bytes = PACK.to_vec();
        for offset in [c + 24, l + 22] {
            bytes[offset..offset + 4].copy_from_slice(&1u32.to_le_bytes());
        }
        let e = unpack(
            "x.choba-pack",
            &bytes,
            Limits {
                manifest: 1,
                ..LIMITS
            },
        )
        .unwrap_err();
        assert!(e.path.contains("manifest.json"));
    }
}

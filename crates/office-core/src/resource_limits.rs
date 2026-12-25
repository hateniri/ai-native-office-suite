//! Read-time budgets. Inspect package members once, independently of references.
use crate::{Format, LoadError, json};
use serde_json::Value;

const ROWS: usize = 20_000;
const CELLS: u64 = 400_000;
const SLIDES: usize = 1_000;
const IMAGE_PIXELS: u64 = 50_000_000;
const TOTAL_PIXELS: u64 = 400_000_000;

pub(crate) fn structure(text: &str, format: Format, doc: &Value) -> Result<(), LoadError> {
    let len = |v: &Value| v.as_array().map_or(0, Vec::len);
    if format == Format::Jslide {
        let count = len(&doc["slides"]);
        if count > SLIDES {
            return Err(json::error(
                text,
                "/slides",
                format!("スライド枚数 {count} 枚、上限 {SLIDES} 枚"),
            ));
        }
    }
    if format == Format::Jsheet
        && let Some(sheets) = doc["sheets"].as_array()
    {
        let mut cells = 0u64;
        for (i, sheet) in sheets.iter().enumerate() {
            let count = match sheet["kind"].as_str() {
                Some("table") => {
                    let rows = len(&sheet["rows"]);
                    if rows > ROWS {
                        return Err(json::error(
                            text,
                            &format!("/sheets/{i}/rows"),
                            format!("表の行数 {rows} 行、上限 {ROWS} 行"),
                        ));
                    }
                    (rows as u64).saturating_mul(len(&sheet["columns"]) as u64)
                }
                Some("layout") => len(&sheet["cells"]) as u64,
                _ => continue,
            };
            cells = cells.saturating_add(count);
        }
        if cells > CELLS {
            return Err(json::error(
                text,
                "/sheets",
                format!("ファイルのセル数 {cells} セル、上限 {CELLS} セル"),
            ));
        }
    }
    Ok(())
}

#[derive(Default)]
pub(crate) struct Images {
    count: usize,
    pixels: u64,
}

impl Images {
    pub(crate) fn check(&mut self, path: &str, data: &[u8]) -> Result<(), LoadError> {
        if !path.starts_with("assets/") {
            return Ok(());
        }
        let ext = path
            .rsplit('.')
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase();
        let dimensions = match ext.as_str() {
            "png" => png(data),
            "jpg" | "jpeg" => jpeg(data),
            "gif" => gif(data),
            "webp" => webp(data),
            // An unreferenced image with a nonstandard extension also counts.
            _ if data.starts_with(PNG) => png(data),
            _ if data.starts_with(&[0xff, 0xd8]) => jpeg(data),
            _ if data.starts_with(b"GIF87a") || data.starts_with(b"GIF89a") => gif(data),
            _ if data.starts_with(b"RIFF") && data.get(8..12) == Some(b"WEBP") => webp(data),
            _ => return Ok(()),
        };
        let fail = |reason: String| LoadError::new(1, 1, path, format!("{path} の{reason}"));
        let (width, height) = dimensions
            .filter(|&(w, h)| w > 0 && h > 0)
            .ok_or_else(|| fail("画像ヘッダーから正の幅と高さを読み取れません".into()))?;
        let pixels = u64::from(width) * u64::from(height);
        if pixels > IMAGE_PIXELS {
            return Err(fail(format!(
                "1画像画素数 {pixels}（{width}×{height}）、上限 {IMAGE_PIXELS}"
            )));
        }
        self.count += 1;
        // Prior total <= TOTAL_PIXELS and the summand <= IMAGE_PIXELS.
        self.pixels += pixels;
        if self.pixels > TOTAL_PIXELS {
            return Err(fail(format!(
                "加算で合計画素数 {}、上限 {TOTAL_PIXELS}、画像資産数 {}",
                self.pixels, self.count
            )));
        }
        Ok(())
    }
}

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";

fn png(bytes: &[u8]) -> Option<(u32, u32)> {
    let header = bytes
        .strip_prefix(PNG)?
        .strip_prefix(b"\0\0\0\rIHDR")?
        .get(..17)?;
    Some((
        u32::from_be_bytes(header[..4].try_into().ok()?),
        u32::from_be_bytes(header[4..8].try_into().ok()?),
    ))
}

fn gif(bytes: &[u8]) -> Option<(u32, u32)> {
    let header = bytes
        .strip_prefix(b"GIF87a")
        .or_else(|| bytes.strip_prefix(b"GIF89a"))?
        .get(..7)?;
    Some((
        u16::from_le_bytes([header[0], header[1]]).into(),
        u16::from_le_bytes([header[2], header[3]]).into(),
    ))
}

fn jpeg(bytes: &[u8]) -> Option<(u32, u32)> {
    let mut rest = bytes.strip_prefix(&[0xff, 0xd8])?;
    loop {
        rest = rest.strip_prefix(&[0xff])?;
        while let Some(next) = rest.strip_prefix(&[0xff]) {
            rest = next;
        }
        let (&marker, tail) = rest.split_first()?;
        rest = tail;
        match marker {
            0 | 0xd8..=0xda => return None,
            0x01 | 0xd0..=0xd7 => continue,
            _ => {}
        }
        let size = usize::from(u16::from_be_bytes(rest.get(..2)?.try_into().ok()?));
        let body = rest.get(2..size)?;
        if matches!(marker, 0xc0..=0xc3 | 0xc5..=0xc7 | 0xc9..=0xcb | 0xcd..=0xcf) {
            let components = usize::from(*body.get(5)?);
            if components == 0 || body.len() != 6 + 3 * components {
                return None;
            }
            return Some((
                u16::from_be_bytes([body[3], body[4]]).into(),
                u16::from_be_bytes([body[1], body[2]]).into(),
            ));
        }
        rest = rest.get(size..)?;
    }
}

fn webp(bytes: &[u8]) -> Option<(u32, u32)> {
    let length = |s: &[u8]| usize::try_from(u32::from_le_bytes(s.get(..4)?.try_into().ok()?)).ok();
    let riff = bytes.strip_prefix(b"RIFF")?;
    let chunk = riff.get(4..)?.get(..length(riff)?)?.strip_prefix(b"WEBP")?;
    let payload = chunk.get(8..)?.get(..length(chunk.get(4..)?)?)?;
    match chunk.get(..4)? {
        b"VP8 " => {
            let h = payload.get(..10)?;
            if h[0] & 1 != 0 || &h[3..6] != b"\x9d\x01\x2a" {
                return None;
            }
            let dimension = |a, b| u32::from(u16::from_le_bytes([a, b]) & 0x3fff);
            Some((dimension(h[6], h[7]), dimension(h[8], h[9])))
        }
        b"VP8L" => {
            let bits =
                u32::from_le_bytes(payload.strip_prefix(&[0x2f])?.get(..4)?.try_into().ok()?);
            (bits >> 29 == 0).then_some(((bits & 0x3fff) + 1, ((bits >> 14) & 0x3fff) + 1))
        }
        b"VP8X" if payload.len() == 10 => {
            let dim =
                |i: usize| u32::from_le_bytes([payload[i], payload[i + 1], payload[i + 2], 0]) + 1;
            Some((dim(4), dim(7)))
        }
        _ => None,
    }
}

#[cfg(all(test, feature = "stress-hooks"))]
mod tests;

use super::problem::{SheetEditError, StructureError};
use crate::{SaveError, column_letters, operations::cell_address};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Axis {
    Row,
    Column,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Splice {
    pub axis: Axis,
    /// One-based position of the first inserted or deleted row or column.
    pub index: u32,
    pub count: u32,
    pub insert: bool,
}

impl Splice {
    pub(super) fn size(&self, size: u32) -> Result<u32, SheetEditError> {
        let bad = || SaveError("行・列の位置と本数を確認してください。".into());
        if self.index == 0 || self.count == 0 {
            return Err(bad().into());
        }
        if self.insert {
            if self.index - 1 > size {
                return Err(bad().into());
            }
            return Ok(size.checked_add(self.count).ok_or_else(bad)?);
        }
        if self.index - 1 > size || self.count > size - (self.index - 1) {
            return Err(bad().into());
        }
        if self.count == size {
            return Err(StructureError::new("structure_minimum").into());
        }
        Ok(size - self.count)
    }

    /// Inclusive interval after the splice. The endpoints retain their original orientation.
    pub(super) fn interval(&self, a: u32, b: u32) -> Result<Option<(u32, u32)>, SaveError> {
        let (lo, hi) = (a.min(b), a.max(b));
        let (start, end) = if self.insert {
            let shift = |n: u32| {
                if n >= self.index {
                    n.checked_add(self.count)
                } else {
                    Some(n)
                }
            };
            let overflow = || SaveError("参照先の座標が大きすぎます。".into());
            (
                shift(lo).ok_or_else(overflow)?,
                shift(hi).ok_or_else(overflow)?,
            )
        } else {
            let before = lo.saturating_sub(self.index).min(self.count);
            let until = hi.saturating_sub(self.index - 1).min(self.count);
            let overlap = until - before;
            if overlap > hi - lo {
                return Ok(None);
            }
            (lo - before, hi - until)
        };
        Ok(Some(if a <= b { (start, end) } else { (end, start) }))
    }

    pub(super) fn point(&self, n: u32) -> Result<Option<u32>, SaveError> {
        Ok(self.interval(n, n)?.map(|(a, _)| a))
    }

    pub(super) fn range(&self, raw: &str) -> Result<Option<String>, SaveError> {
        let (a, b) = raw
            .split_once(':')
            .map_or((raw, None), |(a, b)| (a, Some(b)));
        let parse = |s: &str| cell_address(s.trim()).map_err(|p| SaveError(p.message));
        let first = parse(a)?;
        let last = b.map(parse).transpose()?.unwrap_or(first);
        let coord = |(x, y)| if self.axis == Axis::Row { y } else { x };
        let Some((left, right)) = self.interval(coord(first), coord(last))? else {
            return Ok(None);
        };
        let spell = |s: &str, (x, y): (u32, u32), n: u32| {
            if n == coord((x, y)) {
                return s.to_owned();
            }
            let original = s.trim();
            let end = original.bytes().take_while(u8::is_ascii_alphabetic).count();
            let address = if self.axis == Axis::Row {
                format!("{}{n}", &original[..end])
            } else {
                let mut letters = column_letters(n);
                if original[..end].bytes().all(|c| c.is_ascii_lowercase()) {
                    letters.make_ascii_lowercase();
                }
                format!("{letters}{}", &original[end..])
            };
            format!(
                "{}{}{}",
                &s[..s.len() - s.trim_start().len()],
                address,
                &s[s.trim_end().len()..]
            )
        };
        let mut out = spell(a, first, left);
        if let Some(b) = b {
            out.push(':');
            out.push_str(&spell(b, last, right));
        }
        Ok(Some(out))
    }
}

pub(super) fn is_address(raw: &str) -> bool {
    let (a, b) = raw.split_once(':').unwrap_or((raw, raw));
    cell_address(a.trim()).is_ok() && cell_address(b.trim()).is_ok()
}

//! Local A1 rectangles. Only physical cells are visited, even when a range
//! spans a largely empty sheet. Offsets pair the two rectangles in SUMIF.
use super::*;
use std::borrow::Cow;
use std::collections::BTreeMap;

pub(super) fn a1(name: &str) -> Result<Cow<'_, str>> {
    let bare = name.strip_prefix('$').unwrap_or(name);
    let Some((letters, digits)) = bare.split_once('$') else {
        return Ok(Cow::Borrowed(bare));
    };
    if letters.is_empty()
        || !letters.bytes().all(|b| b.is_ascii_alphabetic())
        || digits.is_empty()
        || !digits.bytes().all(|b| b.is_ascii_digit())
    {
        return Err(reference(name));
    }
    Ok(Cow::Owned(format!("{letters}{digits}")))
}

pub(super) fn address(name: &str) -> Result<(u32, u32)> {
    cell_address(&a1(name)?).map_err(|_| reference(name))
}

pub(super) struct LayoutRange<'a> {
    sheet: &'a LayoutSheet,
    width: u32,
    height: u32,
    cells: BTreeMap<(u32, u32), &'a Cell>,
}

impl<'a> LayoutRange<'a> {
    pub(super) fn new(sheet: &'a LayoutSheet, name: &str) -> Result<Self> {
        let (first, last) = name.split_once(':').unwrap_or((name, name));
        let (x1, y1) = address(first.trim())?;
        let (x2, y2) = address(last.trim())?;
        let (left, top, right, bottom) = (x1.min(x2), y1.min(y2), x1.max(x2), y1.max(y2));
        if right > sheet.grid.columns || bottom > sheet.grid.rows {
            return Err(reference(name));
        }
        let mut cells = BTreeMap::new();
        for cell in &sheet.cells {
            let (x, y) = cell_address(&cell.reference)?;
            if (left..=right).contains(&x)
                && (top..=bottom).contains(&y)
                && cells.insert((y - top, x - left), cell).is_some()
            {
                return Err(reference(&cell.reference));
            }
        }
        Ok(Self {
            sheet,
            width: right - left + 1,
            height: bottom - top + 1,
            cells,
        })
    }

    fn add(
        &self,
        evaluator: &mut Evaluator<'a>,
        cell: &'a Cell,
        total: &mut BigRational,
    ) -> Result<()> {
        match evaluator.layout_value(self.sheet, cell)? {
            Scalar::Number(n) => *total += n,
            Scalar::Stored(Value::Null | Value::String(_) | Value::Bool(_)) => (),
            Scalar::Stored(v) if matches!(cell_text(&v), Some(CellText::Filled(_))) => (),
            Scalar::Stored(v) => {
                if let Some(code) = v.get("x-xlsx:error").and_then(Value::as_str) {
                    return Err(error(
                        "cell_error",
                        format!("{}!{}: {code}", self.sheet.name, cell.reference),
                    ));
                }
                return Err(mismatch());
            }
        }
        Ok(())
    }

    pub(super) fn total(&self, evaluator: &mut Evaluator<'a>, op: &str) -> Result<BigRational> {
        let mut total = BigRational::zero();
        for cell in self.cells.values() {
            if op == "COUNTA" {
                let value = evaluator.layout_value(self.sheet, cell)?;
                if cell.formula().is_some() || value != Scalar::Stored(Value::Null) {
                    total += BigInt::from(1);
                }
            } else {
                self.add(evaluator, cell, &mut total)?;
            }
        }
        Ok(total)
    }

    pub(super) fn conditional(
        &self,
        evaluator: &mut Evaluator<'a>,
        test: &Criterion,
        sum: Option<&Self>,
    ) -> Result<BigRational> {
        if let Some(sum) = sum
            && (self.width, self.height) != (sum.width, sum.height)
        {
            return Err(error(
                "range_mismatch",
                "SUMIF は同じ形の条件範囲と集計範囲に対応しています。",
            ));
        }
        let mut total = BigRational::zero();
        for (offset, cell) in &self.cells {
            if test.matches(evaluator.layout_value(self.sheet, cell)?)? {
                match sum {
                    Some(sum) => {
                        if let Some(target) = sum.cells.get(offset) {
                            sum.add(evaluator, target, &mut total)?;
                        }
                    }
                    None => total += BigInt::from(1),
                }
            }
        }
        if test.matches(Scalar::Stored(Value::Null))? {
            if let Some(sum) = sum {
                for (offset, target) in &sum.cells {
                    if !self.cells.contains_key(offset) {
                        sum.add(evaluator, target, &mut total)?;
                    }
                }
            } else {
                let area = u64::from(self.width) * u64::from(self.height);
                total += BigInt::from(area - self.cells.len() as u64);
            }
        }
        Ok(total)
    }
}

pub(super) enum Criterion {
    Text(String),
    Number(BigRational),
    Bool(bool),
}

impl Criterion {
    pub(super) fn new(value: Scalar, op: &str) -> Result<Self> {
        match value {
            Scalar::Number(n) => Ok(Self::Number(n)),
            Scalar::Stored(Value::Null) => Ok(Self::Number(BigRational::zero())),
            Scalar::Stored(Value::Bool(b)) => Ok(Self::Bool(b)),
            text => {
                let s = text.into_text()?;
                if s.starts_with(['=', '<', '>']) || s.contains(['*', '?', '~']) {
                    return Err(Problem::unsupported(format!(
                        "{op} の条件式・ワイルドカードは未対応です: {s}"
                    )));
                }
                if let Some(n) = criterion_number(&s)? {
                    Ok(Self::Number(n))
                } else {
                    Ok(Self::Text(s.to_lowercase()))
                }
            }
        }
    }

    fn matches(&self, value: Scalar) -> Result<bool> {
        match value {
            Scalar::Stored(Value::Null) => Ok(matches!(self, Self::Text(s) if s.is_empty())),
            Scalar::Stored(Value::Bool(v)) => Ok(matches!(self, Self::Bool(b) if *b == v)),
            Scalar::Number(v) => Ok(matches!(self, Self::Number(n) if n == &v)),
            text => {
                let s = text.into_text()?;
                Ok(match self {
                    Self::Text(needle) => needle == &s.to_lowercase(),
                    Self::Number(n) => criterion_number(&s)?.as_ref() == Some(n),
                    Self::Bool(_) => false,
                })
            }
        }
    }
}

// Numeric criteria (including the tax rates written as percentages) stay on
// the exact decimal path. Ordinary text and displayed digits remain strings.
fn criterion_number(text: &str) -> Result<Option<BigRational>> {
    let (number, percent) = text.strip_suffix('%').map_or((text, false), |s| (s, true));
    let (mantissa, exponent) = number.split_at(number.find(['e', 'E']).unwrap_or(number.len()));
    let unsigned = mantissa.strip_prefix(['-', '+']).unwrap_or(mantissa);
    let (whole, fraction) = unsigned.split_once('.').unwrap_or((unsigned, ""));
    if (whole.is_empty() && fraction.is_empty())
        || !whole
            .bytes()
            .chain(fraction.bytes())
            .all(|b| b.is_ascii_digit())
    {
        return Ok(None);
    }
    let sign = if mantissa.starts_with('-') { "-" } else { "" };
    let whole = whole.trim_start_matches('0');
    let whole = if whole.is_empty() { "0" } else { whole };
    let point = if fraction.is_empty() { "" } else { "." };
    let Ok(number) = format!("{sign}{whole}{point}{fraction}{exponent}").parse() else {
        return Ok(None);
    };
    let mut n = exact(&number)?;
    if percent {
        n /= BigInt::from(100);
    }
    Ok(Some(n))
}

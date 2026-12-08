use super::*;
use chrono::{Datelike, Months, NaiveDate};

fn text(value: Scalar) -> Result<String> {
    match value {
        Scalar::Stored(Value::Null) => Ok(String::new()),
        Scalar::Stored(Value::String(s)) => Ok(s),
        Scalar::Stored(v) => match cell_text(&v) {
            Some(CellText::Filled(s)) => Ok(s),
            _ => Err(mismatch()),
        },
        _ => Err(mismatch()),
    }
}

fn text_index(value: Scalar, minimum: u8) -> Result<usize> {
    let n = value.numeric()?.ok_or_else(mismatch)?;
    if n < BigRational::from_integer(minimum.into()) {
        return Err(error(
            "invalid_argument",
            "文字の位置または文字数が範囲外です。",
        ));
    }
    // Any larger index is already beyond the end of every addressable string.
    Ok(n.to_integer().to_usize().unwrap_or(usize::MAX))
}

impl Parser<'_, '_, '_> {
    pub(super) fn text_function(&mut self, op: &str, depth: usize) -> Result<Scalar> {
        let s = text(self.comparison(depth)?)?;
        let chars = s.chars();
        let result: String = match op {
            "LEN" => {
                return Ok(Scalar::Number(BigRational::from_integer(
                    chars.count().into(),
                )));
            }
            "MID" => {
                self.expect(',')?;
                let start = text_index(self.comparison(depth)?, 1)?;
                self.expect(',')?;
                let count = text_index(self.comparison(depth)?, 0)?;
                chars.skip(start - 1).take(count).collect()
            }
            _ => {
                let count = if self.take(',') {
                    text_index(self.comparison(depth)?, 0)?
                } else {
                    1
                };
                if op == "LEFT" {
                    chars.take(count).collect()
                } else {
                    let start = chars.clone().count().saturating_sub(count);
                    chars.skip(start).collect()
                }
            }
        };
        Ok(Scalar::Stored(Value::String(result)))
    }

    pub(super) fn end_of_month(&mut self, depth: usize) -> Result<Scalar> {
        let invalid_date = || error("invalid_date", "4桁の年を持つ実在する暦日が必要です。");
        let Scalar::Stored(Value::String(s)) = self.comparison(depth)? else {
            return Err(mismatch());
        };
        let date = NaiveDate::parse_from_str(&s, "%Y-%m-%d")
            .ok()
            .filter(|d| s.len() == 10 && d.to_string() == s)
            .ok_or_else(invalid_date)?;
        self.expect(',')?;
        let offset = self
            .comparison(depth)?
            .numeric()?
            .ok_or_else(mismatch)?
            .to_integer()
            .to_i32()
            .ok_or_else(invalid_date)?;
        let months = Months::new(offset.unsigned_abs());
        let target = if offset < 0 {
            date.checked_sub_months(months)
        } else {
            date.checked_add_months(months)
        };
        let last = target
            .filter(|d| (0..=9999).contains(&d.year()))
            .and_then(|d| d.with_day(d.num_days_in_month().into()))
            .ok_or_else(invalid_date)?;
        Ok(Scalar::Stored(Value::String(last.to_string())))
    }
}

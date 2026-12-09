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

fn invalid_date() -> Problem {
    error("invalid_date", "4桁の年を持つ実在する暦日が必要です。")
}

pub(super) fn calendar_date(s: &str, wrong_shape: fn() -> Problem) -> Result<NaiveDate> {
    if s.len() != 10
        || !s.bytes().enumerate().all(|(i, b)| match i {
            4 | 7 => b == b'-',
            _ => b.is_ascii_digit(),
        })
    {
        return Err(wrong_shape());
    }
    NaiveDate::parse_from_str(s, "%Y-%m-%d").map_err(|_| invalid_date())
}

impl Parser<'_, '_, '_> {
    fn boolean(&mut self, depth: usize) -> Result<bool> {
        match self.comparison(depth)? {
            Scalar::Stored(Value::Bool(value)) => Ok(value),
            _ => Err(mismatch()),
        }
    }

    pub(super) fn logical(&mut self, op: &str, depth: usize) -> Result<Scalar> {
        let mut result = self.boolean(depth)?;
        if op == "NOT" {
            result = !result;
        } else {
            while self.take(',') {
                let next = self.boolean(depth)?;
                result = if op == "AND" {
                    result && next
                } else {
                    result || next
                };
            }
        }
        Ok(Scalar::Stored(Value::Bool(result)))
    }

    pub(super) fn text_function(&mut self, op: &str, depth: usize) -> Result<Scalar> {
        let mut s = text(self.comparison(depth)?)?;
        if op == "CONCAT" {
            while self.take(',') {
                s.push_str(&text(self.comparison(depth)?)?);
            }
            return Ok(Scalar::Stored(Value::String(s)));
        }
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

    fn date_part(&mut self, depth: usize) -> Result<u32> {
        let n = self.comparison(depth)?.numeric()?.ok_or_else(mismatch)?;
        if !n.is_integer() {
            return Err(invalid_date());
        }
        n.to_integer().to_u32().ok_or_else(invalid_date)
    }

    pub(super) fn date(&mut self, depth: usize) -> Result<Scalar> {
        let year = self.date_part(depth)?;
        self.expect(',')?;
        let month = self.date_part(depth)?;
        self.expect(',')?;
        let day = self.date_part(depth)?;
        if year > 9999 {
            return Err(invalid_date());
        }
        let date = NaiveDate::from_ymd_opt(year as i32, month, day).ok_or_else(invalid_date)?;
        Ok(Scalar::Stored(Value::String(date.to_string())))
    }

    pub(super) fn end_of_month(&mut self, depth: usize) -> Result<Scalar> {
        let Scalar::Stored(Value::String(s)) = self.comparison(depth)? else {
            return Err(mismatch());
        };
        let date = calendar_date(&s, invalid_date)?;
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

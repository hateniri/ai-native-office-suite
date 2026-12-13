use super::decimal::MAX_DECIMAL_DIGITS;
use super::scalar::calendar_date;
use super::{BigInt, BigRational, Problem, Result, Rounding, Scalar, Signed, Value, mismatch};

enum Format {
    Date(&'static str),
    Number(NumberFormat),
}

impl Format {
    fn parse(pattern: &str) -> Option<Self> {
        let date = match pattern {
            "yyyy/mm/dd" => "%Y/%m/%d",
            "yyyy-mm-dd" => "%Y-%m-%d",
            "yyyy年m月d日" => "%Y年%-m月%-d日",
            "yyyy年mm月dd日" => "%Y年%m月%d日",
            _ => return NumberFormat::parse(pattern).map(Self::Number),
        };
        Some(Self::Date(date))
    }
}

struct NumberFormat {
    yen: bool,
    grouped: bool,
    places: usize,
    percent: bool,
}

impl NumberFormat {
    fn parse(pattern: &str) -> Option<Self> {
        let number = pattern.strip_prefix('¥').unwrap_or(pattern);
        let body = number.strip_suffix('%').unwrap_or(number);
        let (integer, places) = match body.split_once('.') {
            Some((integer, fraction))
                if (1..=MAX_DECIMAL_DIGITS).contains(&fraction.len())
                    && fraction.bytes().all(|b| b == b'0') =>
            {
                (integer, fraction.len())
            }
            Some(_) => return None,
            None => (body, 0),
        };
        let grouped = match integer {
            "0" => false,
            "#,##0" => true,
            _ => return None,
        };
        Some(Self {
            yen: pattern.starts_with('¥'),
            grouped,
            places,
            percent: pattern.ends_with('%'),
        })
    }

    fn render(&self, value: BigRational) -> String {
        let scale = self.places + if self.percent { 2 } else { 0 };
        let scaled = value * num_traits::pow(BigInt::from(10u8), scale);
        let rounded = Rounding::Nearest.integer(&scaled);
        let digits = rounded.abs().to_string();
        let (whole, fraction) = digits.split_at(digits.len().saturating_sub(self.places));
        let mut output = String::new();
        if rounded.is_negative() {
            output.push('-');
        }
        if self.yen {
            output.push('¥');
        }
        let whole = if whole.is_empty() { "0" } else { whole };
        for (i, digit) in whole.bytes().enumerate() {
            if self.grouped && i > 0 && (whole.len() - i).is_multiple_of(3) {
                output.push(',');
            }
            output.push(char::from(digit));
        }
        if self.places > 0 {
            output.push('.');
            output.extend(std::iter::repeat_n('0', self.places - fraction.len()));
            output.push_str(fraction);
        }
        if self.percent {
            output.push('%');
        }
        output
    }
}

/// Render a stored or calculated value with a cell or column display format. A
/// number format may end with a literal unit, such as `#,##0 円`. None leaves the
/// value to the caller when the pattern or the value is outside the TEXT set.
pub(crate) fn display(value: &Value, pattern: &str) -> Option<String> {
    let end = pattern.rfind(['0', '%']).map_or(pattern.len(), |i| i + 1);
    let (body, unit) = match Format::parse(pattern) {
        Some(_) => (pattern, ""),
        None => pattern.split_at(end),
    };
    match (value, Format::parse(body)?) {
        (Value::Number(n), Format::Number(number)) => {
            Some(number.render(super::exact(n).ok()?) + unit)
        }
        (Value::String(s), Format::Date(date)) => {
            Some(calendar_date(s, mismatch).ok()?.format(date).to_string())
        }
        _ => None,
    }
}

pub(super) fn format(value: Scalar, format: Scalar) -> Result<Scalar> {
    let Scalar::Stored(Value::String(pattern)) = format else {
        return Err(mismatch());
    };
    let unsupported = || {
        Problem::unsupported(format!(
            "この値に対する TEXT の書式「{pattern}」は未対応です。"
        ))
    };
    let format = Format::parse(&pattern).ok_or_else(unsupported)?;
    let result = match (value, format) {
        (Scalar::Number(n), Format::Number(number)) => number.render(n),
        (Scalar::Number(_), Format::Date(_)) => return Err(unsupported()),
        (Scalar::Stored(Value::String(s)), format) => {
            let date = calendar_date(&s, mismatch)?;
            let Format::Date(pattern) = format else {
                return Err(unsupported());
            };
            date.format(pattern).to_string()
        }
        _ => return Err(mismatch()),
    };
    Ok(Scalar::Stored(Value::String(result)))
}

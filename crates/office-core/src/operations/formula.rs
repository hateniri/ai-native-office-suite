//! Read-only projection of same-row arithmetic in a table. Values are exact
//! rationals until returned as JSON decimals. Stored formula cells stay null.
use super::{Problem, Result};
use crate::{Column, Id, Row, TableSheet};
use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Signed, Zero};
use serde_json::{Number, Value};
use std::collections::{HashMap, HashSet};

const MAX_DECIMAL_DIGITS: usize = 4096;
const MAX_DEPTH: usize = 64;
type Scalar = Option<BigRational>;

fn invalid(reason: &str) -> Problem {
    Problem {
        code: "formula_error",
        location: String::new(),
        message: reason.into(),
    }
}
fn precision_limit() -> Problem {
    Problem::unsupported("行内演算の十進桁数の上限を超えています。")
}
fn exact(number: &Number) -> Result<BigRational> {
    let repr = number.to_string();
    let (mantissa, exponent) = repr.split_once(['E', 'e']).unwrap_or((&repr, "0"));
    let (whole, fractional) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let digits = format!("{whole}{fractional}");
    if digits.len() > MAX_DECIMAL_DIGITS {
        return Err(precision_limit());
    }
    let exponent: i32 = exponent.parse().map_err(|_| precision_limit())?;
    let shift = exponent
        .checked_sub(fractional.len() as i32)
        .ok_or_else(precision_limit)?;
    if shift.unsigned_abs() > MAX_DECIMAL_DIGITS as u32 {
        return Err(precision_limit());
    }
    let n: BigInt = digits.parse().map_err(|_| invalid("数値が不正です。"))?;
    let scale = BigInt::from(10u8).pow(shift.unsigned_abs());
    Ok(if shift < 0 {
        BigRational::new(n, scale)
    } else {
        BigRational::from_integer(n * scale)
    })
}
fn json_number(q: BigRational) -> Result<Value> {
    let mut denom = q.denom().clone();
    let mut places = 0;
    for factor in [2u8, 5] {
        let mut power = 0;
        while (&denom % factor).is_zero() {
            denom /= factor;
            power += 1;
            if power > MAX_DECIMAL_DIGITS {
                return Err(precision_limit());
            }
        }
        places = places.max(power);
    }
    if !denom.is_one() {
        return Err(Problem::unsupported("循環小数の丸め方式は未対応です。"));
    }
    let coefficient = (q * BigInt::from(10u8).pow(places as u32)).to_integer();
    let sign = if coefficient.is_negative() { "-" } else { "" };
    let mut digits = format!("{:0>width$}", coefficient.abs(), width = places + 1);
    if places != 0 {
        digits.insert(digits.len() - places, '.');
    }
    let n = format!("{sign}{digits}")
        .parse()
        .map_err(|_| invalid("計算結果を数値に変換できません。"))?;
    Ok(Value::Number(n))
}

struct RowValues<'a> {
    table: &'a TableSheet,
    row: &'a Row,
    cache: HashMap<Id, Scalar>,
    active: HashSet<Id>,
}
impl RowValues<'_> {
    fn value(&mut self, column: &Column) -> Result<Scalar> {
        if let Some(value) = self.cache.get(&column.id) {
            return Ok(value.clone());
        }
        if !column.is_computed() {
            return match self.row.cells.get(&column.id.to_string()) {
                None | Some(Value::Null) => Ok(None),
                Some(Value::Number(n)) => Ok(Some(exact(n)?)),
                _ => Err(invalid("数値以外のセルを算術式が参照しています。")),
            };
        }
        if !self.active.insert(column.id) {
            return Err(invalid("列の式が循環参照しています。"));
        }
        if self.active.len() > MAX_DEPTH {
            return Err(Problem::unsupported("列の参照の深さが上限を超えています。"));
        }
        let input = column
            .formula
            .as_deref()
            .and_then(|s| s.trim().strip_prefix('='))
            .ok_or_else(|| invalid("計算列には = で始まる式が必要です。"))?;
        let mut parser = Parser { input, row: self };
        let value = parser.expression(1, 0)?;
        if !parser.input.trim().is_empty() {
            return Err(Problem::unsupported(
                "行内の四則演算と同一表の列参照に対応しています。",
            ));
        }
        self.active.remove(&column.id);
        self.cache.insert(column.id, value.clone());
        Ok(value)
    }
}

struct Parser<'f, 'r, 't> {
    input: &'f str,
    row: &'r mut RowValues<'t>,
}
impl Parser<'_, '_, '_> {
    fn expression(&mut self, minimum: u8, depth: usize) -> Result<Scalar> {
        if depth >= MAX_DEPTH {
            return Err(Problem::unsupported("式の入れ子が深すぎます。"));
        }
        self.input = self.input.trim_start();
        let mut left = match self.input.as_bytes().first() {
            Some(b'+' | b'-') => {
                let negative = self.input.starts_with('-');
                self.input = &self.input[1..];
                self.expression(3, depth + 1)?
                    .map(|v| if negative { -v } else { v })
            }
            Some(b'(') => {
                self.input = &self.input[1..];
                let value = self.expression(1, depth + 1)?;
                self.input = self
                    .input
                    .trim_start()
                    .strip_prefix(')')
                    .ok_or_else(|| invalid("閉じ括弧がありません。"))?;
                value
            }
            Some(b'0'..=b'9') => {
                let literal = self
                    .input
                    .bytes()
                    .take_while(|b| b.is_ascii_digit() || *b == b'.')
                    .count();
                let mut end = literal;
                if self.input[end..].starts_with(['e', 'E']) {
                    end += 1;
                    if self.input[end..].starts_with(['+', '-']) {
                        end += 1;
                    }
                    end += self.input[end..]
                        .bytes()
                        .take_while(u8::is_ascii_digit)
                        .count();
                }
                let number = self.input[..end]
                    .parse()
                    .map_err(|_| invalid("数値が不正です。"))?;
                self.input = &self.input[end..];
                Some(exact(&number)?)
            }
            _ => {
                // Matching whole column names also permits spaces in names.
                let c = self
                    .row
                    .table
                    .columns
                    .iter()
                    .filter(|c| !c.name.is_empty() && self.input.starts_with(&c.name))
                    .max_by_key(|c| c.name.len())
                    .ok_or_else(|| {
                        if self.input.contains(['(', '.']) {
                            Problem::unsupported("関数と他シートの参照は未評価です。")
                        } else {
                            invalid("列参照または数値が必要です。")
                        }
                    })?;
                self.input = &self.input[c.name.len()..];
                self.row.value(c)?
            }
        };
        loop {
            self.input = self.input.trim_start();
            let Some(&op) = self.input.as_bytes().first() else {
                break;
            };
            let precedence = match op {
                b'+' | b'-' => 1,
                b'*' | b'/' => 2,
                _ => break,
            };
            if precedence < minimum {
                break;
            }
            self.input = &self.input[1..];
            let right = self.expression(precedence + 1, depth + 1)?;
            left = match (left, right) {
                (Some(a), Some(b)) => {
                    let result = match op {
                        b'+' => a + b,
                        b'-' => a - b,
                        b'*' => a * b,
                        _ if b.is_zero() => return Err(invalid("ゼロでは除算できません。")),
                        _ => a / b,
                    };
                    if result.numer().bits().max(result.denom().bits())
                        > (MAX_DECIMAL_DIGITS * 4) as u64
                    {
                        return Err(precision_limit());
                    }
                    Some(result)
                }
                _ => None,
            };
        }
        Ok(left)
    }
}

/// Build a view for filtering, sorting and paging. Each error identifies the
/// row and column, and a caller can still request the stored values and formula.
pub fn computed_rows(table: &TableSheet) -> Result<Vec<Row>> {
    let mut rows = Vec::with_capacity(table.rows.len());
    for row in &table.rows {
        let mut view = row.clone();
        let mut values = RowValues {
            table,
            row,
            cache: HashMap::new(),
            active: HashSet::new(),
        };
        for col in table.columns.iter().filter(|c| c.is_computed()) {
            let value = values
                .value(col)
                .and_then(|x| x.map(json_number).transpose())
                .map_err(|mut p| {
                    p.location = format!("/sheets/{}/rows/{}/cells/{}", table.id, row.id, col.id);
                    p
                })?;
            view.cells
                .insert(col.id.to_string(), value.unwrap_or(Value::Null));
        }
        rows.push(view);
    }
    Ok(rows)
}

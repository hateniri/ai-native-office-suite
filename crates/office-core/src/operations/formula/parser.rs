mod aggregate;
mod scalar;
mod text_format;
pub(crate) use text_format::display;

use super::*;
use num_traits::ToPrimitive;

pub(super) fn evaluate<'a>(
    formula: &str,
    evaluator: &mut Evaluator<'a>,
    scope: Scope<'a>,
) -> Result<Scalar> {
    let input = formula
        .trim()
        .strip_prefix('=')
        .ok_or_else(|| syntax("式は = で始めてください。"))?;
    evaluate_input(input, evaluator, scope, 0)
}
fn evaluate_input<'a>(
    input: &str,
    evaluator: &mut Evaluator<'a>,
    scope: Scope<'a>,
    depth: usize,
) -> Result<Scalar> {
    let mut p = Parser {
        input,
        evaluator,
        scope,
    };
    let value = p.comparison(depth)?;
    if !p.input.trim().is_empty() {
        return Err(syntax("式の末尾に余分な入力があります。"));
    }
    Ok(value)
}
fn syntax(message: &str) -> Problem {
    error("invalid_formula", message)
}
fn limit(q: BigRational) -> Result<Scalar> {
    if q.numer().bits().max(q.denom().bits()) > (decimal::MAX_DECIMAL_DIGITS * 4) as u64 {
        return Err(Problem::unsupported("演算の十進桁数の上限を超えています。"));
    }
    Ok(Scalar::Number(q))
}
struct Parser<'s, 'e, 'b> {
    input: &'s str,
    evaluator: &'e mut Evaluator<'b>,
    scope: Scope<'b>,
}
impl<'s> Parser<'s, '_, '_> {
    fn take(&mut self, c: char) -> bool {
        self.input = self.input.trim_start();
        if let Some(rest) = self.input.strip_prefix(c) {
            self.input = rest;
            true
        } else {
            false
        }
    }
    fn expect(&mut self, c: char) -> Result<()> {
        if self.take(c) {
            Ok(())
        } else {
            Err(error("invalid_formula", format!("式に {c} が必要です。")))
        }
    }
    fn name(&mut self) -> Result<&'s str> {
        self.input = self.input.trim_start();
        let end = self
            .input
            .find(['+', '-', '*', '/', '(', ')', ',', '"', '=', '<', '>'])
            .unwrap_or(self.input.len());
        let (raw, tail) = self.input.split_at(end);
        let name = raw.trim_end();
        if name.is_empty() {
            return Err(syntax("数値、名前またはセル参照が必要です。"));
        }
        self.input = tail;
        Ok(name)
    }
    fn string_literal(&mut self) -> Result<String> {
        let mut stream = serde_json::Deserializer::from_str(self.input).into_iter::<String>();
        let literal = stream
            .next()
            .and_then(|s| s.ok())
            .ok_or_else(|| syntax("文字列を二重引用符で閉じてください。"))?;
        self.input = &self.input[stream.byte_offset()..];
        Ok(literal)
    }
    fn literal_number(&mut self) -> Result<Scalar> {
        let mut n = self
            .input
            .bytes()
            .take_while(|c| c.is_ascii_digit() || *c == b'.')
            .count();
        if self.input[n..].starts_with(['e', 'E']) {
            n += 1;
            if self.input[n..].starts_with(['+', '-']) {
                n += 1;
            }
            n += self.input[n..]
                .bytes()
                .take_while(u8::is_ascii_digit)
                .count();
        }
        let (number, rest) = self.input.split_at(n);
        self.input = rest;
        Ok(Scalar::Number(exact(
            &number.parse().map_err(|_| syntax("数値が不正です。"))?,
        )?))
    }
    fn atom(&mut self, depth: usize) -> Result<Scalar> {
        if self.take('+') {
            return self.expression(3, depth + 1);
        }
        if self.take('-') {
            return Ok(match self.expression(3, depth + 1)?.numeric()? {
                Some(n) => Scalar::Number(-n),
                None => Scalar::Stored(Value::Null),
            });
        }
        if self.take('(') {
            let v = self.comparison(depth + 1)?;
            self.expect(')')?;
            return Ok(v);
        }
        if self.input.starts_with('"') {
            return Ok(Scalar::Stored(Value::String(self.string_literal()?)));
        }
        let named = |name: &str| {
            !name.is_empty()
                && self.input.strip_prefix(name).is_some_and(|tail| {
                    let tail = tail.trim_start();
                    tail.is_empty()
                        || tail.starts_with(['+', '-', '*', '/', ')', ',', '=', '<', '>'])
                })
        };
        if let Scope::Row(t, r) = self.scope
            && let Some(c) = t
                .columns
                .iter()
                .filter(|c| named(&c.name))
                .max_by_key(|c| c.name.len())
        {
            self.input = &self.input[c.name.len()..];
            return self.evaluator.row_value(
                t,
                r,
                column(t, &c.name).map_err(|_| reference(&c.name))?,
            );
        }
        if let Some(n) = self.evaluator.book.and_then(|b| {
            b.named_ranges
                .iter()
                .filter(|n| named(&n.name))
                .max_by_key(|n| n.name.len())
        }) {
            self.input = &self.input[n.name.len()..];
            return self.evaluator.named(&n.name);
        }
        if self
            .input
            .as_bytes()
            .first()
            .is_some_and(u8::is_ascii_digit)
        {
            return self.literal_number();
        }
        let name = self.name()?;
        if self.take('(') {
            return self.function(name, depth + 1);
        }
        match name {
            "true" => Ok(Scalar::Stored(Value::Bool(true))),
            "false" => Ok(Scalar::Stored(Value::Bool(false))),
            _ => self.evaluator.resolve(self.scope, name),
        }
    }
    fn expression(&mut self, minimum: u8, depth: usize) -> Result<Scalar> {
        if depth >= MAX_DEPTH {
            return Err(Problem::unsupported("式の入れ子が深すぎます。"));
        }
        let mut left = self.atom(depth)?;
        loop {
            self.input = self.input.trim_start();
            let Some(&op) = self.input.as_bytes().first() else {
                break;
            };
            let prec = match op {
                b'+' | b'-' => 1,
                b'*' | b'/' => 2,
                _ => break,
            };
            if prec < minimum {
                break;
            }
            self.input = &self.input[1..];
            let right = self.expression(prec + 1, depth + 1)?;
            left = match (left.numeric()?, right.numeric()?) {
                (Some(a), Some(b)) => limit(match op {
                    b'+' => a + b,
                    b'-' => a - b,
                    b'*' => a * b,
                    _ if b.is_zero() => {
                        return Err(error("div_by_zero", "ゼロでは除算できません。"));
                    }
                    _ => a / b,
                })?,
                _ => Scalar::Stored(Value::Null),
            };
        }
        Ok(left)
    }
    fn comparison(&mut self, depth: usize) -> Result<Scalar> {
        let left = self.expression(1, depth)?;
        self.input = self.input.trim_start();
        let Some(op) = ["<>", "<=", ">=", "=", "<", ">"]
            .into_iter()
            .find(|op| self.input.starts_with(op))
        else {
            return Ok(left);
        };
        self.input = &self.input[op.len()..];
        let right = self.expression(1, depth)?;
        let result = match op {
            "=" => left.equals(&right),
            "<>" => !left.equals(&right),
            _ => {
                let order = match (&left, &right) {
                    (Scalar::Number(a), Scalar::Number(b)) => a.cmp(b),
                    (Scalar::Stored(a), Scalar::Stored(b)) => match (cell_text(a), cell_text(b)) {
                        (Some(CellText::Filled(a)), Some(CellText::Filled(b))) => a.cmp(&b),
                        _ => return Err(mismatch()),
                    },
                    _ => return Err(mismatch()),
                };
                match op {
                    "<" => order.is_lt(),
                    "<=" => order.is_le(),
                    ">" => order.is_gt(),
                    _ => order.is_ge(),
                }
            }
        };
        Ok(Scalar::Stored(Value::Bool(result)))
    }
    /// Slice one argument without evaluating it, leaving the delimiter for the caller.
    fn argument_source(&mut self) -> Result<&'s str> {
        let mut nesting = 0;
        let mut quoted = false;
        let mut escaped = false;
        for (i, c) in self.input.char_indices() {
            if quoted {
                if escaped {
                    escaped = false;
                } else if c == '\\' {
                    escaped = true;
                } else if c == '"' {
                    quoted = false;
                }
            } else {
                match c {
                    '"' => quoted = true,
                    ',' | ')' if nesting == 0 => {
                        let (arm, rest) = self.input.split_at(i);
                        if arm.trim().is_empty() {
                            return Err(syntax("引数に式を指定してください。"));
                        }
                        self.input = rest;
                        return Ok(arm);
                    }
                    '(' => nesting += 1,
                    ')' => nesting -= 1,
                    _ => {}
                }
            }
        }
        Err(syntax("引数または閉じ括弧が不足しています。"))
    }
    fn function(&mut self, name: &str, depth: usize) -> Result<Scalar> {
        let op = name.to_ascii_uppercase();
        let v = match op.as_str() {
            "IF" => {
                let Scalar::Stored(Value::Bool(test)) = self.comparison(depth)? else {
                    return Err(mismatch());
                };
                self.expect(',')?;
                let yes = self.argument_source()?;
                self.expect(',')?;
                let no = self.argument_source()?;
                evaluate_input(
                    if test { yes } else { no },
                    self.evaluator,
                    self.scope,
                    depth,
                )?
            }
            "IFERROR" => {
                let first = self.argument_source()?;
                self.expect(',')?;
                let fallback = self.argument_source()?;
                match evaluate_input(first, self.evaluator, self.scope, depth) {
                    Err(e) if e.code == "formula_error" => {
                        evaluate_input(fallback, self.evaluator, self.scope, depth)?
                    }
                    result => result?,
                }
            }
            "SUM" | "AVERAGE" | "COUNT" | "COUNTA" | "MIN" | "MAX" => self.column_aggregate(&op)?,
            "COUNTIF" | "SUMIF" | "COUNTIFS" | "SUMIFS" => self.aggregate(&op, depth)?,
            "AND" | "OR" | "NOT" => self.logical(&op, depth)?,
            "LOOKUP" => self.lookup(depth)?,
            "ABS" | "INT" => match self.comparison(depth)?.numeric()? {
                Some(n) => limit(if op == "ABS" { n.abs() } else { n.floor() })?,
                None => Scalar::Stored(Value::Null),
            },
            "LEFT" | "RIGHT" | "MID" | "LEN" | "CONCAT" => self.text_function(&op, depth)?,
            "TEXT" => {
                let value = self.argument_source()?;
                self.expect(',')?;
                let format = self.argument_source()?;
                self.expect(')')?;
                return text_format::format(
                    evaluate_input(value, self.evaluator, self.scope, depth)?,
                    evaluate_input(format, self.evaluator, self.scope, depth)?,
                );
            }
            "DATE" => self.date(depth)?,
            "TODAY" => self.evaluator.today(),
            "EOMONTH" => self.end_of_month(depth)?,
            "ROUND" | "ROUNDDOWN" | "ROUNDUP" => {
                let n = self.expression(1, depth)?.numeric()?.ok_or_else(mismatch)?;
                self.expect(',')?;
                let scale = self
                    .expression(1, depth)?
                    .numeric()?
                    .filter(|d| d.is_integer())
                    .and_then(|d| d.to_integer().to_i32())
                    .filter(|d| d.unsigned_abs() <= decimal::MAX_DECIMAL_DIGITS as u32)
                    .ok_or_else(|| syntax("丸め桁には範囲内の整数が必要です。"))?;
                let power = BigRational::from_integer(BigInt::from(10u8).pow(scale.unsigned_abs()));
                let factor = if scale < 0 { power.recip() } else { power };
                let method = match op.as_str() {
                    "ROUND" => Rounding::Nearest,
                    "ROUNDUP" => Rounding::Up,
                    _ => Rounding::Down,
                };
                limit(BigRational::from_integer(method.integer(&(n * &factor))) / factor)?
            }
            _ => {
                return Err(Problem::unsupported(format!(
                    "関数 {name} には対応していません。"
                )));
            }
        };
        self.expect(')')?;
        Ok(v)
    }
}

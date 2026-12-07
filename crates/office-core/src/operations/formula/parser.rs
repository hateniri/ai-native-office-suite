use super::range::{Criterion, LayoutRange};
use super::*;
use num_traits::ToPrimitive;

const RANGE_DELIMITERS: &[char] = &[',', '(', ')'];
const COMPARISONS: [(&str, Comparison); 6] = [
    ("<>", Comparison::NotEqual),
    ("<=", Comparison::Ordered(Ordering::is_le)),
    (">=", Comparison::Ordered(Ordering::is_ge)),
    ("=", Comparison::Equal),
    ("<", Comparison::Ordered(Ordering::is_lt)),
    (">", Comparison::Ordered(Ordering::is_gt)),
];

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
fn numeric_column(c: &Column) -> bool {
    matches!(c.column_type.as_str(), "number" | "currency" | "formula")
}

fn append_text(text: &mut String, suffix: &str) -> Result<()> {
    // Excel cells hold at most 32,767 UTF-16 units. Also bound the growth of
    // chained references before caching each intermediate concatenation.
    const MAX_UNITS: usize = 32_767;
    if text.len().saturating_add(suffix.len()) > MAX_UNITS
        && text.encode_utf16().count() + suffix.encode_utf16().count() > MAX_UNITS
    {
        return Err(Problem::unsupported(
            "連結結果が文字数の上限を超えています。",
        ));
    }
    text.push_str(suffix);
    Ok(())
}

fn text_index(value: Scalar) -> Result<usize> {
    let n = value.numeric()?.unwrap_or_default();
    if n.is_negative() {
        return Err(error(
            "invalid_argument",
            "文字位置と文字数には負の数を指定できません。",
        ));
    }
    Ok(n.to_integer().to_usize().unwrap_or(usize::MAX))
}
fn criterion_type(c: &Column, test: &Scalar) -> bool {
    match test {
        Scalar::Number(_) | Scalar::Stored(Value::Null) => numeric_column(c),
        Scalar::Stored(Value::Bool(_)) => c.column_type == "bool",
        Scalar::Stored(Value::String(_)) => matches!(
            c.column_type.as_str(),
            "text" | "enum" | "date" | "datetime" | "link" | "attachment"
        ),
        _ => false,
    }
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
    fn name(&mut self, delimiters: &[char]) -> Result<&'s str> {
        self.input = self.input.trim_start();
        let end = self.input.find(delimiters).unwrap_or(self.input.len());
        let (raw, tail) = self.input.split_at(end);
        let name = raw.trim_end();
        if name.is_empty() {
            return Err(syntax("数値、名前またはセル参照が必要です。"));
        }
        self.input = tail;
        Ok(name)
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
    fn literal_text(&mut self) -> Result<Scalar> {
        let mut text = String::new();
        loop {
            let mut stream = serde_json::Deserializer::from_str(self.input).into_iter::<String>();
            let part = stream
                .next()
                .and_then(|s| s.ok())
                .ok_or_else(|| syntax("文字列を二重引用符で閉じてください。"))?;
            text.push_str(&part);
            self.input = &self.input[stream.byte_offset()..];
            if !self.input.starts_with('"') {
                return Ok(Scalar::Stored(Value::String(text)));
            }
            // Adjacent quoted segments encode a literal double quote in Excel.
            text.push('"');
        }
    }
    fn atom(&mut self, depth: usize) -> Result<Scalar> {
        if self.take('+') {
            return self.expression(4, depth + 1);
        }
        if self.take('-') {
            return Ok(match self.expression(4, depth + 1)?.numeric()? {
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
            return self.literal_text();
        }
        let named = |name: &str| {
            !name.is_empty()
                && self.input.strip_prefix(name).is_some_and(|tail| {
                    let tail = tail.trim_start();
                    tail.is_empty()
                        || tail.starts_with(['+', '-', '*', '/', ')', ',', '=', '&', '>', '<'])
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
        let name = self.name(&['+', '-', '*', '/', '(', ')', ',', '"', '=', '&', '>', '<'])?;
        if self.take('(') {
            return self.function(name, depth + 1);
        }
        if name.eq_ignore_ascii_case("TRUE") {
            Ok(Scalar::Stored(Value::Bool(true)))
        } else if name.eq_ignore_ascii_case("FALSE") {
            Ok(Scalar::Stored(Value::Bool(false)))
        } else {
            self.evaluator.resolve(self.scope, name)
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
                b'&' => 1,
                b'+' | b'-' => 2,
                b'*' | b'/' => 3,
                _ => break,
            };
            if prec < minimum {
                break;
            }
            self.input = &self.input[1..];
            let right = self.expression(prec + 1, depth + 1)?;
            if op == b'&' {
                let mut text = left.into_text()?;
                append_text(&mut text, &right.into_text()?)?;
                left = Scalar::Stored(Value::String(text));
                continue;
            }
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
        for (operator, comparison) in COMPARISONS {
            if let Some(rest) = self.input.strip_prefix(operator) {
                self.input = rest;
                let a = left.into_comparison_value()?;
                let b = self.expression(1, depth)?.into_comparison_value()?;
                return Ok(Scalar::Stored(Value::Bool(comparison.test(&a, &b)?)));
            }
        }
        Ok(left)
    }
    /// Locate an IF arm without evaluating the unselected expression.
    fn arm(&mut self) -> Result<&'s str> {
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
                            return Err(syntax("IF の返す値を指定してください。"));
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
        Err(syntax("IF の引数または閉じ括弧が不足しています。"))
    }
    fn function(&mut self, name: &str, depth: usize) -> Result<Scalar> {
        let op = name.to_ascii_uppercase();
        let v = match op.as_str() {
            "IF" => {
                let Scalar::Stored(Value::Bool(test)) = self.comparison(depth)? else {
                    return Err(mismatch());
                };
                self.expect(',')?;
                let yes = self.arm()?;
                self.expect(',')?;
                let no = self.arm()?;
                evaluate_input(
                    if test { yes } else { no },
                    self.evaluator,
                    self.scope,
                    depth,
                )?
            }
            "CONCATENATE" => {
                let mut text = String::new();
                loop {
                    append_text(&mut text, &self.comparison(depth)?.into_text()?)?;
                    if !self.take(',') {
                        break;
                    }
                }
                Scalar::Stored(Value::String(text))
            }
            "LEFT" | "MID" | "RIGHT" => self.substring(&op, depth)?,
            "SUM" | "COUNTA" | "COUNTIF" | "SUMIF" => self.aggregate(&op, depth)?,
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
            _ => return Err(Problem::unsupported(format!("関数 {name} は未評価です。"))),
        };
        self.expect(')')?;
        Ok(v)
    }
    fn substring(&mut self, op: &str, depth: usize) -> Result<Scalar> {
        let text = self.comparison(depth)?.into_text()?;
        let mut start = 0;
        let count = if op == "MID" {
            self.expect(',')?;
            start = text_index(self.comparison(depth)?)?
                .checked_sub(1)
                .ok_or_else(|| error("invalid_argument", "MID の開始位置は1以上です。"))?;
            self.expect(',')?;
            text_index(self.comparison(depth)?)?
        } else if self.take(',') {
            text_index(self.comparison(depth)?)?
        } else {
            1
        };
        if op == "RIGHT" {
            start = text.chars().count().saturating_sub(count);
        }
        Ok(Scalar::Stored(Value::String(
            text.chars().skip(start).take(count).collect(),
        )))
    }
    fn aggregate(&mut self, op: &str, depth: usize) -> Result<Scalar> {
        let first = self.name(RANGE_DELIMITERS)?;
        let start = first
            .split_once(':')
            .map_or(first, |(start, _)| start.trim());
        if let Scope::Layout(sheet) = self.scope
            && range::address(start).is_ok()
        {
            let range = LayoutRange::new(sheet, first)?;
            if matches!(op, "SUM" | "COUNTA") {
                let mut total = range.total(self.evaluator, op)?;
                while self.take(',') {
                    total += LayoutRange::new(sheet, self.name(RANGE_DELIMITERS)?)?
                        .total(self.evaluator, op)?;
                }
                return limit(total);
            }
            self.expect(',')?;
            let test = Criterion::new(self.comparison(depth)?, op)?;
            let explicit_sum;
            let sum = match op {
                "COUNTIF" => None,
                _ if self.take(',') => {
                    explicit_sum = LayoutRange::new(sheet, self.name(RANGE_DELIMITERS)?)?;
                    Some(&explicit_sum)
                }
                _ => Some(&range),
            };
            return limit(range.conditional(self.evaluator, &test, sum)?);
        }
        self.table_aggregate(op, first, depth)
    }
    fn table_aggregate(&mut self, op: &str, first: &str, depth: usize) -> Result<Scalar> {
        let (t, col) = self.evaluator.range_column(self.scope, first)?;
        if op == "COUNTA" {
            let mut count = 0usize;
            for row in &t.rows {
                let v = self.evaluator.row_value(t, row, col)?;
                if col.is_computed() || v != Scalar::Stored(Value::Null) {
                    count += 1;
                }
            }
            return limit(BigRational::from_integer(count.into()));
        }
        let mut criterion = None;
        let mut sum = col;
        if op != "SUM" {
            self.expect(',')?;
            let test = self.comparison(depth)?;
            if !criterion_type(col, &test) {
                return Err(mismatch());
            }
            criterion = Some(Criterion::new(test, op)?);
            if op == "SUMIF" {
                self.expect(',')?;
                let last = self.name(RANGE_DELIMITERS)?;
                let (other, c) = self.evaluator.range_column(self.scope, last)?;
                if t.id != other.id {
                    return Err(error(
                        "range_mismatch",
                        "条件列と集計列は同じ明細表で指定してください。",
                    ));
                }
                sum = c;
            }
        }
        if op != "COUNTIF" && !numeric_column(sum) {
            return Err(mismatch());
        }
        let mut total = BigRational::zero();
        for r in &t.rows {
            if let Some(test) = &criterion {
                let v = self.evaluator.row_value(t, r, col)?;
                if v != Scalar::Stored(Value::Null) && !criterion_type(col, &v) {
                    return Err(mismatch());
                }
                if !test.matches(v)? {
                    continue;
                }
            }
            if op == "COUNTIF" {
                total += BigInt::from(1);
            } else if let Some(v) = self.evaluator.row_value(t, r, sum)?.numeric()? {
                total += v;
            }
        }
        limit(total)
    }
}

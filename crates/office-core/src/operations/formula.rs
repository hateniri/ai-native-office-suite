//! Calculated views of a workbook. Stored formulas, values and row order are untouched.
mod collation;
mod decimal;
mod parser;
mod range;
use super::{CellText, Problem, Result, cell_address, cell_text, column, find_sheet};
use crate::{Cell, Column, Id, LayoutSheet, Row, Sheet, SheetFile, TableSheet};
pub(crate) use decimal::exact;
use decimal::json_number;
use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{Signed, Zero};
use serde_json::Value;
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

const MAX_DEPTH: usize = 64;

fn error(kind: &'static str, reason: impl ToString) -> Problem {
    Problem {
        code: "formula_error",
        kind: Some(kind),
        location: String::new(),
        message: reason.to_string(),
    }
}
fn reference(name: &str) -> Problem {
    error(
        "unresolved_reference",
        format!("参照先を特定できません: {name}"),
    )
}
fn mismatch() -> Problem {
    error("type_mismatch", "式の引数または参照先の型が一致しません。")
}

#[derive(Clone, PartialEq)]
enum Scalar {
    Number(BigRational),
    Stored(Value),
}
impl Scalar {
    fn into_comparison_value(self) -> Result<ComparisonValue> {
        Ok(match self {
            Self::Stored(Value::Null) => ComparisonValue::Blank,
            Self::Number(n) => ComparisonValue::Number(n),
            Self::Stored(Value::Bool(b)) => ComparisonValue::Bool(b),
            text => ComparisonValue::Text(text.into_text()?),
        })
    }
    fn into_text(self) -> Result<String> {
        match self {
            Self::Number(n) => Ok(json_number(n)?.to_string()),
            Self::Stored(Value::String(s)) => Ok(s),
            Self::Stored(Value::Null) => Ok(String::new()),
            Self::Stored(Value::Bool(b)) => Ok(if b { "TRUE" } else { "FALSE" }.into()),
            Self::Stored(v) => match cell_text(&v) {
                Some(CellText::Filled(s)) => Ok(s),
                _ => Err(mismatch()),
            },
        }
    }
    fn read(v: &Value) -> Result<Self> {
        match v {
            Value::Number(n) => Ok(Self::Number(exact(n)?)),
            v => Ok(Self::Stored(v.clone())),
        }
    }
    fn json(self) -> Result<Value> {
        match self {
            Self::Number(q) => json_number(q),
            Self::Stored(v) => Ok(v),
        }
    }
    fn numeric(self) -> Result<Option<BigRational>> {
        match self {
            Self::Number(n) => Ok(Some(n)),
            Self::Stored(Value::Null) => Ok(None),
            _ => Err(mismatch()),
        }
    }
}

enum ComparisonValue {
    Blank,
    Number(BigRational),
    Text(String),
    Bool(bool),
}

#[derive(Clone, Copy)]
enum Comparison {
    Equal,
    NotEqual,
    Ordered(fn(Ordering) -> bool),
}

impl Comparison {
    fn accepts(self, ordering: Ordering) -> bool {
        match self {
            Self::Equal => ordering.is_eq(),
            Self::NotEqual => ordering.is_ne(),
            Self::Ordered(test) => test(ordering),
        }
    }

    fn text(self, left: &str, right: &str) -> Result<bool> {
        let folded_left = collation::fold(left)?;
        let folded_right = collation::fold(right)?;
        if matches!(self, Self::Ordered(_))
            && !left
                .bytes()
                .chain(right.bytes())
                .all(|b| b.is_ascii_alphanumeric())
        {
            return Err(Problem::unsupported(
                "ASCII 英数字以外を含む文字列の大小比較に必要な Excel の照合順は未対応です。",
            ));
        }
        Ok(self.accepts(folded_left.cmp(&folded_right)))
    }

    // A blank takes its peer's type, so formula equality is pairwise:
    // 0 = blank and blank = "", while 0 and "" have different types.
    fn test(self, left: &ComparisonValue, right: &ComparisonValue) -> Result<bool> {
        use ComparisonValue::*;
        let ordering = match (left, right) {
            (Blank, Blank) => Ordering::Equal,
            (Blank, Number(n)) => BigRational::zero().cmp(n),
            (Number(n), Blank) => n.cmp(&BigRational::zero()),
            (Blank, Text(s)) => return self.text("", s),
            (Text(s), Blank) => return self.text(s, ""),
            (Blank, Bool(b)) => false.cmp(b),
            (Bool(b), Blank) => b.cmp(&false),
            (Number(a), Number(b)) => a.cmp(b),
            (Text(a), Text(b)) => return self.text(a, b),
            (Bool(a), Bool(b)) => a.cmp(b),
            (Number(_), Text(_) | Bool(_)) | (Text(_), Bool(_)) => Ordering::Less,
            (Text(_) | Bool(_), Number(_)) | (Bool(_), Text(_)) => Ordering::Greater,
        };
        Ok(self.accepts(ordering))
    }
}

#[derive(Clone, Copy)]
pub(crate) enum Rounding {
    Down,
    Up,
    Nearest,
}
impl Rounding {
    pub(crate) fn integer(self, q: &BigRational) -> BigInt {
        match self {
            Self::Down => q.to_integer(),
            Self::Up if q.is_negative() => q.floor().to_integer(),
            Self::Up => q.ceil().to_integer(),
            Self::Nearest => q.round().to_integer(),
        }
    }
}

#[derive(Clone, Hash, Eq, PartialEq)]
enum Key {
    Table(Id, Id, Id),
    Layout(Id, String),
}
impl Key {
    fn location(&self) -> String {
        match self {
            Self::Table(s, r, c) => format!("/sheets/{s}/rows/{r}/cells/{c}"),
            Self::Layout(s, c) => format!("/sheets/{s}/cells/{c}"),
        }
    }
}
#[derive(Clone, Copy)]
enum Scope<'a> {
    Row(&'a TableSheet, &'a Row),
    Layout(&'a LayoutSheet),
}

pub struct Evaluator<'a> {
    book: Option<&'a SheetFile>,
    // None marks a formula that cannot produce a stored layout value during a check.
    cache: HashMap<Key, Option<Scalar>>,
    active: HashSet<Key>,
}
impl<'a> Evaluator<'a> {
    /// Verify a stored result, preserving its type and the case of its displayed text.
    pub fn values_equal(left: &Value, right: &Value) -> Result<bool> {
        let left = Scalar::read(left)?;
        let right = Scalar::read(right)?;
        if let (Scalar::Stored(a), Scalar::Stored(b)) = (&left, &right)
            && (a.is_array() || b.is_array())
        {
            return Ok(matches!((cell_text(a), cell_text(b)),
                (Some(CellText::Filled(a)), Some(CellText::Filled(b))) if a == b));
        }
        Ok(left == right)
    }

    pub fn new(book: &'a SheetFile) -> Self {
        Self::with_book(Some(book))
    }

    /// Start a fresh check in which references to these failed layout formulas
    /// remain unevaluated, including rationals that cannot be returned as JSON.
    pub fn excluding_layout_cells(
        book: &'a SheetFile,
        failed: impl IntoIterator<Item = (&'a LayoutSheet, &'a Cell)>,
    ) -> Self {
        let mut evaluator = Self::new(book);
        for (sheet, cell) in failed {
            evaluator.cache.insert(
                Key::Layout(sheet.id, cell.reference.to_ascii_uppercase()),
                None,
            );
        }
        evaluator
    }

    fn with_book(book: Option<&'a SheetFile>) -> Self {
        Self {
            book,
            cache: HashMap::new(),
            active: HashSet::new(),
        }
    }

    fn formula(&mut self, key: &Key, scope: Scope<'a>, formula: &str) -> Result<Scalar> {
        if let Some(cached) = self.cache.get(key) {
            return cached.clone().ok_or_else(|| Problem {
                code: "unevaluated_reference",
                kind: None,
                location: key.location(),
                message: "A referenced formula cannot produce a layout cell value.".into(),
            });
        }
        if self.active.len() >= MAX_DEPTH {
            return Err(Problem::unsupported("参照の深さが上限を超えています。"));
        }
        if !self.active.insert(key.clone()) {
            return Err(error("circular_reference", "式が循環参照しています。"));
        }
        let result = parser::evaluate(formula, self, scope);
        self.active.remove(key);
        match result {
            Ok(value) => {
                self.cache.insert(key.clone(), Some(value.clone()));
                Ok(value)
            }
            Err(mut e) => {
                if e.location.is_empty() || e.location == "/" {
                    e.location = key.location();
                }
                Err(e)
            }
        }
    }
    fn row_value(&mut self, t: &'a TableSheet, row: &'a Row, col: &'a Column) -> Result<Scalar> {
        if col.is_computed() {
            self.formula(
                &Key::Table(t.id, row.id, col.id),
                Scope::Row(t, row),
                col.formula.as_deref().unwrap_or(""),
            )
        } else {
            Scalar::read(row.cells.get(&col.id.to_string()).unwrap_or(&Value::Null))
        }
    }
    fn layout_value(&mut self, s: &'a LayoutSheet, c: &'a Cell) -> Result<Scalar> {
        match c.formula() {
            Some(f) => self.formula(
                &Key::Layout(s.id, c.reference.to_ascii_uppercase()),
                Scope::Layout(s),
                f,
            ),
            None => Scalar::read(&c.value),
        }
    }
    fn named(&mut self, name: &str) -> Result<Scalar> {
        let book = self.book.ok_or_else(|| reference(name))?;
        let mut entries = book.named_ranges.iter().filter(|n| n.name == name);
        let n = entries.next().ok_or_else(|| reference(name))?;
        if entries.next().is_some() {
            return Err(reference(name));
        }
        match (&n.value, &n.target) {
            (Some(v), None) => Scalar::read(v),
            (None, Some(t)) => {
                let Sheet::Layout(s) =
                    find_sheet(book, &t.sheet).map_err(|_| reference(&t.sheet))?
                else {
                    return Err(mismatch());
                };
                self.address(s, &t.range)
            }
            _ => Err(reference(name)),
        }
    }
    fn address(&mut self, s: &'a LayoutSheet, name: &str) -> Result<Scalar> {
        let address = range::a1(name)?;
        let (x, y) = cell_address(&address).map_err(|_| reference(name))?;
        if x > s.grid.columns || y > s.grid.rows {
            return Err(reference(name));
        }
        let mut cells = s
            .cells
            .iter()
            .filter(|c| c.reference.eq_ignore_ascii_case(&address));
        let Some(c) = cells.next() else {
            return Ok(Scalar::Stored(Value::Null));
        };
        if cells.next().is_some() {
            return Err(reference(name));
        }
        self.layout_value(s, c)
    }
    fn resolve(&mut self, scope: Scope<'a>, name: &str) -> Result<Scalar> {
        if let Scope::Row(t, r) = scope
            && t.columns.iter().any(|c| c.name == name)
        {
            return self.row_value(t, r, column(t, name).map_err(|_| reference(name))?);
        }
        if let Some((sheet, addr)) = name.rsplit_once('.') {
            let book = self.book.ok_or_else(|| reference(sheet))?;
            return match find_sheet(book, sheet).map_err(|_| reference(sheet))? {
                Sheet::Layout(s) => self.address(s, addr),
                _ => Err(reference(name)),
            };
        }
        if let Scope::Layout(s) = scope
            && range::address(name).is_ok()
        {
            return self.address(s, name);
        }
        self.named(name)
    }
    fn range_column(&self, scope: Scope<'a>, name: &str) -> Result<(&'a TableSheet, &'a Column)> {
        let (t, c) = if let Some((sheet, c)) = name.rsplit_once('.') {
            let book = self.book;
            let table = match (book, scope) {
                (Some(b), _) => match find_sheet(b, sheet).map_err(|_| reference(sheet))? {
                    Sheet::Table(t) => t,
                    _ => return Err(mismatch()),
                },
                (None, Scope::Row(t, _)) if t.name == sheet => t,
                _ => return Err(reference(name)),
            };
            (table, c)
        } else if let Scope::Row(t, _) = scope {
            (t, name)
        } else {
            return Err(reference(name));
        };
        Ok((t, column(t, c).map_err(|_| reference(name))?))
    }
    pub fn named_value(&mut self, name: &str) -> Result<Value> {
        self.named(name)?.json()
    }
    pub fn table_cell(&mut self, t: &'a TableSheet, row: &'a Row, c: &'a Column) -> Result<Value> {
        if !c.is_computed() {
            return Ok(row
                .cells
                .get(&c.id.to_string())
                .cloned()
                .unwrap_or(Value::Null));
        }
        self.row_value(t, row, c)
            .and_then(Scalar::json)
            .map_err(|mut e| {
                if e.location.is_empty() || e.location == "/" {
                    e.location = Key::Table(t.id, row.id, c.id).location();
                }
                e
            })
    }
    pub fn layout_cell(&mut self, s: &'a LayoutSheet, c: &'a Cell) -> Result<Value> {
        if c.formula().is_none() {
            return Ok(c.value.clone());
        }
        self.layout_value(s, c)
            .and_then(Scalar::json)
            .map_err(|mut e| {
                if e.location.is_empty() || e.location == "/" {
                    e.location = Key::Layout(s.id, c.reference.clone()).location();
                }
                e
            })
    }
    pub fn rows(&mut self, t: &'a TableSheet) -> Result<Vec<Row>> {
        t.rows
            .iter()
            .map(|row| {
                let mut v = row.clone();
                for col in t.columns.iter().filter(|c| c.is_computed()) {
                    v.cells
                        .insert(col.id.to_string(), self.table_cell(t, row, col)?);
                }
                Ok(v)
            })
            .collect()
    }
}

/// A single-table caller can evaluate row-local expressions without a workbook.
pub fn computed_rows(table: &TableSheet) -> Result<Vec<Row>> {
    Evaluator::with_book(None).rows(table)
}

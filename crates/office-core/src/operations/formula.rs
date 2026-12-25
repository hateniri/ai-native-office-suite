//! Calculated views of a workbook. Stored formulas, values and row order are untouched.
mod decimal;
pub(crate) use decimal::exact as exact_number;
mod parser;
use super::{CellText, Problem, Result, cell_address, cell_text, column, find_sheet};
use crate::{Cell, Column, Id, LayoutSheet, Row, Sheet, SheetFile, TableSheet};
use chrono::{Local, NaiveDate};
pub(crate) use decimal::exact;
use decimal::json_number;
use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{Signed, Zero};
use serde_json::Value;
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
    fn equals(&self, other: &Self) -> bool {
        // Layout formulas can refer to the same printed label as invoice-jp,
        // for example IF(B6="切り捨て", ...) when B6 contains styled text.
        if let (Self::Stored(a), Self::Stored(b)) = (self, other)
            && (a.is_array() || b.is_array())
        {
            return matches!((cell_text(a), cell_text(b)),
                (Some(CellText::Filled(left)), Some(CellText::Filled(right))) if left == right);
        }
        self == other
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

#[derive(Clone, Copy, Hash, Eq, PartialEq)]
enum ColumnAggregate {
    Sum,
    Average,
    Min,
    Max,
    CountA,
}

pub struct Evaluator<'a> {
    book: Option<&'a SheetFile>,
    cache: HashMap<Key, Scalar>,
    column_totals: HashMap<(Id, Id, ColumnAggregate), Scalar>,
    active: HashSet<Key>,
    saw_cycle: bool,
    local_date: fn() -> NaiveDate,
    evaluation_date: Option<NaiveDate>,
}
impl<'a> Evaluator<'a> {
    pub fn new(book: &'a SheetFile) -> Self {
        Self::with_book(Some(book))
    }
    fn with_book(book: Option<&'a SheetFile>) -> Self {
        Self {
            book,
            cache: HashMap::new(),
            column_totals: HashMap::new(),
            active: HashSet::new(),
            saw_cycle: false,
            local_date: || Local::now().date_naive(),
            evaluation_date: None,
        }
    }

    fn today(&mut self) -> Scalar {
        let date = self.evaluation_date.get_or_insert_with(self.local_date);
        Scalar::Stored(Value::String(date.to_string()))
    }

    // IFERROR can turn a cycle into a value that depends on the active root.
    // A later root can also be evaluated on a different local date.
    fn cacheable(&self) -> bool {
        !self.saw_cycle && self.evaluation_date.is_none()
    }

    fn formula(&mut self, key: &Key, scope: Scope<'a>, formula: &str) -> Result<Scalar> {
        if let Some(cached) = self.cache.get(key) {
            return Ok(cached.clone());
        }
        if self.active.is_empty() {
            self.saw_cycle = false;
            self.evaluation_date = None;
        }
        if self.active.len() >= MAX_DEPTH {
            return Err(Problem::unsupported("参照の深さが上限を超えています。"));
        }
        if !self.active.insert(key.clone()) {
            self.saw_cycle = true;
            return Err(error("circular_reference", "式が循環参照しています。"));
        }
        let result = parser::evaluate(formula, self, scope);
        self.active.remove(key);
        match result {
            Ok(value) => {
                if self.cacheable() {
                    self.cache.insert(key.clone(), value.clone());
                }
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
        match c.value.as_str().filter(|v| v.trim_start().starts_with('=')) {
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
        let (x, y) = cell_address(name).map_err(|_| reference(name))?;
        if x > s.grid.columns || y > s.grid.rows {
            return Err(reference(name));
        }
        let mut cells = s
            .cells
            .iter()
            .filter(|c| c.reference.eq_ignore_ascii_case(name));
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
            && cell_address(name).is_ok()
        {
            return self.address(s, name);
        }
        self.named(name)
    }
    fn table(&self, scope: Scope<'a>, sheet: &str) -> Result<&'a TableSheet> {
        match (self.book, scope) {
            (Some(book), _) => match find_sheet(book, sheet).map_err(|_| reference(sheet))? {
                Sheet::Table(t) => Ok(t),
                _ => Err(mismatch()),
            },
            (None, Scope::Row(t, _)) if t.name == sheet => Ok(t),
            _ => Err(reference(sheet)),
        }
    }
    fn range_column(&self, scope: Scope<'a>, name: &str) -> Result<(&'a TableSheet, &'a Column)> {
        let (t, c) = if let Some((sheet, c)) = name.rsplit_once('.') {
            (self.table(scope, sheet)?, c)
        } else if let Scope::Row(t, _) = scope {
            (t, name)
        } else {
            return Err(reference(name));
        };
        Ok((t, column(t, c).map_err(|_| reference(name))?))
    }
    /// Only stored cells can contribute to these aggregates. A sparse, very
    /// large rectangle must not allocate or enumerate its empty intersections.
    fn layout_range(
        &self,
        scope: Scope<'a>,
        name: &str,
    ) -> Result<Option<(&'a LayoutSheet, Vec<&'a Cell>)>> {
        let mut entries = self
            .book
            .into_iter()
            .flat_map(|b| &b.named_ranges)
            .filter(|r| r.name == name);
        let named = entries.next();
        if entries.next().is_some() {
            return Err(reference(name));
        }
        let (sheet, range) = if let Some(named) = named {
            let Some(target) = &named.target else {
                return Ok(None);
            };
            (Some(target.sheet.as_str()), target.range.as_str())
        } else if let Some((sheet, range)) = name.rsplit_once('.') {
            (Some(sheet), range)
        } else {
            (None, name)
        };
        let (first, last) = range.split_once(':').unwrap_or((range, range));
        let Ok((x, y)) = cell_address(first.trim()) else {
            return Ok(None);
        };
        let (xx, yy) = cell_address(last.trim()).map_err(|_| reference(name))?;
        let layout = match (sheet, scope) {
            (None, Scope::Layout(l)) => l,
            (Some(sheet), _) => match find_sheet(self.book.ok_or_else(|| reference(sheet))?, sheet)
            {
                Ok(Sheet::Layout(l)) => l,
                _ => return Err(reference(name)),
            },
            _ => return Ok(None),
        };
        if x > xx || y > yy || xx > layout.grid.columns || yy > layout.grid.rows {
            return Err(reference(name));
        }
        let mut cells = Vec::new();
        for cell in &layout.cells {
            if let Ok((col, row)) = cell_address(&cell.reference)
                && (x..=xx).contains(&col)
                && (y..=yy).contains(&row)
            {
                cells.push(((row, col), cell));
            }
        }
        cells.sort_unstable_by_key(|(pos, _)| *pos);
        if cells.windows(2).any(|pair| pair[0].0 == pair[1].0) {
            return Err(reference(name));
        }
        Ok(Some((
            layout,
            cells.into_iter().map(|(_, cell)| cell).collect(),
        )))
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
        if !c
            .value
            .as_str()
            .is_some_and(|v| v.trim_start().starts_with('='))
        {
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

/// Apply a column or cell `format` to a value for display. See FORMAT_SPEC 4.5 for
/// the accepted patterns; None means that the plain value should be shown.
pub fn display_text(value: &Value, pattern: &str) -> Option<String> {
    parser::display(value, pattern)
}

/// A single-table caller can evaluate row-local expressions without a workbook.
pub fn computed_rows(table: &TableSheet) -> Result<Vec<Row>> {
    Evaluator::with_book(None).rows(table)
}

#[cfg(test)]
mod column_aggregate_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn today_and_dependent_cells_follow_the_date_on_a_later_read() {
        let sheet: LayoutSheet = serde_json::from_value(json!({
            "id":"01J9Z3K7Q8M2N4P6R8T0V2X402", "kind":"layout", "name":"日付",
            "grid":{"columns":1,"rows":2}, "cells":[
                {"ref":"A1","value":"= TODAY()"},
                {"ref":"A2","value":"= CONCAT(A1,\"/\",TODAY())"}
            ]
        }))
        .unwrap();
        let mut eval = Evaluator::with_book(None);
        eval.local_date = || NaiveDate::from_ymd_opt(2000, 2, 29).unwrap();
        assert_eq!(
            eval.layout_cell(&sheet, &sheet.cells[1]).unwrap(),
            "2000-02-29/2000-02-29"
        );
        eval.local_date = || NaiveDate::from_ymd_opt(2000, 3, 1).unwrap();
        assert_eq!(
            eval.layout_cell(&sheet, &sheet.cells[1]).unwrap(),
            "2000-03-01/2000-03-01"
        );
    }
}

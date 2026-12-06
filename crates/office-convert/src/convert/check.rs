//! ISSUE-5. Determine which formulas can remain live before exposing any cache
//! to the evaluator. A cached value is evidence for comparison, never an input.
use crate::{address::Address, formula, ir};
use office_core::{
    Cell, Extra, LayoutSheet, Sheet, SheetFile,
    operations::{Evaluator, Problem},
};
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

const SOURCE_FORMULA: &str = "x-xlsx:formula";

fn scalar(value: &ir::Value) -> Value {
    match value {
        ir::Value::Empty => Value::Null,
        ir::Value::Boolean(b) => Value::Bool(*b),
        ir::Value::Number(n) => Value::Number(n.clone()),
        ir::Value::Error(e) => json!({"x-xlsx:error": e}),
        // layout_cell interprets even a whitespace-prefixed '=' as a formula.
        // A text inline is the core's literal representation for such strings.
        ir::Value::String(s) if s.trim_start().starts_with('=') => json!([{"t":"text","text":s}]),
        ir::Value::String(s) => json!(s),
    }
}

pub(super) fn source_value(cell: &ir::Cell) -> (Value, Extra) {
    if let Some(formula) = &cell.formula {
        (
            cell.cached_value.as_ref().map_or(Value::Null, scalar),
            Extra::from_iter([(SOURCE_FORMULA.into(), json!(formula))]),
        )
    } else {
        (scalar(&cell.value), Extra::new())
    }
}

#[derive(Debug, Serialize)]
pub struct Reason {
    pub code: &'static str,
    pub location: String,
    pub message: String,
}

impl From<Problem> for Reason {
    fn from(p: Problem) -> Self {
        Self {
            code: p.kind.unwrap_or(p.code),
            location: p.location,
            message: p.message,
        }
    }
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Comparison {
    Matched,
    Mismatched,
    NotCompared,
}

#[derive(Debug, Serialize)]
pub struct CellCheck {
    pub sheet: String,
    pub reference: String,
    pub formula: String,
    pub evaluated: bool,
    pub comparison: Comparison,
    pub needs_review: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cached_value: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub calculated_value: Option<Value>,
    pub reasons: Vec<Reason>,
}

#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct Summary {
    pub total: usize,
    pub matched: usize,
    pub mismatched: usize,
    pub unevaluated: usize,
    /// Subset of unevaluated cells whose result depends on an unevaluated cell.
    pub needs_review: usize,
}

impl Summary {
    pub(super) fn from_cells(cells: &[CellCheck]) -> Self {
        Self {
            total: cells.len(),
            matched: cells
                .iter()
                .filter(|c| c.comparison == Comparison::Matched)
                .count(),
            mismatched: cells
                .iter()
                .filter(|c| c.comparison == Comparison::Mismatched)
                .count(),
            unevaluated: cells.iter().filter(|c| !c.evaluated).count(),
            needs_review: cells.iter().filter(|c| c.needs_review).count(),
        }
    }
}

struct FormulaCell {
    sheet: usize,
    cell: usize,
    original: String,
    cache: Option<Value>,
}

impl FormulaCell {
    fn layout<'a>(&self, book: &'a SheetFile) -> &'a LayoutSheet {
        let Sheet::Layout(sheet) = &book.sheets[self.sheet] else {
            unreachable!()
        };
        sheet
    }

    fn cell_mut<'a>(&self, book: &'a mut SheetFile) -> &'a mut Cell {
        let Sheet::Layout(sheet) = &mut book.sheets[self.sheet] else {
            unreachable!()
        };
        &mut sheet.cells[self.cell]
    }

    fn evaluate<'a>(
        &self,
        book: &'a SheetFile,
        evaluator: &mut Evaluator<'a>,
    ) -> Result<Value, Problem> {
        let sheet = self.layout(book);
        evaluator.layout_cell(sheet, &sheet.cells[self.cell])
    }
}

fn activate(book: &mut SheetFile) -> Vec<FormulaCell> {
    let mut formulas = Vec::new();
    for (sheet_index, sheet) in book.sheets.iter_mut().enumerate() {
        let Sheet::Layout(sheet) = sheet else {
            continue;
        };
        for (cell_index, cell) in sheet.cells.iter_mut().enumerate() {
            if let Some(Value::String(original)) = cell.extra.remove(SOURCE_FORMULA) {
                let expression = if original.starts_with('=') {
                    original.clone()
                } else {
                    format!("={original}")
                };
                let cached = std::mem::replace(&mut cell.value, Value::String(expression));
                formulas.push(FormulaCell {
                    sheet: sheet_index,
                    cell: cell_index,
                    original,
                    cache: (!cached.is_null()).then_some(cached),
                });
            }
        }
    }
    formulas
}

fn evaluate_all(book: &mut SheetFile, formulas: &[FormulaCell]) -> Vec<Result<Value, Problem>> {
    let mut evaluator = Evaluator::new(book);
    let mut results: Vec<_> = formulas
        .iter()
        .map(|f| f.evaluate(book, &mut evaluator))
        .collect();
    if results.iter().all(Result::is_ok) {
        return results;
    }

    // A rational such as 1/3 can be used internally even though layout_cell
    // cannot return it as JSON. Re-evaluate successes with each failed cell
    // forced to fail on access. This respects short-circuit IF and also catches
    // transitive dependencies that would otherwise start using stale caches.
    for (f, result) in formulas.iter().zip(&results) {
        if result.is_err() {
            f.cell_mut(book).value = json!("=1/0");
        }
    }
    let mut evaluator = Evaluator::new(book);
    for (f, result) in formulas.iter().zip(&mut results) {
        if result.is_ok()
            && let Err(problem) = f.evaluate(book, &mut evaluator)
        {
            *result = Err(Problem {
                code: "unevaluated_reference",
                kind: None,
                location: problem.location,
                message: "A referenced formula cannot produce a layout cell value.".into(),
            });
        }
    }
    results
}

type FailedCells = BTreeMap<String, BTreeSet<(u32, u32)>>;

fn failed_dependency(failed: &FailedCells, local: &str, formula: &str) -> Option<String> {
    let mut found = None;
    formula::references(formula, |qualifier, from, to| {
        let name = qualifier.unwrap_or(local);
        if found.is_some() {
            return;
        }
        if let Some(cells) = failed.get(&name.to_lowercase()) {
            let (top, bottom) = (from.row.min(to.row), from.row.max(to.row));
            let (left, right) = (from.col.min(to.col), from.col.max(to.col));
            if let Some(&(row, col)) = cells
                .range((top, left)..=(bottom, right))
                .find(|(_, col)| (left..=right).contains(col))
            {
                found = Some(format!("{name}!{}", Address { row, col }.a1()));
            }
        }
    });
    found
}

pub(super) fn formulas(book: &mut SheetFile) -> Vec<CellCheck> {
    let formulas = activate(book);
    let results = evaluate_all(book, &formulas);
    let mut failed = FailedCells::new();
    for (f, result) in formulas.iter().zip(&results) {
        if result.is_err() {
            let sheet = f.layout(book);
            if let Ok(address) = Address::parse(&sheet.cells[f.cell].reference) {
                failed
                    .entry(sheet.name.to_lowercase())
                    .or_default()
                    .insert((address.row, address.col));
            }
        }
    }
    formulas
        .into_iter()
        .zip(results)
        .map(|(f, result)| {
            let sheet = f.layout(book);
            let name = sheet.name.clone();
            let reference = sheet.cells[f.cell].reference.clone();
            let path = format!("/sheets/{}/cells/{reference}", sheet.id);
            let mut reasons = Vec::new();
            let mut needs_review = false;
            let mut comparison = Comparison::NotCompared;
            let calculated_value = match result {
                Ok(value) => {
                    if let Some(cache) = &f.cache {
                        match Evaluator::values_equal(&value, cache) {
                            Ok(true) => comparison = Comparison::Matched,
                            Ok(false) => {
                                comparison = Comparison::Mismatched;
                                reasons.push(Reason {
                                    code: "cache_mismatch",
                                    location: path.clone(),
                                    message: "Calculated and cached values differ.".into(),
                                });
                            }
                            Err(e) => reasons.push(e.into()),
                        }
                    }
                    Some(value)
                }
                Err(e) => {
                    // The engine supplies the origin of a propagated error. Layout
                    // aggregates may reject the range before visiting any interior
                    // cell, so also check its source rectangle against failed cells.
                    let dependency = if e.location != path && e.location.starts_with("/sheets/") {
                        Some(e.location.clone())
                    } else {
                        failed_dependency(&failed, &name, &f.original)
                    };
                    if let Some(location) = dependency {
                        needs_review = true;
                        if e.code != "unevaluated_reference" {
                            reasons.push(Reason {
                                code: "unevaluated_reference",
                                location,
                                message: "A referenced formula was not evaluated.".into(),
                            });
                        }
                    }
                    reasons.push(e.into());
                    let cell = f.cell_mut(book);
                    cell.extra.insert(SOURCE_FORMULA.into(), json!(f.original));
                    cell.value = f.cache.clone().unwrap_or(Value::Null);
                    None
                }
            };
            if f.cache.is_none() {
                reasons.push(Reason {
                    code: "missing_cache",
                    location: path,
                    message: "No cached value in the source.".into(),
                });
            }
            CellCheck {
                sheet: name,
                reference,
                formula: f.original,
                evaluated: calculated_value.is_some(),
                comparison,
                needs_review,
                cached_value: f.cache,
                calculated_value,
                reasons,
            }
        })
        .collect()
}

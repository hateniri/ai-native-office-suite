//! Compare live layout formulas to their stored source caches.
use crate::{address::Address, formula, ir};
use office_core::{
    Cell, LayoutSheet, Sheet, SheetFile,
    operations::{Evaluator, Problem},
};
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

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

pub(super) fn source_value(cell: &ir::Cell) -> (Value, Option<Value>) {
    match &cell.formula {
        Some(formula) => (
            Cell::formula_value(formula),
            cell.cached_value.as_ref().map(scalar),
        ),
        None => (scalar(&cell.value), None),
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

struct FormulaCell<'a> {
    sheet: &'a LayoutSheet,
    cell: &'a Cell,
    original: &'a str,
}

fn evaluate_all<'a>(
    book: &'a SheetFile,
    formulas: &[FormulaCell<'a>],
) -> Vec<Result<Value, Problem>> {
    let mut evaluator = Evaluator::new(book);
    let mut results: Vec<_> = formulas
        .iter()
        .map(|f| evaluator.layout_cell(f.sheet, f.cell))
        .collect();
    if results.iter().all(Result::is_ok) {
        return results;
    }

    // A rational such as 1/3 can be used internally even though layout_cell
    // cannot return it as JSON. Track accesses to failed cells on a fresh pass
    // so short-circuit IF and transitive dependencies retain their semantics.
    let failed = formulas
        .iter()
        .zip(&results)
        .filter(|(_, result)| result.is_err())
        .map(|(f, _)| (f.sheet, f.cell));
    let mut evaluator = Evaluator::excluding_layout_cells(book, failed);
    for (f, result) in formulas.iter().zip(&mut results) {
        if result.is_ok()
            && let Err(problem) = evaluator.layout_cell(f.sheet, f.cell)
        {
            *result = Err(problem);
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

pub(super) fn formulas(book: &SheetFile) -> Vec<CellCheck> {
    let mut formulas = Vec::new();
    for sheet in &book.sheets {
        let Sheet::Layout(sheet) = sheet else {
            continue;
        };
        for cell in &sheet.cells {
            if let Some(formula) = cell.formula() {
                let original = formula
                    .trim_start()
                    .strip_prefix('=')
                    .expect("layout formula");
                formulas.push(FormulaCell {
                    sheet,
                    cell,
                    original,
                });
            }
        }
    }
    let results = evaluate_all(book, &formulas);
    let mut failed = FailedCells::new();
    for (f, result) in formulas.iter().zip(&results) {
        if result.is_err()
            && let Ok(address) = Address::parse(&f.cell.reference)
        {
            failed
                .entry(f.sheet.name.to_lowercase())
                .or_default()
                .insert((address.row, address.col));
        }
    }
    formulas
        .into_iter()
        .zip(results)
        .map(|(f, result)| {
            let name = f.sheet.name.clone();
            let reference = f.cell.reference.clone();
            let path = format!("/sheets/{}/cells/{reference}", f.sheet.id);
            let mut reasons = Vec::new();
            let mut needs_review = false;
            let mut comparison = Comparison::NotCompared;
            let calculated_value = match result {
                Ok(value) => {
                    if let Some(cache) = &f.cell.cached_value {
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
                        failed_dependency(&failed, &name, f.original)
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
                    None
                }
            };
            if f.cell.cached_value.is_none() {
                reasons.push(Reason {
                    code: "missing_cache",
                    location: path,
                    message: "No cached value in the source.".into(),
                });
            }
            CellCheck {
                sheet: name,
                reference,
                formula: f.original.to_owned(),
                evaluated: calculated_value.is_some(),
                comparison,
                needs_review,
                cached_value: f.cell.cached_value.clone(),
                calculated_value,
                reasons,
            }
        })
        .collect()
}

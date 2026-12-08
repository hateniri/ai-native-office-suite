//! Migration reports derived from the converter's workbook, formula checks and field schema.
mod batch;
mod html;

pub use batch::generate;

use crate::{
    Error, convert,
    convert::{CellCheck, Comparison, Reason, Summary},
    ir::{Warning, Workbook},
    semantic::{Binding, Form, SearchMetadata, SheetSchema},
};
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Classification {
    Ready,
    NeedsRepair,
    Unconvertible,
}

impl Classification {
    fn label(self) -> &'static str {
        match self {
            Self::Ready => "そのまま使える",
            Self::NeedsRepair => "手直しすれば使える",
            Self::Unconvertible => "変換できない",
        }
    }
}

#[derive(Serialize)]
struct Criteria {
    ready: &'static str,
    needs_repair: &'static str,
    unconvertible: &'static str,
    counting: &'static str,
    scope: &'static str,
}

const CRITERIA: Criteria = Criteria {
    ready: "変換に成功し、手直し候補が0件。",
    needs_repair: "変換に成功し、未評価・不一致・評価済み未照合の数式、error、印刷設定の拡張保持（print_setting_extension）を除く warning、検索項目の候補なし、帳票種別不明のいずれかがある。",
    unconvertible: "入力を読み取れない、形式が非対応、または変換処理が失敗した。",
    counting: "数式は1セル1件（要確認は未評価の内数）、警告は1件ずつ（対応外の罫線は1辺ずつ、セル書式と追加フォント属性はそれぞれシート内の同じ指定をまとめて1件、列・行の既定書式は同じ書式の連続区間ごとに1件）、検索候補の欠落は1項目ずつ、帳票種別不明は1シートずつ数える。変換失敗は失敗数に計上する。",
    scope: "判定には変換結果・検算・抽出規則の出力を使う。帳票の見た目は未検証。検索項目以外の未抽出欄の網羅性は、元様式の期待項目がないため判定できない。",
};

#[derive(Default, Serialize)]
struct Structure {
    cells: usize,
    merges: usize,
    formulas: usize,
    column_widths: usize,
}

impl Structure {
    fn from_book(book: &Workbook) -> Self {
        let mut counts = Self::default();
        for sheet in &book.sheets {
            counts.cells += sheet.cells.len();
            counts.merges += sheet.merges.len();
            counts.formulas += sheet.cells.iter().filter(|c| c.formula.is_some()).count();
            counts.column_widths += sheet.columns.len();
        }
        counts
    }
}

// CONV-2's summary omits evaluated formulas without a comparable cache.
// Keep its counts intact and expose both complete axes in this report.
#[derive(Serialize)]
struct Checks {
    #[serde(flatten)]
    summary: Summary,
    evaluated: usize,
    not_compared: usize,
}

impl From<Summary> for Checks {
    fn from(summary: Summary) -> Self {
        Self {
            evaluated: summary.total - summary.unevaluated,
            not_compared: summary.total - summary.matched - summary.mismatched,
            summary,
        }
    }
}

#[derive(Serialize)]
struct Diagnostics {
    counts: BTreeMap<&'static str, usize>,
    errors: Vec<Warning>,
    other: Vec<Warning>,
}

impl From<Vec<Warning>> for Diagnostics {
    fn from(warnings: Vec<Warning>) -> Self {
        let mut counts = BTreeMap::from([("info", 0), ("warning", 0), ("error", 0)]);
        for w in &warnings {
            *counts.entry(w.severity).or_default() += 1;
        }
        let (errors, other) = warnings.into_iter().partition(|w| w.severity == "error");
        Self {
            counts,
            errors,
            other,
        }
    }
}

#[derive(Serialize)]
struct ReportSheet {
    name: String,
    #[serde(flatten)]
    schema: SheetSchema,
}

fn search_fields(meta: &SearchMetadata) -> [(&'static str, &'static str, &Binding); 3] {
    [
        ("transaction_date", "取引年月日", &meta.transaction_date),
        ("transaction_amount", "取引金額", &meta.transaction_amount),
        ("counterparty", "取引先", &meta.counterparty),
    ]
}

#[derive(Serialize)]
struct Repair {
    code: &'static str,
    location: String,
    reason: String,
}

fn reason_text(reasons: &[Reason]) -> String {
    reasons
        .iter()
        .map(|r| format!("{} ({}) {}", r.code, r.location, r.message))
        .collect::<Vec<_>>()
        .join(" / ")
}

fn repair_candidates(check: &convert::Report, sheets: &[ReportSheet]) -> Vec<Repair> {
    let mut repairs = Vec::new();
    for cell in &check.cells {
        let code = match (&cell.comparison, cell.evaluated) {
            (_, false) => "unevaluated_formula",
            (Comparison::Mismatched, true) => "cache_mismatch",
            (Comparison::NotCompared, true) => "uncompared_formula",
            (Comparison::Matched, true) => continue,
        };
        repairs.push(Repair {
            code,
            location: format!("{}!{}", cell.sheet, cell.reference),
            reason: reason_text(&cell.reasons),
        });
    }
    for w in &check.warnings {
        if w.severity == "error" || (w.severity == "warning" && w.code != "print_setting_extension")
        {
            repairs.push(Repair {
                code: w.code,
                location: w.location.clone(),
                reason: w.message.clone(),
            });
        }
    }
    for sheet in sheets {
        if sheet.schema.form == Form::Unknown {
            repairs.push(Repair {
                code: "unknown_form",
                location: sheet.name.clone(),
                reason: "帳票種別を特定できないため、項目と検索対象の該当性を確認する。".into(),
            });
        }
        for (key, label, binding) in search_fields(&sheet.schema.search_metadata) {
            if matches!(binding, Binding::MissingCandidate) {
                repairs.push(Repair {
                    code: "missing_candidate",
                    location: format!("{}/{key}", sheet.name),
                    reason: format!("検索項目「{label}」に対応する欄の候補がない。"),
                });
            }
        }
    }
    repairs
}

#[derive(Serialize)]
struct Artifacts {
    jsheet: String,
    schema: String,
    checks: String,
}

#[derive(Serialize)]
struct Converted {
    source_sha256: String,
    artifacts: Artifacts,
    structure: Structure,
    checks: Checks,
    review_cells: Vec<CellCheck>,
    sheets: Vec<ReportSheet>,
    repair_counts: BTreeMap<&'static str, usize>,
    repair_candidates: Vec<Repair>,
}

#[derive(Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
enum Outcome {
    Success(Box<Converted>),
    Failed { reason: String },
}

#[derive(Serialize)]
struct FileReport {
    input: String,
    classification: Classification,
    diagnostics: Diagnostics,
    #[serde(flatten)]
    outcome: Outcome,
}

impl FileReport {
    fn success(
        input: String,
        artifacts: Artifacts,
        structure: Structure,
        sheets: Vec<ReportSheet>,
        check: convert::Report,
    ) -> Self {
        let repairs = repair_candidates(&check, &sheets);
        let mut repair_counts = BTreeMap::new();
        for repair in &repairs {
            *repair_counts.entry(repair.code).or_default() += 1;
        }
        Self {
            input,
            classification: if repairs.is_empty() {
                Classification::Ready
            } else {
                Classification::NeedsRepair
            },
            diagnostics: check.warnings.into(),
            outcome: Outcome::Success(Box::new(Converted {
                source_sha256: check.source_sha256,
                artifacts,
                structure,
                checks: check.summary.into(),
                review_cells: check
                    .cells
                    .into_iter()
                    .filter(|cell| cell.needs_review)
                    .collect(),
                sheets,
                repair_counts,
                repair_candidates: repairs,
            })),
        }
    }

    fn failed(input: String, code: &'static str, mut error: Error) -> Self {
        if !error.warnings.iter().any(|w| w.severity == "error") {
            error.warnings.push(Warning {
                code,
                severity: "error",
                location: input.clone(),
                message: error.message.clone(),
            });
        }
        Self {
            input,
            classification: Classification::Unconvertible,
            diagnostics: error.warnings.into(),
            outcome: Outcome::Failed {
                reason: error.message,
            },
        }
    }
}

#[derive(Serialize)]
struct BatchSummary {
    total_files: usize,
    succeeded: usize,
    failed: usize,
    classifications: ClassCounts,
    checks: Checks,
    repair_candidates: usize,
}

#[derive(Serialize)]
struct ClassCounts {
    ready: usize,
    needs_repair: usize,
    unconvertible: usize,
}

#[derive(Serialize)]
struct BatchReport {
    report_version: u32,
    criteria: Criteria,
    summary: BatchSummary,
    files: Vec<FileReport>,
}

impl BatchReport {
    fn new(files: Vec<FileReport>) -> Self {
        let mut checks = Summary::default();
        let mut succeeded = 0;
        let mut ready = 0;
        let mut repair_candidates = 0;
        for file in &files {
            if let Outcome::Success(data) = &file.outcome {
                succeeded += 1;
                ready += usize::from(file.classification == Classification::Ready);
                repair_candidates += data.repair_candidates.len();
                let s = &data.checks.summary;
                checks.total += s.total;
                checks.matched += s.matched;
                checks.mismatched += s.mismatched;
                checks.unevaluated += s.unevaluated;
                checks.needs_review += s.needs_review;
            }
        }
        Self {
            report_version: 1,
            criteria: CRITERIA,
            summary: BatchSummary {
                total_files: files.len(),
                succeeded,
                failed: files.len() - succeeded,
                classifications: ClassCounts {
                    ready,
                    needs_repair: succeeded - ready,
                    unconvertible: files.len() - succeeded,
                },
                checks: checks.into(),
                repair_candidates,
            },
            files,
        }
    }
}

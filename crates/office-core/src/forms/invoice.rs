use crate::{
    Document, Sheet, SheetFile,
    operations::{
        CellText, Evaluator, Problem, Result, cell_text, column, find_sheet,
        formula::{Rounding, exact},
    },
};
use chrono::NaiveDate;
use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::Zero;
use serde::Serialize;
use serde_json::{Number, Value};

#[derive(Serialize)]
pub struct FormIssue {
    pub code: String,
    pub location: String,
    pub message: String,
}
#[derive(Serialize)]
pub struct TaxGroup {
    pub rate: u8,
    pub gross: Option<Value>,
    pub tax: Option<Value>,
}
#[derive(Default, Serialize)]
pub struct InvoiceReport {
    pub issues: Vec<FormIssue>,
    pub totals: Vec<TaxGroup>,
    pub total: Option<Value>,
}
impl InvoiceReport {
    fn issue(&mut self, code: &str, location: &str, message: &str) {
        self.issues.push(FormIssue {
            code: code.into(),
            location: location.into(),
            message: message.into(),
        });
    }
}
pub fn validate_form(doc: &Document, rule: &str) -> Result<InvoiceReport> {
    if rule != "invoice-jp" {
        return Err(Problem::unsupported(format!(
            "検証ルール {rule} は未対応です。"
        )));
    }
    let mut report = InvoiceReport::default();
    match doc {
        Document::Sheet(book) => Invoice {
            book,
            eval: Evaluator::new(book),
            report: &mut report,
        }
        .check(),
        Document::Doc(_) => report.issue(
            "invoice_structure.missing",
            "/blocks",
            "invoice-jp の明細表と帳票項目を読み取れません。",
        ),
        _ => {
            return Err(Problem::unsupported(
                "請求書の検証は .jsheet と .jmd が対象です。",
            ));
        }
    }
    Ok(report)
}
fn integer(value: &Value) -> Option<BigInt> {
    let q = exact(value.as_number()?).ok()?;
    q.is_integer().then(|| q.to_integer())
}
fn number(n: &BigInt) -> Value {
    Value::Number(n.to_string().parse::<Number>().expect("decimal integer"))
}
#[derive(Default)]
struct Bucket {
    rows: usize,
    amount: BigInt,
    invalid: bool,
}

struct Invoice<'a, 'r> {
    book: &'a SheetFile,
    eval: Evaluator<'a>,
    report: &'r mut InvoiceReport,
}
impl Invoice<'_, '_> {
    fn named(&mut self, name: &str, code: &str, required: bool) -> Option<(Value, String)> {
        let mut loc = format!("/named_ranges/{name}");
        let Some(named) = self.book.named_ranges.iter().find(|n| n.name == name) else {
            if required {
                self.report.issue(
                    &format!("{code}.missing"),
                    &loc,
                    &format!("「{name}」がありません。"),
                );
            }
            return None;
        };
        if let Some(target) = &named.target
            && let Ok(Sheet::Layout(sheet)) = find_sheet(self.book, &target.sheet)
        {
            loc = format!(
                "/sheets/{}/cells/{}",
                sheet.id,
                target.range.to_ascii_uppercase()
            );
        } else if named.value.is_some() {
            loc.push_str("/value");
        }
        match self.eval.named_value(name) {
            Ok(v) if !v.is_null() && !v.as_str().is_some_and(|s| s.trim().is_empty()) => {
                Some((v, loc))
            }
            Ok(_) => {
                self.report.issue(
                    &format!("{code}.missing"),
                    &loc,
                    &format!("「{name}」が空欄です。"),
                );
                None
            }
            Err(p) => {
                self.report.issue(
                    &format!("{code}.invalid"),
                    if p.location.is_empty() || p.location == "/" {
                        &loc
                    } else {
                        &p.location
                    },
                    &p.message,
                );
                None
            }
        }
    }
    fn text(&mut self, name: &str, code: &str, valid: impl FnOnce(&str) -> bool) -> Option<String> {
        let (v, location) = self.named(name, code, true)?;
        let text = cell_text(&v);
        match text {
            Some(CellText::Unfilled) => self.report.issue(
                &format!("{code}.missing"),
                &location,
                &format!("「{name}」に未入力の差込欄があります。"),
            ),
            Some(CellText::Filled(s)) if s.trim().is_empty() || s.contains("{{field:") => {
                self.report.issue(
                    &format!("{code}.missing"),
                    &location,
                    &format!("「{name}」が未入力です。"),
                );
            }
            Some(CellText::Filled(s)) if valid(&s) => return Some(s),
            _ => self.report.issue(
                &format!("{code}.invalid"),
                &location,
                &format!("「{name}」の形式を確認してください。"),
            ),
        }
        None
    }
    fn amount(&mut self, name: &str, code: &str, expected: Option<&BigInt>, required: bool) {
        let Some((value, loc)) = self.named(name, code, required) else {
            return;
        };
        match integer(&value) {
            None => self
                .report
                .issue(&format!("{code}.invalid"), &loc, "円単位の整数が必要です。"),
            Some(n) if expected.is_some_and(|e| *e != n) => self.report.issue(
                &format!("{code}.mismatch"),
                &loc,
                &format!(
                    "記載額 {n} 円が明細からの計算額 {} 円と一致しません。",
                    expected.unwrap()
                ),
            ),
            _ => {}
        }
    }
    fn check(&mut self) {
        self.text("登録番号", "registration_number", |s| {
            s.len() == 14 && s.starts_with('T') && s[1..].bytes().all(|c| c.is_ascii_digit())
        });
        self.text("発行者名", "issuer", |_| true);
        self.text("受領者名", "recipient", |_| true);
        self.text("取引年月日", "transaction_date", |s| {
            s.len() == 10
                && NaiveDate::parse_from_str(s, "%Y-%m-%d")
                    .is_ok_and(|date| date.format("%Y-%m-%d").to_string() == s)
        });
        let rule = self.text("端数処理", "rounding", |s| {
            matches!(s, "切り捨て" | "切り上げ" | "四捨五入")
        });
        let rounding = rule.as_deref().map(|s| match s {
            "切り捨て" => Rounding::Down,
            "切り上げ" => Rounding::Up,
            _ => Rounding::Nearest,
        });
        let Ok(Sheet::Table(t)) = find_sheet(self.book, "明細") else {
            self.report.issue(
                "line_items.missing",
                "/sheets/明細",
                "table「明細」を特定できません。",
            );
            return;
        };
        if t.rows.is_empty() {
            self.report.issue(
                "line_items.missing",
                &format!("/sheets/{}/rows", t.id),
                "明細が空です。",
            );
        }
        let rates = column(t, "税率区分").ok();
        let amounts = column(t, "金額").ok();
        for (col, name, code) in [
            (rates, "税率区分", "tax_rate.missing"),
            (amounts, "金額", "line_amount.missing"),
        ] {
            if col.is_none() {
                self.report.issue(
                    code,
                    &format!("/sheets/{}/columns/{name}", t.id),
                    "明細列を特定できません。",
                );
            }
        }
        let (Some(rates), Some(amounts)) = (rates, amounts) else {
            return;
        };
        let mut buckets = [Bucket::default(), Bucket::default()];
        let mut total = Some(BigInt::zero());
        let mut all_rates_known = true;
        for row in &t.rows {
            let path = |id| format!("/sheets/{}/rows/{}/cells/{id}", t.id, row.id);
            let value = self.eval.table_cell(t, row, amounts);
            let n = value.as_ref().ok().and_then(integer);
            if n.is_none() {
                self.report.issue(
                    "line_amount.invalid",
                    &path(amounts.id),
                    value.as_ref().err().map_or(
                        "税込金額には円単位の整数が必要です。",
                        |p| p.message.as_str(),
                    ),
                );
            }
            total = total.zip(n.as_ref()).map(|(sum, v)| sum + v);
            let v = self.eval.table_cell(t, row, rates);
            let index = match v.as_ref().ok().and_then(Value::as_str) {
                Some("10%") => 0,
                Some("8%（軽減）") => 1,
                Some("8%") => {
                    self.report.issue(
                        "reduced_mark.missing",
                        &path(rates.id),
                        "この明細が軽減税率対象であることを明示してください。",
                    );
                    1
                }
                Some("対象外") => continue,
                _ => {
                    all_rates_known = false;
                    self.report.issue(
                        "tax_rate.invalid",
                        &path(rates.id),
                        "明細の税率区分を読み取れません。",
                    );
                    continue;
                }
            };
            buckets[index].rows += 1;
            if let Some(n) = n {
                buckets[index].amount += n;
            } else {
                buckets[index].invalid = true;
            }
        }
        for (b, rate) in buckets.into_iter().zip([10u8, 8]) {
            let required = b.rows > 0;
            let gross = (!b.invalid && all_rates_known).then_some(b.amount);
            let tax = gross
                .as_ref()
                .zip(rounding)
                .map(|(n, r)| r.integer(&BigRational::new(n * rate, BigInt::from(100 + rate))));
            self.amount(
                &format!("{rate}%税込対価"),
                &format!("gross_{rate}"),
                gross.as_ref(),
                required,
            );
            self.amount(
                &format!("{rate}%消費税額"),
                &format!("tax_{rate}"),
                tax.as_ref(),
                required,
            );
            if required {
                self.report.totals.push(TaxGroup {
                    rate,
                    gross: gross.as_ref().map(number),
                    tax: tax.as_ref().map(number),
                });
            }
        }
        self.amount("請求合計", "grand_total", total.as_ref(), false);
        self.report.total = total.as_ref().map(number);
    }
}

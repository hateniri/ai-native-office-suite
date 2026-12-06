use super::{
    Binding, Evidence, Field, FieldKind, Form, Part, Rule, SearchMetadata, SheetSchema, amount,
    detail,
    grid::{Area, Grid, Row, Slot},
    labels,
};
use crate::{Result, ir};
use std::collections::{BTreeMap, BTreeSet};

pub(super) struct Analysis {
    pub schema: SheetSchema,
    /// Original spelling of recognized static text, or just the printed portion
    /// of a mixed label/value cell. All other input cells are blank by default.
    pub printing: BTreeMap<String, ir::Value>,
}

struct Collector {
    index: usize,
    form: Form,
    fields: Vec<Field>,
    printing: BTreeMap<String, ir::Value>,
    inputs: BTreeSet<String>,
    tax_column: Option<u32>,
}

impl Collector {
    fn field(&mut self, kind: FieldKind, target: Area, rule: Rule, source: Area) -> &mut Field {
        let anchor = target.start.a1();
        self.inputs.insert(anchor.clone());
        self.fields.push(Field {
            id: format!("s{}.{anchor}", self.index + 1),
            kind,
            range: target.a1(),
            evidence: Evidence {
                rule,
                source: source.a1(),
            },
            confidence: rule.confidence(),
            detail: None,
            tax_rate_percent: None,
            parts: Vec::new(),
        });
        self.fields.last_mut().unwrap()
    }

    fn printed(&mut self, slot: Slot<'_>, text: &str) {
        self.printing
            .insert(slot.area.start.a1(), ir::Value::String(text.into()));
    }

    fn boxes(
        &mut self,
        kind: FieldKind,
        label: Area,
        rule: Rule,
        parts: Vec<(&'static str, Area)>,
    ) {
        let area = parts[0].1.through(parts.last().unwrap().1);
        for (_, part) in &parts {
            self.inputs.insert(part.start.a1());
        }
        self.field(kind, area, rule, label).parts = parts
            .into_iter()
            .map(|(role, area)| Part {
                role,
                range: area.a1(),
            })
            .collect();
    }

    fn finish(self) -> Analysis {
        let bind = |kind| {
            if !self.form.transaction() {
                return Binding::NotApplicable;
            }
            // On ties use the first field in reading order.
            self.fields
                .iter()
                .rev()
                .filter(|f| f.kind == kind)
                .max_by_key(|f| f.confidence)
                .map_or(Binding::MissingCandidate, |f| Binding::Mapped {
                    field_id: f.id.clone(),
                })
        };
        let search_metadata = SearchMetadata {
            transaction_date: bind(FieldKind::IssueDate),
            transaction_amount: bind(FieldKind::Total),
            counterparty: bind(FieldKind::CounterpartyName),
        };
        Analysis {
            schema: SheetSchema {
                sheet_index: self.index,
                form: self.form,
                fields: self.fields,
                search_metadata,
            },
            printing: self.printing,
        }
    }
}

/// The national tax forms place a printed field ID between a sublabel and
/// its writable box. Check the three rectangles, including their row spans.
fn coded_entry<'a>(grid: &Grid<'a>, label: Slot<'_>) -> Option<(Slot<'a>, Slot<'a>)> {
    let row = label.area.start.row;
    let code = grid.at(row, label.area.end.col + 1)?;
    let digits = code.text()?.trim().strip_prefix('F')?;
    let entry = grid.at(row, code.area.end.col + 1)?;
    (digits.len() == 2
        && digits.bytes().all(|b| b.is_ascii_digit())
        && entry.merged()
        && label.area.end.row == code.area.end.row
        && code.area.end.row == entry.area.end.row)
        .then_some((code, entry))
}

fn calendar_boxes(grid: &Grid<'_>, era: Slot<'_>) -> Option<Vec<(&'static str, Area)>> {
    let mut col = era.area.end.col + 1;
    let mut parts = Vec::new();
    for (role, unit) in [("year", "年"), ("month", "月"), ("day", "日")] {
        let entry = grid.at(era.area.start.row, col)?;
        let suffix = grid.at(era.area.start.row, entry.area.end.col + 1)?;
        if labels::normalized(suffix.text()?) != unit {
            return None;
        }
        parts.push((role, entry.area));
        col = suffix.area.end.col + 1;
    }
    Some(parts)
}

fn inline(text: &str) -> Option<(FieldKind, &str)> {
    use FieldKind::*;
    if let Some((label, value)) = text.split_once([':', '：'])
        && !value.trim().is_empty()
        && let Some(kind) = labels::field(&labels::normalized(label))
    {
        return Some((kind, label.trim()));
    }
    let normalized = labels::normalized(text);
    if normalized.starts_with("(宛先)") {
        return Some((CounterpartyName, "（宛先）"));
    }
    if let Some(digits) = normalized.strip_prefix("登録番号t")
        && !digits.is_empty()
        && digits.bytes().all(|b| b.is_ascii_digit())
    {
        return Some((IssuerRegistration, "登録番号"));
    }
    for suffix in ["御中", "様"] {
        if normalized.len() > suffix.len() && normalized.ends_with(suffix) {
            return Some((CounterpartyName, suffix));
        }
    }
    None
}

fn signed(grid: &Grid<'_>, label: Slot<'_>) -> bool {
    grid.rows
        .range(label.area.start.row..=label.area.end.row + 6)
        .flat_map(|(_, row)| row.range(label.area.start.col..))
        .filter_map(|(_, s)| s.text())
        .any(|s| {
            matches!(
                labels::normalized(s).as_str(),
                "請求印" | "請求者" | "発行者"
            )
        })
}

fn summary_formula(cell: Option<&ir::Cell>) -> bool {
    let Some(formula) = cell.and_then(|c| c.formula.as_deref()) else {
        return false;
    };
    let mut has_ref = false;
    crate::formula::references(formula, |_, _, _| has_ref = true);
    let upper = formula.to_ascii_uppercase();
    has_ref && (upper.contains("SUM") || upper.contains("ROUND") || upper.contains(['+', '*']))
}

/// Contiguous equal-sized boxes following a document/registration number label.
fn number_boxes(grid: &Grid<'_>, first: Slot<'_>) -> Vec<(&'static str, Area)> {
    let mut parts = vec![("character", first.area)];
    let mut col = first.area.end.col + 1;
    while let Some(next) = grid.at(first.area.start.row, col) {
        if next.area.end.row != first.area.end.row
            || next.area.end.col - col != first.area.end.col - first.area.start.col
            || next.text().is_some_and(|s| s.trim().chars().count() > 1)
        {
            break;
        }
        parts.push(("character", next.area));
        col = next.area.end.col + 1;
    }
    parts
}

impl Collector {
    fn applicant_field(&mut self, grid: &Grid<'_>, slot: Slot<'_>, label: &str) -> bool {
        if label == "申請者" && slot.area.end.row > slot.area.start.row {
            return grid
                .at(slot.area.start.row, slot.area.end.col + 1)
                .is_some_and(|sub| coded_entry(grid, sub).is_some());
        }
        let kind = match label {
            "氏名又は名称" | "氏名" => FieldKind::ApplicantName,
            "住所又は居所" | "住所" => FieldKind::ApplicantAddress,
            _ => return false,
        };
        let Some((code, entry)) = coded_entry(grid, slot) else {
            return false;
        };
        let in_section = grid
            .rows
            .range(..=slot.area.start.row)
            .rev()
            .any(|(_, row)| {
                row.range(..slot.area.start.col)
                    .next_back()
                    .is_some_and(|(_, s)| {
                        s.area.end.col + 1 == slot.area.start.col
                            && s.area.end.row >= slot.area.end.row
                            && s.text()
                                .is_some_and(|text| labels::normalized(text) == "申請者")
                    })
            });
        if in_section {
            self.field(kind, entry.area, Rule::CodedApplicantField, slot.area);
            self.printed(slot, slot.text().unwrap());
            self.printed(code, code.text().unwrap());
        }
        true
    }

    /// A horizontal tax breakdown has one writable box directly below each
    /// percentage heading, with the same left and right edges.
    fn tax_columns(&mut self, grid: &Grid<'_>, label: Slot<'_>) -> bool {
        let row = label.area.start.row;
        for (_, above) in grid.rows.range(row.saturating_sub(8)..row).rev() {
            let bands: Vec<_> = above
                .values()
                .filter_map(|s| {
                    let rate = labels::normalized(s.text()?)
                        .strip_suffix("%対象分")?
                        .parse::<u8>()
                        .ok()?;
                    let target = grid.at(row, s.area.start.col)?;
                    (rate <= 100
                        && target.area.end.col == s.area.end.col
                        && target.text().is_none())
                    .then_some((target.area, rate))
                })
                .collect();
            if bands.len() >= 2 {
                for (target, rate) in bands {
                    self.field(FieldKind::Tax, target, Rule::TaxBand, label.area)
                        .tax_rate_percent = Some(rate);
                }
                return true;
            }
        }
        false
    }

    fn labeled(
        &mut self,
        grid: &Grid<'_>,
        row: &Row<'_>,
        slot: Slot<'_>,
        label: &str,
        kind: FieldKind,
    ) {
        use FieldKind::*;
        if kind == Tax && self.tax_columns(grid, slot) {
            return;
        }
        let is_label = |s: Slot<'_>| {
            s.text()
                .is_some_and(|text| labels::static_label(&labels::normalized(text)))
        };
        let right = grid.right(slot);
        if matches!(kind, IssueDate | ValidUntil)
            && right.is_some_and(|s| {
                s.text()
                    .is_some_and(|t| matches!(labels::normalized(t).as_str(), "令和" | "平成"))
                    && calendar_boxes(grid, s).is_some()
            })
        {
            return; // The era slot binds the three boxes on this row.
        }
        // Stacked labels can put the value immediately below. Require an
        // actual value there to avoid selecting the next blank section.
        let Some(mut target) = right
            .filter(|&s| {
                !is_label(s)
                    || kind == IssuerRegistration
                        && s.text().is_some_and(|t| labels::normalized(t) == "t")
            })
            .or_else(|| {
                grid.at(slot.area.end.row + 1, slot.area.start.col)
                    .filter(|&s| {
                        s.filled() && !is_label(s) && inline(s.text().unwrap_or("")).is_none()
                    })
            })
        else {
            return;
        };
        if kind == IssuerRegistration && target.text().is_some_and(|s| labels::normalized(s) == "t")
        {
            let Some(first) = grid.at(target.area.start.row, target.area.end.col + 1) else {
                return;
            };
            target = first;
        }
        if self.inputs.contains(&target.area.start.a1()) {
            return;
        }
        if matches!(kind, Tax | Subtotal | Total)
            && row
                .values()
                .filter_map(|s| s.text())
                .any(|s| labels::normalized(s) == "内訳")
        {
            return; // A column header in a breakdown matrix.
        }
        if matches!(kind, DocumentNumber | IssuerRegistration)
            && target.merged()
            && target.area.start.row != target.area.end.row
        {
            let parts = number_boxes(grid, target);
            if parts.len() > 1 {
                self.boxes(kind, slot.area, Rule::AdjacentLabel, parts);
                return;
            }
        }
        let rule = if matches!(kind, Tax | Subtotal | Total) && summary_formula(target.cell) {
            Rule::SummaryFormula
        } else {
            Rule::AdjacentLabel
        };
        let mut rate = labels::tax_rate(label);
        if matches!(kind, Tax | Subtotal)
            && self.tax_column == Some(target.area.end.col + 1)
            && let Some(marker) = grid
                .rows
                .range(..=slot.area.start.row)
                .rev()
                .find_map(|(_, r)| r.get(&(target.area.end.col + 1)))
            && marker.area.end.row >= slot.area.end.row
            && let Some(ir::Value::Number(n)) = marker.cell.map(|c| &c.value)
            && let Some(percent) = n.as_u64().filter(|&p| p <= 100)
        {
            rate = Some(percent as u8);
            self.printing
                .insert(marker.area.start.a1(), ir::Value::Number(n.clone()));
        }
        self.field(kind, target.area, rule, slot.area)
            .tax_rate_percent = rate;
    }

    fn scan(&mut self, grid: &Grid<'_>, row: &Row<'_>, slot: Slot<'_>) {
        use FieldKind::*;
        if self.inputs.contains(&slot.area.start.a1()) {
            return;
        }
        let Some(text) = slot.text() else { return };
        let label = labels::normalized(text);
        if labels::static_label(&label) {
            self.printed(slot, text);
        }
        if self.form == Form::Application && self.applicant_field(grid, slot, &label) {
            return;
        }
        if label == "金額"
            && let Some(parts) = amount::beneath_units(grid, slot)
        {
            self.boxes(Total, slot.area, Rule::DigitBoxes, parts);
            return;
        }
        if self.form == Form::Invoice
            && label == "請求金額"
            && let Some(parts) = amount::ruled_row(grid, slot)
        {
            self.boxes(Total, slot.area, Rule::DigitBoxes, parts);
            return;
        }
        if matches!(label.as_str(), "令和" | "平成")
            && let Some(parts) = calendar_boxes(grid, slot)
        {
            // Forms can also ask for the date of a *previous* certificate.
            // The same era boxes next to that label are not an issue date.
            let prefix = row
                .range(..slot.area.start.col)
                .next_back()
                .and_then(|(_, s)| s.text())
                .map(labels::normalized);
            match prefix.as_deref().and_then(labels::field) {
                Some(ValidUntil) => self.boxes(ValidUntil, slot.area, Rule::CalendarBoxes, parts),
                None if prefix.is_some_and(|s| s.ends_with('日')) => (),
                _ => self.boxes(IssueDate, slot.area, Rule::CalendarBoxes, parts),
            }
            return;
        }
        if let Some((kind, fixed)) = inline(text) {
            if kind == IssuerRegistration
                && label.starts_with("登録番号:")
                && !self.form.transaction()
            {
                return;
            }
            let rule = if matches!(fixed, "御中" | "様") {
                Rule::AddresseeSuffix
            } else {
                Rule::InlineLabel
            };
            self.field(kind, slot.area, rule, slot.area);
            self.printed(slot, fixed);
            return;
        }
        let kind = match label.as_str() {
            "登録番号" if !self.form.transaction() => None,
            "住所" if self.form == Form::Application => Some(ApplicantAddress),
            "住所" if signed(grid, slot) => Some(IssuerAddress),
            "住所" => self.fields.iter().rev().find_map(|f| match f.kind {
                CounterpartyName => Some(CounterpartyAddress),
                IssuerName => Some(IssuerAddress),
                _ => None,
            }),
            "氏名" if signed(grid, slot) => Some(IssuerName),
            "氏名"
                if self.form == Form::Application
                    && grid
                        .at(slot.area.start.row - 1, slot.area.start.col)
                        .and_then(|s| s.text())
                        .is_some_and(|t| {
                            matches!(labels::normalized(t).as_str(), "ふりがな" | "フリガナ")
                        }) =>
            {
                Some(ApplicantName)
            }
            s => labels::field(s),
        };
        if let Some(kind) = kind {
            self.labeled(grid, row, slot, &label, kind);
        } else if self.form.transaction()
            && slot.area.start.row <= 12
            && (label.contains("株式会社")
                || label.contains("有限会社")
                || label.contains("合同会社"))
            && slot
                .cell
                .is_some_and(|c| c.style.alignment.horizontal.as_deref() == Some("right"))
        {
            self.field(IssuerName, slot.area, Rule::AlignedCompanyName, slot.area);
        }
    }
}

pub(super) fn analyze(sheet: &ir::Sheet, index: usize) -> Result<Analysis> {
    let grid = Grid::new(sheet)?;
    let mut header = grid.rows.range(..=12).flat_map(|(_, r)| r.values());
    let title = header
        .clone()
        .find_map(|&s| {
            Some((
                labels::title(&labels::normalized(s.text()?))?,
                s,
                Rule::TitleText,
            ))
        })
        .or_else(|| {
            header.find_map(|&s| {
                let aligned = s.cell?.style.alignment.horizontal.as_deref();
                if s.area.end.col == s.area.start.col
                    || !matches!(aligned, Some("center" | "centerContinuous"))
                {
                    return None;
                }
                Some((
                    labels::qualified_title(&labels::normalized(s.text()?))?,
                    s,
                    Rule::CenteredTitle,
                ))
            })
        });
    let mut out = Collector {
        index,
        form: title.map_or(Form::Unknown, |(form, _, _)| form),
        fields: Vec::new(),
        printing: BTreeMap::new(),
        inputs: BTreeSet::new(),
        tax_column: None,
    };
    if let Some((form, slot, rule)) = title {
        out.field(FieldKind::Title, slot.area, rule, slot.area);
        // A qualified title can contain an entered company or project name.
        out.printed(
            slot,
            if rule == Rule::CenteredTitle {
                form.label()
            } else {
                slot.text().unwrap()
            },
        );
    }

    let mut table = None::<Area>;
    let mut formatted_dates = Vec::new();
    for (&r, row) in &grid.rows {
        if table.is_none_or(|a| a.end.row < r)
            && let Some((header, area, detail)) = detail::table(&grid, row)
        {
            out.tax_column = None;
            for (_, header_row) in grid.rows.range(r..=header.end.row) {
                for (_, &slot) in header_row.range(area.start.col..=area.end.col) {
                    if let Some(text) = slot.text() {
                        let label = labels::normalized(text);
                        if labels::column(&label) == Some("tax_rate") {
                            out.tax_column = Some(slot.area.start.col);
                        }
                        if labels::column(&label).is_some() || matches!(label.as_str(), "円" | "銭")
                        {
                            out.printed(slot, text);
                        }
                    }
                }
            }
            out.field(FieldKind::LineItems, area, Rule::HeaderAndRows, header)
                .detail = Some(detail);
            table = Some(area);
        }
        for (&col, &slot) in row {
            if table.is_some_and(|a| r <= a.end.row && (a.start.col..=a.end.col).contains(&col)) {
                continue;
            }
            out.scan(&grid, row, slot);
            if r <= 12
                && slot.cell.is_some_and(|c| {
                    matches!(c.value, ir::Value::Number(_)) && labels::date_format(&c.number_format)
                })
            {
                formatted_dates.push(slot.area);
            }
        }
    }
    if !out.fields.iter().any(|f| f.kind == FieldKind::IssueDate) {
        for area in formatted_dates {
            if !out.inputs.contains(&area.start.a1()) {
                out.field(FieldKind::IssueDate, area, Rule::DateFormat, area);
            }
        }
    }
    if out.form == Form::Invoice
        && !out.fields.iter().any(|f| f.kind == FieldKind::Total)
        && let Some((slot, marker)) = amount::above_tax_breakdown(&grid)
        && !out.inputs.contains(&slot.area.start.a1())
    {
        out.field(
            FieldKind::Total,
            slot.area,
            Rule::CurrencyAboveTaxBreakdown,
            slot.area,
        );
        out.printed(slot, marker);
    }
    Ok(out.finish())
}

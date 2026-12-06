use super::{
    grid::{Area, Grid, Slot},
    labels,
};
use crate::ir;

/// In a digit-box amount the unit headers are above the writable boxes.
pub(super) fn beneath_units(grid: &Grid<'_>, label: Slot<'_>) -> Option<Vec<(&'static str, Area)>> {
    let mut col = label.area.end.col + 1;
    let mut parts = Vec::new();
    loop {
        let unit = grid.at(label.area.start.row, col)?;
        let text = labels::normalized(unit.text()?);
        if !matches!(text.as_str(), "十" | "百" | "千" | "万" | "億" | "円") {
            return None;
        }
        let entry = grid.at(unit.area.end.row + 1, col)?;
        if entry.area.end.col != unit.area.end.col {
            return None;
        }
        parts.push(("digit", entry.area));
        if text == "円" {
            return (parts.len() >= 2).then_some(parts);
        }
        col = unit.area.end.col + 1;
    }
}

/// An amount can also occupy a single ruled row, one character per box,
/// ending at a separate 円 label. Require the terminator before binding it.
pub(super) fn ruled_row(grid: &Grid<'_>, label: Slot<'_>) -> Option<Vec<(&'static str, Area)>> {
    let mut parts = Vec::new();
    let mut col = label.area.end.col + 1;
    loop {
        let slot = grid.at(label.area.start.row, col)?;
        if slot.area.end.row != label.area.end.row {
            return None;
        }
        if slot.text().is_some_and(|s| labels::normalized(s) == "円") {
            return (parts.len() >= 3).then_some(parts);
        }
        let cell = slot.cell?;
        if !cell.style.borders.contains_key("top")
            || !cell.style.borders.contains_key("bottom")
            || cell.formula.is_some()
            || !writable_digit(&cell.value)
        {
            return None;
        }
        parts.push(("digit", slot.area));
        col = slot.area.end.col + 1;
    }
}

fn writable_digit(value: &ir::Value) -> bool {
    match value {
        ir::Value::Empty => true,
        ir::Value::Number(n) => n.as_u64().is_some_and(|d| d < 10),
        ir::Value::String(s) => {
            let text = labels::normalized(s);
            matches!(text.as_str(), "" | "￥" | "¥")
                || text.len() == 1 && text.as_bytes()[0].is_ascii_digit()
        }
        _ => false,
    }
}

fn tax_breakdown_below(grid: &Grid<'_>, area: Area) -> bool {
    let first = area.end.row + 1;
    grid.rows.range(first..=first + 2).any(|(_, row)| {
        let mut headers = row
            .range(area.start.col..=area.end.col)
            .filter_map(|(_, slot)| slot.text().map(labels::normalized));
        headers
            .clone()
            .any(|s| matches!(s.as_str(), "税抜" | "税抜金額"))
            && headers.any(|s| matches!(s.as_str(), "消費税" | "消費税額"))
    })
}

/// A wide yen entry directly above a tax breakdown on an invoice. The marker
/// alone survives template blanking. Several matching entries are ambiguous.
pub(super) fn above_tax_breakdown<'a>(grid: &Grid<'a>) -> Option<(Slot<'a>, &'static str)> {
    let mut candidates = grid
        .rows
        .values()
        .flat_map(|row| row.values())
        .filter_map(|slot| {
            if slot.area.start.col == slot.area.end.col {
                return None;
            }
            let text = labels::normalized(slot.text()?);
            let (marker, amount) = text
                .strip_prefix('￥')
                .map(|v| ("￥", v))
                .or_else(|| text.strip_prefix('¥').map(|v| ("¥", v)))?;
            if !amount.is_empty()
                && !(amount.bytes().any(|b| b.is_ascii_digit())
                    && amount.bytes().all(|b| b.is_ascii_digit() || b == b','))
            {
                return None;
            }
            tax_breakdown_below(grid, slot.area).then_some((*slot, marker))
        });
    let first = candidates.next()?;
    candidates.next().is_none().then_some(first)
}

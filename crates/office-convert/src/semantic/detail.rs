use super::{
    ColumnMapping, Detail,
    grid::{Area, Grid, Row, Slot},
    labels,
};

/// A commercial, work or inspection header must contain multiple related roles.
/// Data rows may be filled or ruled blanks, including vertically merged boxes.
pub(super) fn table(grid: &Grid<'_>, row: &Row<'_>) -> Option<(Area, Area, Detail)> {
    let columns: Vec<_> = row
        .values()
        .filter_map(|&s| Some((s.area, labels::column(&labels::normalized(s.text()?))?)))
        .collect();
    let has = |role| columns.iter().any(|c| c.1 == role);
    if !(has("item") && (has("quantity") || has("amount"))
        || has("worker") && has("work_description")
        || has("inspection_item") && has("judgment"))
    {
        return None;
    }
    let header = columns.iter().map(|c| c.0).reduce(Area::through)?;
    let first = header.end.row + 1;
    let mut next = first;
    while let Some(row) = grid.rows.get(&next) {
        let mut entries = columns
            .iter()
            .filter_map(|(area, _)| row.get(&area.start.col))
            .copied()
            .filter(|s| s.entry());
        let Some(start) = entries.next() else { break };
        let has_value = |roles: &[&str]| {
            columns.iter().any(|(area, role)| {
                roles.contains(role) && row.get(&area.start.col).is_some_and(|s| s.filled())
            })
        };
        let second = entries.next();
        if second.is_none() && !has_value(&["item", "worker", "inspection_item"]) {
            break;
        }
        // A summary row can have the same borders as an item row.
        let summary = |slot: Slot<'_>| {
            slot.text().is_some_and(|s| {
                matches!(
                    labels::field(&labels::normalized(s)),
                    Some(
                        super::FieldKind::Subtotal
                            | super::FieldKind::Tax
                            | super::FieldKind::Total
                    )
                )
            })
        };
        if row
            .range(header.start.col..=header.end.col)
            .filter(|(col, _)| {
                !has_value(&["quantity", "unit_price"])
                    || !columns
                        .iter()
                        .any(|(a, role)| a.start.col == **col && *role == "item")
            })
            .any(|(_, &s)| summary(s))
        {
            break;
        }
        if columns
            .iter()
            .filter(|(area, role)| {
                row.get(&area.start.col)
                    .and_then(|s| s.text())
                    .and_then(|s| labels::column(&labels::normalized(s)))
                    == Some(*role)
            })
            .count()
            >= 2
        {
            break;
        }
        let bottom = second.map_or(start.area.end.row, |s| {
            start.area.end.row.max(s.area.end.row)
        });
        next = entries.fold(bottom, |last, s| last.max(s.area.end.row)) + 1;
    }
    if next == first {
        return None;
    }
    let data = header.rows(first, next - 1);
    let detail = Detail {
        header: header.a1(),
        data: data.a1(),
        columns: columns
            .into_iter()
            .map(|(area, role)| ColumnMapping {
                role,
                header: area.a1(),
                data: area.rows(first, next - 1).a1(),
            })
            .collect(),
    };
    Some((header, header.through(data), detail))
}

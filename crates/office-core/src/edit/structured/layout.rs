use super::{
    extensions,
    geometry::{Axis, Splice},
    problem::SheetEditError,
    references::{self, FormulaPlace, Target},
};
use crate::WidthPx;
use crate::{
    Cell, Id, LayoutSheet, RangeStyle, SaveError, Sheet, SheetFile, operations::sheet_info,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Entry-level cell and formula deltas refer to the original vector order.
/// Metadata fields are saved only when the splice actually changed them.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LayoutUndo {
    change: Splice,
    original_size: u32,
    deleted: Vec<(usize, Cell)>,
    addresses: Vec<(usize, String)>,
    formulas: Vec<(FormulaPlace, String)>,
    names: Vec<(usize, String)>,
    merges: Option<Vec<RangeStyle>>,
    borders: Option<Vec<RangeStyle>>,
    repeat_rows: Option<Vec<u32>>,
    widths: Option<Vec<(u32, String)>>,
}

fn invalid() -> SaveError {
    SaveError("構造の逆操作と現在のシートが一致しません。".into())
}
fn layout_mut(book: &mut SheetFile, i: usize) -> Result<&mut LayoutSheet, SaveError> {
    if let Some(Sheet::Layout(l)) = book.sheets.get_mut(i) {
        Ok(l)
    } else {
        Err(invalid())
    }
}
fn dimension(sheet: &mut LayoutSheet, axis: Axis) -> &mut u32 {
    match axis {
        Axis::Row => &mut sheet.grid.rows,
        Axis::Column => &mut sheet.grid.columns,
    }
}
fn styles(
    all: &mut Vec<RangeStyle>,
    change: Splice,
    merge: bool,
) -> Result<Option<Vec<RangeStyle>>, SaveError> {
    let mut next = Vec::with_capacity(all.len());
    for item in all.iter() {
        if let Some(range) = change.range(&item.range)? {
            if merge && !change.insert {
                let (a, b) = range.split_once(':').unwrap_or((&range, &range));
                if crate::operations::cell_address(a.trim()).ok()
                    == crate::operations::cell_address(b.trim()).ok()
                {
                    continue;
                }
            }
            next.push(RangeStyle {
                range,
                ..item.clone()
            });
        }
    }
    Ok((next != *all).then(|| std::mem::replace(all, next)))
}

pub(super) fn index(book: &SheetFile, id: Id) -> Result<usize, SaveError> {
    super::unique(
        book.sheets
            .iter()
            .enumerate()
            .filter(|(_, s)| sheet_info(s).0 == id)
            .map(|(i, _)| i),
        "シート",
    )
}

pub(super) fn apply(
    book: &mut SheetFile,
    i: usize,
    change: Splice,
) -> Result<LayoutUndo, SheetEditError> {
    let l = layout_mut(book, i)?;
    let size = *dimension(l, change.axis);
    let new_size = change.size(size)?;
    let (id, name) = (l.id, l.name.clone());
    extensions::layout(book, i)?;
    let refs = references::scan(
        book,
        &Target::Layout {
            sheet: id,
            name: &name,
            change,
        },
    )?;
    let mut undo = LayoutUndo {
        change,
        original_size: size,
        deleted: Vec::new(),
        addresses: Vec::new(),
        formulas: Vec::new(),
        names: Vec::new(),
        merges: None,
        borders: None,
        repeat_rows: None,
        widths: None,
    };
    for (place, next) in refs.formulas {
        let old = place.replace(book, next)?;
        undo.formulas.push((place, old));
    }
    for (index, next) in refs.names {
        let target = book.named_ranges[index]
            .target
            .as_mut()
            .ok_or_else(invalid)?;
        undo.names
            .push((index, std::mem::replace(&mut target.range, next)));
    }
    let l = layout_mut(book, i)?;
    *dimension(l, change.axis) = new_size;
    for (index, mut c) in std::mem::take(&mut l.cells).into_iter().enumerate() {
        match change.range(&c.reference)? {
            None => undo.deleted.push((index, c)),
            Some(next) => {
                if c.reference != next {
                    undo.addresses
                        .push((index, std::mem::replace(&mut c.reference, next)));
                }
                l.cells.push(c);
            }
        }
    }
    undo.merges = styles(&mut l.merges, change, true)?;
    undo.borders = styles(&mut l.borders, change, false)?;
    match change.axis {
        Axis::Row => {
            if let Some(p) = &mut l.print
                && let Some(rows) = &p.repeat_rows
            {
                let next: Vec<_> = rows
                    .iter()
                    .map(|r| change.point(*r))
                    .collect::<Result<Vec<_>, _>>()?
                    .into_iter()
                    .flatten()
                    .collect();
                if rows != &next {
                    undo.repeat_rows = p.repeat_rows.take();
                    p.repeat_rows = (!next.is_empty()).then_some(next);
                }
            }
        }
        Axis::Column => {
            let mut next = BTreeMap::new();
            for (col, w) in l.grid.column_widths_px.iter() {
                if let Some(col) = change.point(*col)? {
                    next.insert(col, w.clone());
                }
            }
            if next != *l.grid.column_widths_px {
                undo.widths = Some(
                    std::mem::replace(&mut l.grid.column_widths_px, next.into())
                        .iter()
                        .map(|(k, v)| (*k, v.as_str().to_owned()))
                        .collect(),
                );
            }
        }
    }
    Ok(undo)
}

pub(super) fn restore(
    book: &mut SheetFile,
    i: usize,
    undo: &LayoutUndo,
) -> Result<Splice, SheetEditError> {
    let mut prior = book.clone();
    let l = layout_mut(&mut prior, i)?;
    if undo.change.size(undo.original_size)? != *dimension(l, undo.change.axis) {
        return Err(invalid().into());
    }
    *dimension(l, undo.change.axis) = undo.original_size;
    if !undo.deleted.is_empty() {
        let count = l
            .cells
            .len()
            .checked_add(undo.deleted.len())
            .ok_or_else(invalid)?;
        let mut restored = Vec::with_capacity(count);
        let mut remaining = std::mem::take(&mut l.cells).into_iter();
        let mut deleted = undo.deleted.iter().peekable();
        for index in 0..count {
            if let Some((_, cell)) = deleted.next_if(|(slot, _)| *slot == index) {
                restored.push(cell.clone());
            } else {
                restored.push(remaining.next().ok_or_else(invalid)?);
            }
        }
        if deleted.next().is_some() {
            return Err(invalid().into());
        }
        l.cells = restored;
    }
    for (index, previous) in &undo.addresses {
        l.cells.get_mut(*index).ok_or_else(invalid)?.reference = previous.clone();
    }
    if let Some(old) = &undo.merges {
        l.merges.clone_from(old);
    }
    if let Some(old) = &undo.borders {
        l.borders.clone_from(old);
    }
    if let Some(old) = &undo.widths {
        l.grid.column_widths_px = old
            .iter()
            .map(|(key, s)| Ok((*key, WidthPx::parse(s).map_err(SaveError)?)))
            .collect::<Result<BTreeMap<_, _>, SaveError>>()?
            .into();
    }
    if let Some(rows) = &undo.repeat_rows {
        l.print.as_mut().ok_or_else(invalid)?.repeat_rows = Some(rows.clone());
    }
    for (index, range) in &undo.names {
        let t = prior
            .named_ranges
            .get_mut(*index)
            .and_then(|n| n.target.as_mut())
            .ok_or_else(invalid)?;
        t.range.clone_from(range);
    }
    for (place, old) in &undo.formulas {
        place.replace(&mut prior, old.clone())?;
    }
    // Only accept a delta that really is the inverse of this splice on this book.
    let mut replay = prior.clone();
    apply(&mut replay, i, undo.change)?;
    if replay != *book {
        return Err(invalid().into());
    }
    *book = prior;
    Ok(undo.change)
}

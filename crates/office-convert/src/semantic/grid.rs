use crate::{Result, address::Address, ir};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug)]
pub(super) struct Area {
    pub start: Address,
    pub end: Address,
}

impl Area {
    pub fn a1(self) -> String {
        let start = self.start.a1();
        if self.start.row == self.end.row && self.start.col == self.end.col {
            start
        } else {
            format!("{start}:{}", self.end.a1())
        }
    }

    pub fn through(self, other: Self) -> Self {
        Self {
            start: self.start,
            end: Address {
                row: self.end.row.max(other.end.row),
                col: self.end.col.max(other.end.col),
            },
        }
    }

    pub fn rows(self, first: u32, last: u32) -> Self {
        Self {
            start: Address {
                row: first,
                ..self.start
            },
            end: Address {
                row: last,
                ..self.end
            },
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Slot<'a> {
    pub area: Area,
    pub cell: Option<&'a ir::Cell>,
}

impl<'a> Slot<'a> {
    pub fn text(self) -> Option<&'a str> {
        match &self.cell?.value {
            ir::Value::String(text) => Some(text),
            _ => None,
        }
    }

    pub fn filled(self) -> bool {
        self.cell
            .is_some_and(|c| c.formula.is_some() || !matches!(c.value, ir::Value::Empty))
    }

    pub fn merged(self) -> bool {
        self.area.start.row != self.area.end.row || self.area.start.col != self.area.end.col
    }

    pub fn entry(self) -> bool {
        self.filled() || self.merged() || self.cell.is_some_and(|c| !c.style.borders.is_empty())
    }
}

pub(super) type Row<'a> = BTreeMap<u32, Slot<'a>>;

/// Sparse by physical cells and merge anchors, independent of Excel dimensions.
pub(super) struct Grid<'a> {
    pub rows: BTreeMap<u32, Row<'a>>,
}

impl<'a> Grid<'a> {
    pub fn new(sheet: &'a ir::Sheet) -> Result<Self> {
        let mut rows = BTreeMap::<u32, Row<'a>>::new();
        for cell in &sheet.cells {
            let start = Address::parse(&cell.reference)?;
            rows.entry(start.row).or_default().insert(
                start.col,
                Slot {
                    area: Area { start, end: start },
                    cell: Some(cell),
                },
            );
        }
        for merge in &sheet.merges {
            let (first, last) = merge.split_once(':').unwrap_or((merge, merge));
            let start = Address::parse(first)?;
            let end = Address::parse(last)?;
            let area = Area { start, end };
            // Follower cells may have borders, but cannot hold independent inputs.
            for (&r, row) in rows.range_mut(start.row..=end.row) {
                let first = if r == start.row {
                    start.col + 1
                } else {
                    start.col
                };
                if first <= end.col {
                    let followers: Vec<_> = row.range(first..=end.col).map(|(&c, _)| c).collect();
                    for c in followers {
                        row.remove(&c);
                    }
                }
            }
            rows.entry(start.row)
                .or_default()
                .entry(start.col)
                .or_insert(Slot { area, cell: None })
                .area = area;
        }
        Ok(Self { rows })
    }

    pub fn at(&self, row: u32, col: u32) -> Option<Slot<'a>> {
        self.rows.get(&row)?.get(&col).copied()
    }

    /// Printed forms often leave narrow spacer columns before a merged input.
    /// A bordered or date-formatted blank immediately after the label is also an input.
    pub fn right(&self, label: Slot<'a>) -> Option<Slot<'a>> {
        let first = label.area.end.col + 1;
        let row = self.rows.get(&label.area.start.row)?;
        for (&col, &slot) in row.range(first..) {
            if col > first + 3 {
                break;
            }
            if slot.filled()
                || slot.merged()
                || (col == first
                    && slot.cell.is_some_and(|c| {
                        !c.style.borders.is_empty() || super::labels::date_format(&c.number_format)
                    }))
            {
                return Some(slot);
            }
        }
        None
    }
}

use super::{Revival, invalid};
use crate::{Id, Op, Replica, YrsStore};
use office_core::TableSheet;
use serde_json::Value;
use std::{collections::BTreeSet, io};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CellState {
    pub value: Value,
    /// Actor, logical sequence, and original typed value, including losing writes.
    pub history: Vec<(u8, u32, Value)>,
}

pub struct SheetTrial {
    replica: Replica<YrsStore>,
    editable: BTreeSet<Id>,
}

impl SheetTrial {
    /// One row is one CRDT item. Registers are keyed by (row ULID, column ULID).
    pub fn peers(table: &TableSheet, actors: &[u8]) -> io::Result<Vec<Self>> {
        let mut origin = Replica::importer();
        let mut after = None;
        for row in &table.rows {
            origin.apply(&Op::Insert {
                id: row.id,
                after,
                text: String::new(),
            });
            for column in &table.columns {
                let key = column.id.to_string();
                origin.apply(&Op::SetAttr {
                    id: row.id,
                    value: row.cells.get(&key).unwrap_or(&Value::Null).to_string(),
                    key,
                });
            }
            after = Some(row.id);
        }
        let state = origin.save();
        let editable: BTreeSet<_> = table
            .columns
            .iter()
            .filter(|c| c.allows_scalar_edit())
            .map(|c| c.id)
            .collect();
        if actors.iter().collect::<BTreeSet<_>>().len() != actors.len() {
            return Err(invalid("editor IDs must be unique"));
        }
        actors
            .iter()
            .map(|&actor| {
                Ok(Self {
                    replica: Replica::join(actor, &state)?,
                    editable: editable.clone(),
                })
            })
            .collect()
    }

    pub fn set(&mut self, row: Id, column: Id, value: Value) -> io::Result<Vec<u8>> {
        if !self.replica.visible(row)
            || !self.editable.contains(&column)
            || value.is_object()
            || value.is_array()
        {
            return Err(invalid(
                "expected a visible row, editable column and scalar cell value",
            ));
        }
        Ok(self.replica.apply(&Op::SetAttr {
            id: row,
            key: column.to_string(),
            value: value.to_string(),
        }))
    }

    pub fn delete_row(&mut self, row: Id) -> io::Result<Vec<u8>> {
        if !self.replica.visible(row) {
            return Err(invalid("row is not visible"));
        }
        Ok(self.replica.apply(&Op::Delete { id: row }))
    }

    pub fn receive(&mut self, frame: &[u8]) -> io::Result<()> {
        self.replica.store.apply_bytes(frame)
    }
    pub fn notifications(&self) -> BTreeSet<Revival> {
        self.replica.notifications()
    }

    pub fn cell(&self, row: Id, column: Id) -> Option<CellState> {
        let view = self.replica.view();
        let key = column.to_string();
        let block = view.blocks.iter().find(|b| b.id == row)?;
        let value = serde_json::from_str(block.attrs.get(&key)?).unwrap();
        let history = view.attribute_history[&(row, key)]
            .iter()
            .map(|v| {
                (
                    v.at.actor,
                    v.at.sequence(),
                    serde_json::from_str(&v.value).unwrap(),
                )
            })
            .collect();
        Some(CellState { value, history })
    }
}

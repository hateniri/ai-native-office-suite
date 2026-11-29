use super::{Revival, invalid, load_with_ids, text};
use crate::{BlockView, Id, Op, Replica, Store, View, YrsStore};
use office_core::{
    Column, Document, SaveMode, Sheet, SheetFile, TableSheet, operations::sheet_info, save,
};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    io,
};

const BOOK: &str = "import/jsheet";
const TABLE: &str = "import/table-id";
const TABLE_ONLY: &str = "import/table-model";
pub(super) const DEFINITION: &str = "definition";
pub(super) const FORMULA: &str = "formula";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CellState {
    pub value: Value,
    /// Actor, logical sequence, and original typed value, including losing writes.
    pub history: Vec<(u8, u32, Value)>,
}

pub struct SheetTrial {
    pub(super) replica: Replica<YrsStore>,
    pub(super) base: TableSheet,
    pub(super) book: Option<SheetFile>,
}

fn find_table(book: &SheetFile, id: Id) -> io::Result<&TableSheet> {
    book.sheets
        .iter()
        .find_map(|s| match s {
            Sheet::Table(t) if t.id == id => Some(t),
            _ => None,
        })
        .ok_or_else(|| invalid("target table not found"))
}

impl SheetTrial {
    fn seed(table: &TableSheet) -> Replica<YrsStore> {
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
        let mut after = None;
        for col in &table.columns {
            Self::insert_column(&mut origin, col, after, &[]);
            after = Some(col.id);
        }
        origin
    }

    /// Legacy single-table entry point, also used by the batch-14 cell probes.
    pub fn peers(table: &TableSheet, actors: &[u8]) -> io::Result<Vec<Self>> {
        if actors.iter().collect::<BTreeSet<_>>().len() != actors.len() {
            return Err(invalid("editor IDs must be unique"));
        }
        let mut origin = Self::seed(table);
        origin.store.commit(crate::Change {
            id: table.id,
            fields: vec![(
                TABLE_ONLY.into(),
                serde_json::to_string(table).map_err(io::Error::other)?,
            )],
            placement: None,
            text: None,
        });
        let state = origin.save();
        actors
            .iter()
            .map(|&a| {
                Ok(Self {
                    replica: Replica::join(a, &state)?,
                    base: table.clone(),
                    book: None,
                })
            })
            .collect()
    }

    pub fn import(bytes: &[u8], table: Id) -> io::Result<Vec<u8>> {
        let doc = load_with_ids(bytes)?;
        let Document::Sheet(book) = &doc else {
            return Err(invalid("expected JSheet"));
        };
        let mut origin = Self::seed(find_table(book, table)?);
        for sheet in &book.sheets {
            if let Sheet::Layout(layout) = sheet {
                let mut addresses = BTreeSet::new();
                if !layout
                    .cells
                    .iter()
                    .all(|c| addresses.insert(c.reference.to_ascii_uppercase()))
                {
                    return Err(invalid("layout cell addresses must be unique"));
                }
                origin.apply(&Op::Insert {
                    id: layout.id,
                    after: None,
                    text: String::new(),
                });
                for cell in &layout.cells {
                    if let Some(f) = cell
                        .value
                        .as_str()
                        .filter(|s| s.trim_start().starts_with('='))
                    {
                        origin.apply(&Op::SetAttr {
                            id: layout.id,
                            key: cell.reference.to_ascii_uppercase(),
                            value: f.into(),
                        });
                    }
                }
            }
        }
        let bytes = save(&doc, SaveMode::SingleText).map_err(io::Error::other)?;
        origin.store.commit(crate::Change {
            id: table,
            fields: vec![
                (
                    BOOK.into(),
                    String::from_utf8(bytes).map_err(io::Error::other)?,
                ),
                (TABLE.into(), table.to_string()),
            ],
            placement: None,
            text: None,
        });
        Ok(origin.save())
    }

    /// Raw Yrs session for fixed-slot trials. [super::room::Room] handles
    /// assignment, notification delivery and epoch changes for live replicas.
    pub fn join(actor: u8, state: &[u8]) -> io::Result<Self> {
        let replica = Replica::join(actor, state)?;
        if let Some(raw) = replica.store.field(TABLE_ONLY) {
            return Ok(Self {
                replica,
                base: serde_json::from_str(&raw).map_err(io::Error::other)?,
                book: None,
            });
        }
        let bytes = replica
            .store
            .field(BOOK)
            .ok_or_else(|| invalid("missing imported workbook"))?;
        let id = replica
            .store
            .field(TABLE)
            .and_then(|s| s.parse().ok())
            .ok_or_else(|| invalid("missing table ID"))?;
        let Document::Sheet(book) = load_with_ids(bytes.as_bytes())? else {
            return Err(invalid("invalid workbook"));
        };
        let base = find_table(&book, id)?.clone();
        Ok(Self {
            replica,
            base,
            book: Some(book),
        })
    }

    pub(super) fn column(block: &BlockView) -> Option<Column> {
        let mut c: Column =
            serde_json::from_str(block.attrs.get(DEFINITION)?).expect("stored column");
        if let Some(f) = block.attrs.get(FORMULA) {
            c.formula = Some(f.clone());
        }
        Some(c)
    }

    pub(super) fn register(
        view: &View,
        id: Id,
        key: &str,
        decode: impl Fn(&str) -> Value,
    ) -> Option<CellState> {
        let block = view.blocks.iter().find(|b| b.id == id)?;
        let value = decode(block.attrs.get(key)?);
        let history = view
            .attribute_history
            .get(&(id, key.to_owned()))?
            .iter()
            .map(|v| (v.at.actor, v.at.sequence(), decode(&v.value)))
            .collect();
        Some(CellState { value, history })
    }

    fn projected_table(&self, view: &View) -> TableSheet {
        let mut table = self.base.clone();
        table.columns = view.blocks.iter().filter_map(Self::column).collect();
        let rows: BTreeMap<_, _> = table.rows.iter().map(|r| (r.id, r)).collect();
        table.rows = view
            .blocks
            .iter()
            .filter_map(|b| {
                let mut row = (*rows.get(&b.id)?).clone();
                // Preserve unknown cells from the imported table; drop only declared
                // columns that were deleted. New columns get explicit null on every row.
                for c in &self.base.columns {
                    row.cells.remove(&c.id.to_string());
                }
                for c in &table.columns {
                    let key = c.id.to_string();
                    let value = if c.is_computed() {
                        Value::Null
                    } else {
                        b.attrs
                            .get(&key)
                            .map_or(Value::Null, |v| serde_json::from_str(v).unwrap())
                    };
                    row.cells.insert(key, value);
                }
                Some(row)
            })
            .collect();
        table
    }

    pub fn table(&self) -> TableSheet {
        self.projected_table(&self.replica.view())
    }

    pub(super) fn workbook(&self, view: &View) -> io::Result<SheetFile> {
        let mut book = self
            .book
            .clone()
            .ok_or_else(|| invalid("import a complete workbook before saving JSheet"))?;
        for sheet in &mut book.sheets {
            match sheet {
                Sheet::Table(t) if t.id == self.base.id => *t = self.projected_table(view),
                Sheet::Layout(layout) => {
                    let Some(b) = view.blocks.iter().find(|b| b.id == layout.id) else {
                        continue;
                    };
                    for cell in &mut layout.cells {
                        if let Some(f) = b.attrs.get(&cell.reference.to_ascii_uppercase()) {
                            cell.value = f.clone().into();
                        }
                    }
                }
                _ => {}
            }
        }
        Ok(book)
    }

    pub fn snapshot(&self) -> io::Result<Vec<u8>> {
        self.replica.check_births()?;
        let book = self.workbook(&self.replica.view())?;
        let mut names = BTreeSet::new();
        if !find_table(&book, self.base.id)?
            .columns
            .iter()
            .all(|c| names.insert(&c.name))
        {
            return Err(invalid(
                "concurrent columns have the same name; resolve the duplicate before saving",
            ));
        }
        save(&Document::Sheet(book), SaveMode::SingleText).map_err(io::Error::other)
    }

    pub fn state(&mut self) -> Vec<u8> {
        self.replica.save()
    }
    pub fn state_vector(&self) -> Vec<u8> {
        self.replica.store.state_vector()
    }
    pub fn receive(&mut self, frame: &[u8]) -> io::Result<()> {
        self.replica.store.apply_bytes(frame)
    }
    pub fn notifications(&self) -> BTreeSet<Revival> {
        self.replica.notifications()
    }

    pub fn set(&mut self, row: Id, column: Id, value: Value) -> io::Result<Vec<u8>> {
        let table = self.table();
        let col = table
            .columns
            .iter()
            .find(|c| c.id == column)
            .ok_or_else(|| invalid("missing column"))?;
        if !table.rows.iter().any(|r| r.id == row)
            || !col.allows_scalar_edit()
            || value.is_object()
            || value.is_array()
        {
            return Err(invalid(
                "expected a visible row, scalar value and editable input column",
            ));
        }
        let value = if let Value::String(s) = value {
            Value::String(text::normalized(&s)?)
        } else {
            value
        };
        if self.book.is_some() {
            let mut book = self.workbook(&self.replica.view())?;
            let selected = book
                .sheets
                .iter_mut()
                .find(|s| sheet_info(s).0 == self.base.id)
                .unwrap();
            let Sheet::Table(t) = selected else {
                unreachable!()
            };
            let key = column.to_string();
            t.rows
                .iter_mut()
                .find(|r| r.id == row)
                .unwrap()
                .cells
                .insert(key.clone(), value.clone());
            let target = office_core::IssueTarget::TableCell { row, column: key };
            if office_core::validate(&Document::Sheet(book))
                .iter()
                .any(|i| i.target.as_ref() == Some(&target) && i.code == "cell_type")
            {
                return Err(invalid("cell value is incompatible with its column type"));
            }
        }
        let (mut change, at) = self.replica.prepare(&Op::SetAttr {
            id: row,
            key: column.to_string(),
            value: value.to_string(),
        });
        self.replica.record_life(&mut change, column, &at, false);
        Ok(self.replica.store.commit(change))
    }

    pub fn delete_row(&mut self, row: Id) -> io::Result<Vec<u8>> {
        if !self.base.rows.iter().any(|r| r.id == row) || !self.replica.visible(row) {
            return Err(invalid("row is not visible"));
        }
        Ok(self.replica.apply(&Op::Delete { id: row }))
    }

    pub fn cell(&self, row: Id, column: Id) -> Option<CellState> {
        let view = self.replica.view();
        if !self.base.rows.iter().any(|r| r.id == row)
            || !view.blocks.iter().any(|b| b.id == row)
            || !view
                .blocks
                .iter()
                .any(|b| b.id == column && b.attrs.contains_key(DEFINITION))
        {
            return None;
        }
        Some(
            Self::register(&view, row, &column.to_string(), |v| {
                serde_json::from_str(v).unwrap()
            })
            .unwrap_or(CellState {
                value: Value::Null,
                history: vec![],
            }),
        )
    }
}

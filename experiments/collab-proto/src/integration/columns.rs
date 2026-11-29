use super::{
    CellState, SheetTrial,
    cells::{DEFINITION, FORMULA},
    invalid, text,
};
use crate::{Id, Op, Replica, Store, YrsStore};
use office_core::{Column, Sheet, TableSheet};
use serde_json::Value;
use std::io;

fn expression(s: &str) -> io::Result<String> {
    let s = text::normalized(s)?;
    if s.trim()
        .strip_prefix('=')
        .is_none_or(|tail| tail.trim().is_empty())
    {
        return Err(invalid("a formula requires = and an expression"));
    }
    Ok(s)
}

fn has_id(value: &Value, id: &str) -> bool {
    match value {
        Value::Object(o) => {
            o.get("id").and_then(Value::as_str) == Some(id) || o.values().any(|v| has_id(v, id))
        }
        Value::Array(a) => a.iter().any(|v| has_id(v, id)),
        _ => false,
    }
}

// A call such as IF(数量=1,"品目","別") has only one column dependency.
// The product evaluator also accepts exact names containing punctuation. If a
// quote is part of an identifier, retain possible references conservatively.
fn references(formula: &str, table: &TableSheet, col: &Column, local: bool, by_name: bool) -> bool {
    let mut source = String::new();
    let mut quoted = false;
    let mut escaped = false;
    let mut quoted_identifier = table
        .columns
        .iter()
        .map(|c| c.name.as_str())
        .chain([col.name.as_str(), table.name.as_str()])
        .any(|name| name.contains('"') && formula.contains(name));
    for ch in formula.chars() {
        if quoted {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                quoted = false;
            }
        } else if ch == '"' {
            if source
                .trim_end()
                .chars()
                .next_back()
                .is_some_and(|prev| !"+-*/(,=".contains(prev))
            {
                quoted_identifier = true;
            }
            quoted = true;
            source.push('"');
        } else {
            source.push(ch);
        }
    }
    let source = if quoted_identifier { formula } else { &source };
    let delimiter = |c: char| "+-*/(),=:\"".contains(c);
    let token = |name: &str| {
        source.match_indices(name).any(|(i, _)| {
            source[..i]
                .trim_end()
                .chars()
                .next_back()
                .is_none_or(delimiter)
                && source[i + name.len()..]
                    .trim_start()
                    .chars()
                    .next()
                    .is_none_or(delimiter)
        })
    };
    let table_id = table.id.to_string();
    let column_id = col.id.to_string();
    let matches = |c: &str| {
        (local && token(c))
            || [&table.name, &table_id]
                .iter()
                .any(|t| token(&format!("{t}.{c}")))
    };
    matches(&column_id) || (by_name && matches(&col.name))
}

impl SheetTrial {
    pub(super) fn insert_column(
        origin: &mut Replica<YrsStore>,
        col: &Column,
        after: Option<Id>,
        deps: &[Id],
    ) -> Vec<u8> {
        let (mut c, at) = origin.prepare(&Op::Insert {
            id: col.id,
            after,
            text: String::new(),
        });
        c.attribute(col.id, DEFINITION, serde_json::to_string(col).unwrap(), &at);
        if let Some(f) = &col.formula {
            c.attribute(col.id, FORMULA, f.clone(), &at);
        }
        for &id in deps {
            if id != col.id {
                origin.record_life(&mut c, id, &at, false);
            }
        }
        origin.store.commit(c)
    }

    pub fn add_column(&mut self, mut col: Column, after: Option<Id>) -> io::Result<Vec<u8>> {
        let table = self.table();
        let doc = if let Some(b) = &self.book {
            serde_json::to_value(b)
        } else {
            serde_json::to_value(&self.base)
        }
        .map_err(io::Error::other)?;
        if self.replica.store.order().iter().any(|p| p.id == col.id)
            || has_id(&doc, &col.id.to_string())
        {
            return Err(invalid("column needs a fresh workbook-wide ID"));
        }
        col.name = text::normalized(&col.name)?;
        if col.name.trim().is_empty() || table.columns.iter().any(|c| c.name == col.name) {
            return Err(invalid("column name must be nonempty and unique"));
        }
        if after.is_some_and(|a| !table.columns.iter().any(|c| c.id == a)) {
            return Err(invalid("column anchor is not visible"));
        }
        let mut deps = vec![];
        if col.is_computed() {
            let f = expression(col.formula.as_deref().unwrap_or(""))?;
            deps = self.dependencies(&table, &f, true)?;
            col.formula = Some(f);
        }
        Ok(Self::insert_column(&mut self.replica, &col, after, &deps))
    }

    pub fn move_column(&mut self, id: Id, after: Option<Id>) -> io::Result<Vec<u8>> {
        let table = self.table();
        let visible = |id| table.columns.iter().any(|c| c.id == id);
        if !visible(id) || after.is_some_and(|a| a == id || !visible(a)) {
            return Err(invalid("invalid column or anchor"));
        }
        Ok(self.replica.apply(&Op::Move { id, after }))
    }

    fn dependencies(&self, table: &TableSheet, formula: &str, local: bool) -> io::Result<Vec<Id>> {
        let view = self.replica.view();
        for ((id, key), versions) in &view.attribute_history {
            if key != DEFINITION || table.columns.iter().any(|c| c.id == *id) {
                continue;
            }
            let col: Column = serde_json::from_str(&versions[0].value).expect("column definition");
            let name_is_unused = !table.columns.iter().any(|c| c.name == col.name);
            if references(formula, table, &col, local, name_is_unused) {
                return Err(invalid("formula refers to a deleted column"));
            }
        }
        Ok(table
            .columns
            .iter()
            .filter(|c| references(formula, table, c, local, true))
            .map(|c| c.id)
            .collect())
    }

    pub fn delete_column(&mut self, id: Id) -> io::Result<Vec<u8>> {
        let view = self.replica.view();
        let table = self.table();
        let col = table
            .columns
            .iter()
            .find(|c| c.id == id)
            .ok_or_else(|| invalid("column is not visible"))?;
        // A duplicate name still resolves after removing one of its columns.
        // An explicit ULID always names just one column.
        let unique_name = table.columns.iter().filter(|c| c.name == col.name).count() == 1;
        let uses = |t: &TableSheet| {
            t.columns.iter().any(|c| {
                c.id != id
                    && c.formula
                        .as_ref()
                        .is_some_and(|f| references(f, &table, col, t.id == table.id, unique_name))
            })
        };
        let used = if self.book.is_some() {
            self.workbook(&view)?.sheets.iter().any(|s| match s {
                Sheet::Table(t) => uses(t),
                Sheet::Layout(l) => l.cells.iter().any(|cell| {
                    cell.value.as_str().is_some_and(|f| {
                        f.trim_start().starts_with('=')
                            && references(f, &table, col, false, unique_name)
                    })
                }),
                Sheet::Unknown { .. } => false,
            })
        } else {
            uses(&table)
        };
        if used {
            return Err(invalid("another formula still uses this column"));
        }
        Ok(self.replica.apply(&Op::Delete { id }))
    }

    fn write_formula(
        &mut self,
        id: Id,
        key: &str,
        formula: &str,
        local: bool,
    ) -> io::Result<Vec<u8>> {
        let value = expression(formula)?;
        let deps = self.dependencies(&self.table(), &value, local)?;
        let (mut change, at) = self.replica.prepare(&Op::SetAttr {
            id,
            key: key.into(),
            value,
        });
        // These causal touches make a simultaneous deletion of a newly needed
        // input lose, even when that input's cell value did not itself change.
        for dep in deps {
            if dep != id {
                self.replica.record_life(&mut change, dep, &at, false);
            }
        }
        Ok(self.replica.store.commit(change))
    }

    pub fn set_formula(&mut self, column: Id, formula: &str) -> io::Result<Vec<u8>> {
        if !self
            .table()
            .columns
            .iter()
            .any(|c| c.id == column && c.is_computed())
        {
            return Err(invalid(
                "use an existing formula column or add a new computed column",
            ));
        }
        self.write_formula(column, FORMULA, formula, true)
    }

    pub fn set_layout_formula(
        &mut self,
        sheet: Id,
        reference: &str,
        formula: &str,
    ) -> io::Result<Vec<u8>> {
        let key = reference.to_ascii_uppercase();
        if !self.book.as_ref().is_some_and(|b| {
            b.sheets
                .iter()
                .any(|s| matches!(s,Sheet::Layout(l) if l.id==sheet))
        }) || self.layout_formula_history(sheet, &key).is_none()
        {
            return Err(invalid("target is not an existing layout formula cell"));
        }
        self.write_formula(sheet, &key, formula, false)
    }

    pub fn formula_history(&self, column: Id) -> Option<CellState> {
        Self::register(&self.replica.view(), column, FORMULA, |s| s.into())
    }
    pub fn layout_formula_history(&self, sheet: Id, reference: &str) -> Option<CellState> {
        Self::register(
            &self.replica.view(),
            sheet,
            &reference.to_ascii_uppercase(),
            |s| s.into(),
        )
    }
}

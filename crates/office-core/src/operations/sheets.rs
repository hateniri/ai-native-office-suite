use super::{Change, MAX_BATCH, Problem, Result, done, fresh_id, removed};
use crate::{Cell, Column, Extra, Id, Row, Sheet, SheetFile, TableSheet, validation::valid_cell};
use serde_json::{Map, Value, json};
use std::collections::HashSet;

pub fn sheet_info(sheet: &Sheet) -> (Id, &str, &str) {
    match sheet {
        Sheet::Table(s) => (s.id, &s.name, "table"),
        Sheet::Layout(s) => (s.id, &s.name, "layout"),
        Sheet::Unknown { raw } => (
            raw["id"]
                .as_str()
                .unwrap()
                .parse()
                .expect("validated sheet ID"),
            raw.get("name").and_then(Value::as_str).unwrap_or(""),
            raw["kind"].as_str().unwrap_or("unknown"),
        ),
    }
}
fn unique<T>(mut it: impl Iterator<Item = T>, path: &str, key: &str) -> Result<T> {
    let first = it.next().ok_or_else(|| Problem::missing(path, key))?;
    if it.next().is_some() {
        return Err(Problem::invalid(
            path,
            format!("指定が一意ではありません: {key}"),
        ));
    }
    Ok(first)
}
fn sheet_index(book: &SheetFile, key: &str) -> Result<usize> {
    unique(
        book.sheets.iter().enumerate().filter_map(|(i, s)| {
            let (id, name, _) = sheet_info(s);
            (key == name || key == id.to_string()).then_some(i)
        }),
        "/sheet",
        key,
    )
}
pub fn find_sheet<'a>(book: &'a SheetFile, key: &str) -> Result<&'a Sheet> {
    Ok(&book.sheets[sheet_index(book, key)?])
}
pub fn column<'a>(table: &'a TableSheet, key: &str) -> Result<&'a Column> {
    unique(
        table
            .columns
            .iter()
            .filter(|c| c.name == key || c.id.to_string() == key),
        "/column",
        key,
    )
}
/// Return one-based (column, row) for a single A1 reference.
pub fn cell_address(reference: &str) -> Result<(u32, u32)> {
    let invalid = || {
        Problem::invalid(
            "/ref",
            format!("A1 形式の座標を指定してください: {reference}"),
        )
    };
    let split = reference
        .bytes()
        .position(|b| b.is_ascii_digit())
        .ok_or_else(invalid)?;
    let (letters, digits) = reference.split_at(split);
    if letters.is_empty() || digits.starts_with('0') || !digits.bytes().all(|b| b.is_ascii_digit())
    {
        return Err(invalid());
    }
    let mut col = 0u32;
    for b in letters.bytes() {
        if !b.is_ascii_alphabetic() {
            return Err(invalid());
        }
        col = col
            .checked_mul(26)
            .and_then(|n| n.checked_add(u32::from(b.to_ascii_uppercase() - b'A') + 1))
            .ok_or_else(invalid)?;
    }
    Ok((col, digits.parse().map_err(|_| invalid())?))
}
fn check_len(n: usize, path: &str) -> Result<()> {
    if n == 0 || n > MAX_BATCH {
        return Err(Problem::invalid(path, "1～1000 件ずつ指定してください。"));
    }
    Ok(())
}
fn values(table: &TableSheet, input: Map<String, Value>) -> Result<Extra> {
    let mut cells = Extra::new();
    for (name, mut value) in input {
        let location = format!("/cells/{name}");
        let col = column(table, &name).map_err(|mut e| {
            e.location = location.clone();
            e
        })?;
        crate::normalize_value(&mut value, &location, &mut false)
            .map_err(|e| Problem::invalid(&e.location, e.message))?;
        if !col.allows_scalar_edit() || !valid_cell(col, &value) {
            return Err(Problem::invalid(
                &location,
                format!("列「{name}」に適用できない値または計算列です。"),
            ));
        }
        if cells.insert(col.id.to_string(), value).is_some() {
            return Err(Problem::invalid(
                &location,
                "同じ列が二重に指定されています。",
            ));
        }
    }
    Ok(cells)
}
pub(crate) fn new_row(table: &TableSheet, input: Extra, require_all: bool) -> Result<Row> {
    let mut cells = values(table, input)?;
    for col in &table.columns {
        let key = col.id.to_string();
        if require_all && col.allows_scalar_edit() && !cells.contains_key(&key) {
            return Err(Problem::invalid(
                &format!("/cells/{}", col.name),
                "この列の値が不足しています。空欄は null で指定してください。",
            ));
        }
        cells.entry(key).or_insert(Value::Null);
    }
    Ok(Row {
        id: fresh_id()?,
        cells,
        extra: Extra::new(),
    })
}
/// The Web grid writes scalars and never replaces a structured cell. Model
/// clients can also supply validated rich cells. Both may fill an empty
/// position inside a layout grid.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum CellWrite {
    Scalar,
    Model,
}

pub(crate) fn set_row_cells(
    table: &mut TableSheet,
    id: Id,
    input: Extra,
    mode: CellWrite,
) -> Result<bool> {
    let cells = values(table, input)?;
    let row = unique(
        table.rows.iter_mut().filter(|r| r.id == id),
        "/updates/row_id",
        &id.to_string(),
    )?;
    let mut changed = false;
    for (key, value) in cells {
        let previous = row.cells.entry(key).or_insert(Value::Null);
        changed |= assign(previous, value, mode)?;
    }
    Ok(changed)
}

fn assign(current: &mut Value, next: Value, mode: CellWrite) -> Result<bool> {
    if mode == CellWrite::Scalar && (current.is_array() || current.is_object()) {
        return Err(Problem::invalid("/value", "構造化セルは読み取り専用です。"));
    }
    if *current == next {
        return Ok(false);
    }
    *current = next;
    Ok(true)
}

pub(crate) fn set_layout_cell(
    sheet: &mut crate::LayoutSheet,
    reference: &str,
    mut next: Value,
    mode: CellWrite,
) -> Result<bool> {
    let (rows, columns) = (sheet.grid.rows, sheet.grid.columns);
    let in_grid = || match cell_address(reference)? {
        (col, row) if row <= rows && col <= columns => Ok(()),
        _ => Err(Problem::invalid("/ref", "帳票のグリッド範囲外です。")),
    };
    if mode == CellWrite::Model {
        in_grid()?;
    }
    crate::normalize_value(&mut next, "/value", &mut false)
        .map_err(|e| Problem::invalid(&e.location, e.message))?;
    let indices = sheet
        .cells
        .iter()
        .enumerate()
        .filter_map(|(i, c)| c.reference.eq_ignore_ascii_case(reference).then_some(i));
    match unique(indices, "/ref", reference) {
        Ok(i) => assign(&mut sheet.cells[i].value, next, mode),
        // Clearing a position that was never stored is not a change.
        Err(p) if p.code == "not_found" && mode == CellWrite::Scalar && next.is_null() => Ok(false),
        Err(p) if p.code == "not_found" => {
            in_grid()?;
            sheet.cells.push(Cell {
                reference: reference.to_ascii_uppercase(),
                value: next,
                style: None,
                format: None,
                extra: Extra::new(),
            });
            Ok(true)
        }
        Err(p) => Err(p),
    }
}
pub(super) fn apply(book: &mut SheetFile, change: Change) -> Result<(Value, Option<Value>)> {
    let name = match &change {
        Change::SheetAppendRows { sheet, .. }
        | Change::SheetDeleteRows { sheet, .. }
        | Change::SheetUpdateRows { sheet, .. }
        | Change::SheetSetCell { sheet, .. } => sheet,
        _ => return Err(Problem::unsupported("表計算の変更を指定してください。")),
    };
    let index = sheet_index(book, name)?;
    Ok(match (&mut book.sheets[index], change) {
        (Sheet::Table(t), Change::SheetAppendRows { rows, .. }) => {
            check_len(rows.len(), "/rows")?;
            if rows.iter().map(Map::len).sum::<usize>() > MAX_BATCH {
                return Err(Problem::invalid("/rows", "一括指定は1000セルまでです。"));
            }
            let mut ids = Vec::new();
            for input in rows {
                let row = new_row(t, input, false)?;
                ids.push(row.id);
                t.rows.push(row);
            }
            done(json!({"appended_count":ids.len(),"row_ids":ids}))
        }
        (Sheet::Table(t), Change::SheetUpdateRows { updates, .. }) => {
            check_len(updates.len(), "/updates")?;
            if updates.iter().map(|u| u.cells.len()).sum::<usize>() > MAX_BATCH {
                return Err(Problem::invalid("/updates", "一括指定は1000セルまでです。"));
            }
            let mut seen = HashSet::new();
            for update in updates {
                if !seen.insert(update.row_id) {
                    return Err(Problem::invalid("/updates", "同じ行が重複しています。"));
                }
                set_row_cells(t, update.row_id, update.cells, CellWrite::Model)?;
            }
            done(json!({"updated_count":seen.len()}))
        }
        (Sheet::Table(t), Change::SheetDeleteRows { row_ids, .. }) => {
            check_len(row_ids.len(), "/row_ids")?;
            let ids: HashSet<_> = row_ids.iter().copied().collect();
            if ids.len() != row_ids.len() {
                return Err(Problem::invalid("/row_ids", "行 ID が重複しています。"));
            }
            let mut rows = vec![];
            for (i, r) in t.rows.iter().enumerate() {
                if ids.contains(&r.id) {
                    rows.push(json!({"index":i,"row":r}));
                }
            }
            if rows.len() != ids.len() {
                return Err(Problem::missing("/row_ids", "対象行が見つかりません。"));
            }
            t.rows.retain(|r| !ids.contains(&r.id));
            removed(json!({"sheet_id":t.id,"rows":rows}))
        }
        (
            Sheet::Layout(s),
            Change::SheetSetCell {
                reference, value, ..
            },
        ) => {
            set_layout_cell(s, &reference, value, CellWrite::Model)?;
            done(json!({}))
        }
        _ => {
            return Err(Problem::unsupported(
                "対象シートの種類と操作が一致しません。",
            ));
        }
    })
}

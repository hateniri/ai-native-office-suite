use super::{
    CellTarget, CellValue, SheetEditError, StructureError, extensions, geometry::Splice, layout,
    references, unique,
};
use crate::operations::{self, CellWrite, set_layout_cell, set_row_cells};
use crate::{Column, Extra, Id, Row, SaveError, Sheet, SheetFile, TableSheet};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashSet;

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SheetOperationEdit {
    pub sheet_id: Id,
    pub operation: SheetOperation,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum SheetOperation {
    Paste {
        cells: Vec<CellPatch>,
    },
    LayoutSplice {
        change: Splice,
    },
    RestoreLayout {
        #[serde(with = "wire_json")]
        delta: Box<layout::LayoutUndo>,
    },
    SetWidth {
        column: u32,
        width_px: Option<u32>,
    },
    RestoreWidth {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        seal: Option<String>,
        column: u32,
        width_px: Option<String>,
    },
    InsertRow {
        index: usize,
        row: Row,
    },
    RestoreRow {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        seal: Option<String>,
        index: usize,
        row_json: String,
    },
    RestoreColumn {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        seal: Option<String>,
        index: usize,
        column_json: String,
        cells_json: String,
    },
    MoveRow {
        id: Id,
        index: usize,
        to: usize,
    },
    DeleteRow {
        index: usize,
        id: Id,
    },
    InsertColumn {
        index: usize,
        column: Box<Column>,
        #[serde(default)]
        cells: Extra,
    },
    RemoveInsertedColumn {
        index: usize,
        id: Id,
        after: String,
    },
    DeleteColumn {
        index: usize,
        id: Id,
    },
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CellPatch {
    pub target: CellTarget,
    /// None in an inverse removes a newly-created sparse cell. An explicit
    /// empty value retains an existing cell and all of its presentation data.
    pub value: Option<CellValue>,
}

pub(super) fn sheet_mut(book: &mut SheetFile, id: Id) -> Result<&mut Sheet, SaveError> {
    unique(
        book.sheets
            .iter_mut()
            .filter(|s| operations::sheet_info(s).0 == id),
        "シート",
    )
}

pub(super) fn previous(sheet: &Sheet, target: &CellTarget) -> Result<Option<CellValue>, SaveError> {
    match (sheet, target) {
        (Sheet::Table(t), CellTarget::Table { row_id, column_id }) => {
            let row = unique(t.rows.iter().filter(|r| r.id == *row_id), "行")?;
            Ok(row.cells.get(&column_id.to_string()).map(CellValue::from))
        }
        (Sheet::Layout(l), CellTarget::Layout { reference }) => Ok(l
            .cells
            .iter()
            .find(|c| c.reference.eq_ignore_ascii_case(reference))
            .map(|c| CellValue::from(&c.value))),
        _ => Err(SaveError(
            "対象のシートではこのセルを編集できません。".into(),
        )),
    }
}

pub(super) fn write(
    sheet: &mut Sheet,
    target: &CellTarget,
    value: Option<&CellValue>,
) -> Result<bool, SaveError> {
    if let Some(input) = value {
        let next = input.json()?;
        return match (sheet, target) {
            (Sheet::Table(t), CellTarget::Table { row_id, column_id }) => set_row_cells(
                t,
                *row_id,
                Extra::from_iter([(column_id.to_string(), next)]),
                CellWrite::Scalar,
            ),
            (Sheet::Layout(l), CellTarget::Layout { reference }) => {
                set_layout_cell(l, reference, next, CellWrite::Scalar)
            }
            _ => {
                return Err(SaveError(
                    "対象のシートではこのセルを編集できません。".into(),
                ));
            }
        }
        .map_err(|p| SaveError(p.message));
    }
    let (Sheet::Layout(l), CellTarget::Layout { reference }) = (sheet, target) else {
        return Err(SaveError("空き番地に戻せるのは帳票のセルだけです。".into()));
    };
    let Some(index) = l
        .cells
        .iter()
        .position(|c| c.reference.eq_ignore_ascii_case(reference))
    else {
        return Ok(false);
    };
    let c = &l.cells[index];
    if c.style.is_some()
        || c.format.is_some()
        || !c.extra.is_empty()
        || c.value.is_object()
        || c.value.is_array()
    {
        return Err(SaveError(
            "書式や構造化された内容を持つセルは空き番地に戻せません。".into(),
        ));
    }
    l.cells.remove(index);
    Ok(true)
}

pub(super) fn apply(
    book: &mut SheetFile,
    action: &SheetOperationEdit,
) -> Result<Option<SheetOperation>, SheetEditError> {
    let scope = (book.id, action.sheet_id);
    let restored = matches!(
        action.operation,
        SheetOperation::RestoreRow { .. }
            | SheetOperation::RestoreColumn { .. }
            | SheetOperation::RestoreWidth { .. }
    );
    let result = apply_inner(book, action, scope).map_err(|err| match err {
        SheetEditError::Save(e) if restored => SheetEditError::Restore(e),
        other => other,
    })?;
    let Some(mut inverse) = result else {
        return Ok(None);
    };
    match &mut inverse {
        SheetOperation::RestoreRow {
            index,
            row_json,
            seal,
        } => {
            *seal = Some(super::seal::issue("row", &(scope, index, row_json))?);
        }
        SheetOperation::RestoreColumn {
            index,
            column_json,
            cells_json,
            seal,
        } => {
            *seal = Some(super::seal::issue(
                "column",
                &(scope, index, column_json, cells_json),
            )?);
        }
        SheetOperation::RestoreWidth {
            column,
            width_px,
            seal,
        } => {
            *seal = Some(super::seal::issue("width", &(scope, column, width_px))?);
        }
        _ => {}
    }
    Ok(Some(inverse))
}

fn control_width(value: &crate::WidthPx) -> bool {
    use num_traits::ToPrimitive;
    let Ok(number) = serde_json::from_str(value.as_str()) else {
        return false;
    };
    let Ok(exact) = crate::operations::formula::exact_number(&number) else {
        return false;
    };
    exact.is_integer()
        && exact
            .to_integer()
            .to_u32()
            .is_some_and(|n| (1..=4096).contains(&n))
}

fn apply_inner(
    book: &mut SheetFile,
    action: &SheetOperationEdit,
    scope: (Id, Id),
) -> Result<Option<SheetOperation>, SheetEditError> {
    use SheetOperation::*;
    let i = layout::index(book, action.sheet_id)?;
    match &action.operation {
        LayoutSplice { change } => {
            return Ok(Some(RestoreLayout {
                delta: Box::new(layout::apply(book, i, *change)?),
            }));
        }
        RestoreLayout { delta } => {
            return Ok(Some(LayoutSplice {
                change: layout::restore(book, i, delta)?,
            }));
        }
        SetWidth { column, width_px } => {
            if width_px.is_some_and(|n| !(1..=4096).contains(&n)) {
                return Err(SaveError("列幅は1〜4096の整数で指定してください。".into()).into());
            }
            return Ok(width(
                &mut book.sheets[i],
                *column,
                width_px
                    .map(|n| crate::WidthPx::parse(&n.to_string()).map_err(SaveError))
                    .transpose()?,
            )?);
        }
        RestoreWidth {
            column,
            width_px,
            seal,
        } => {
            let value = width_px
                .as_deref()
                .map(crate::WidthPx::parse)
                .transpose()
                .map_err(SaveError)?;
            if value.as_ref().is_some_and(|v| !control_width(v))
                && !super::seal::valid("width", &(scope, column, width_px), seal.as_deref())?
            {
                return Err(SaveError("元に戻せません。列幅を確認してください。".into()).into());
            }
            return Ok(width(&mut book.sheets[i], *column, value)?);
        }
        RestoreRow {
            index,
            row_json,
            seal,
        } => {
            let trusted = super::seal::valid("row", &(scope, index, row_json), seal.as_deref())?;
            let row = serde_json::from_str(row_json).map_err(|e| SaveError(e.to_string()))?;
            return Ok(apply_table_or_paste(
                book,
                &SheetOperationEdit {
                    sheet_id: action.sheet_id,
                    operation: InsertRow { index: *index, row },
                },
                trusted,
            )
            .map_err(|e| SaveError(format!("元に戻せません。{e}")))?);
        }
        RestoreColumn {
            index,
            column_json,
            cells_json,
            seal,
        } => {
            let trusted = super::seal::valid(
                "column",
                &(scope, index, column_json, cells_json),
                seal.as_deref(),
            )?;
            let mut column: Column =
                serde_json::from_str(column_json).map_err(|e| SaveError(e.to_string()))?;
            crate::model::read_column_spelling(&mut column, column_json).map_err(SaveError)?;
            if !trusted && column.width_px.as_ref().is_some_and(|v| !control_width(v)) {
                return Err(SaveError("元に戻せません。列幅を確認してください。".into()).into());
            }
            let cells = serde_json::from_str(cells_json).map_err(|e| SaveError(e.to_string()))?;
            return Ok(apply_table_or_paste(
                book,
                &SheetOperationEdit {
                    sheet_id: action.sheet_id,
                    operation: InsertColumn {
                        index: *index,
                        column: Box::new(column),
                        cells,
                    },
                },
                trusted,
            )
            .map_err(|e| SaveError(format!("元に戻せません。{e}")))?);
        }
        RemoveInsertedColumn { after, .. } => {
            if state(book)? != *after {
                return Err(position_error().into());
            }
        }
        DeleteColumn { index, id } => {
            let Sheet::Table(t) = &book.sheets[i] else {
                return Err(position_error().into());
            };
            let c = t
                .columns
                .get(*index)
                .filter(|c| c.id == *id)
                .ok_or_else(position_error)?;
            if t.columns.len() == 1 {
                return Err(StructureError::new("structure_minimum").into());
            }
            references::scan(
                book,
                &references::Target::Column {
                    sheet: t.id,
                    name: &t.name,
                    column: c.id,
                    column_name: &c.name,
                },
            )?;
            extensions::table_column(book, t.id, *id, &c.name)?;
        }
        _ => {}
    }
    Ok(apply_table_or_paste(book, action, false)?)
}

fn width(
    sheet: &mut Sheet,
    column: u32,
    next: Option<crate::WidthPx>,
) -> Result<Option<SheetOperation>, SaveError> {
    if column == 0 {
        return Err(position_error());
    }
    let old = match sheet {
        Sheet::Table(t) => {
            let c = t
                .columns
                .get_mut((column - 1) as usize)
                .ok_or_else(position_error)?;
            if c.width_px == next {
                return Ok(None);
            }
            std::mem::replace(&mut c.width_px, next)
        }
        Sheet::Layout(l) if column <= l.grid.columns => {
            let widths = std::sync::Arc::make_mut(&mut l.grid.column_widths_px);
            if widths.get(&column) == next.as_ref() {
                return Ok(None);
            }
            match next {
                Some(w) => widths.insert(column, w),
                None => widths.remove(&column),
            }
        }
        _ => return Err(position_error()),
    };
    Ok(Some(SheetOperation::RestoreWidth {
        seal: None,
        column,
        width_px: old.map(|w| w.as_str().to_owned()),
    }))
}

fn apply_table_or_paste(
    book: &mut SheetFile,
    action: &SheetOperationEdit,
    restoring: bool,
) -> Result<Option<SheetOperation>, SaveError> {
    let inserted_id = match &action.operation {
        SheetOperation::InsertRow { row, .. } => Some(row.id),
        SheetOperation::InsertColumn { column, .. } => Some(column.id),
        _ => None,
    };
    if inserted_id.is_some_and(|id| book.id==id || book.sheets.iter().any(|s|
        operations::sheet_info(s).0==id || matches!(s,Sheet::Table(t) if t.rows.iter().any(|r|r.id==id) || t.columns.iter().any(|c|c.id==id)))) {
        return Err(SaveError("追加するIDは既に使われています。".into()));
    }
    let sheet = sheet_mut(book, action.sheet_id)?;
    match &action.operation {
        SheetOperation::RestoreRow { .. }
        | SheetOperation::RestoreColumn { .. }
        | SheetOperation::SetWidth { .. }
        | SheetOperation::RestoreWidth { .. }
        | SheetOperation::LayoutSplice { .. }
        | SheetOperation::RestoreLayout { .. } => unreachable!(),
        SheetOperation::InsertRow { index, row } => {
            let t = table(sheet)?;
            if *index > t.rows.len() {
                return Err(position_error());
            }
            let mut row = row.clone();
            for column in &t.columns {
                let value = row
                    .cells
                    .entry(column.id.to_string())
                    .or_insert(Value::Null);
                if !restoring && !crate::validation::valid_cell(column, value) {
                    return Err(SaveError(format!(
                        "列「{}」の値を確認してください。",
                        column.name
                    )));
                }
            }
            let id = row.id;
            t.rows.insert(*index, row);
            Ok(Some(SheetOperation::DeleteRow { index: *index, id }))
        }
        SheetOperation::MoveRow { index, to, id } => {
            let t = table(sheet)?;
            if index.abs_diff(*to) != 1
                || *to >= t.rows.len()
                || t.rows.get(*index).map(|r| r.id) != Some(*id)
            {
                return Err(position_error());
            }
            t.rows.swap(*index, *to);
            Ok(Some(SheetOperation::MoveRow {
                id: *id,
                index: *to,
                to: *index,
            }))
        }
        SheetOperation::DeleteRow { index, id } => {
            let t = table(sheet)?;
            if t.rows.get(*index).map(|r| r.id) != Some(*id) {
                return Err(position_error());
            }
            let row = t.rows.remove(*index);
            Ok(Some(SheetOperation::RestoreRow {
                seal: None,
                index: *index,
                row_json: json_text(&row)?,
            }))
        }
        SheetOperation::InsertColumn {
            index,
            column,
            cells,
        } => {
            let t = table(sheet)?;
            if *index > t.columns.len() {
                return Err(position_error());
            }
            if column.name.trim().is_empty() || t.columns.iter().any(|c| c.name == column.name) {
                return Err(SaveError("既存の列と異なる列名を指定してください。".into()));
            }
            let key = column.id.to_string();
            let mut restored = 0;
            for row in &mut t.rows {
                let stored = cells.get(&row.id.to_string());
                restored += usize::from(stored.is_some());
                let value = stored.cloned().unwrap_or(Value::Null);
                if row.cells.contains_key(&key)
                    || !restoring && !crate::validation::valid_cell(column, &value)
                {
                    return Err(SaveError("追加する列のセルを復元できません。".into()));
                }
                row.cells.insert(key.clone(), value);
            }
            if restored != cells.len() {
                return Err(SaveError("復元先の行がありません。".into()));
            }
            t.columns.insert(*index, column.as_ref().clone());
            Ok(Some(SheetOperation::RemoveInsertedColumn {
                index: *index,
                id: column.id,
                after: state(book)?,
            }))
        }
        SheetOperation::DeleteColumn { index, id }
        | SheetOperation::RemoveInsertedColumn { index, id, .. } => {
            let t = table(sheet)?;
            if t.columns.get(*index).map(|c| c.id) != Some(*id) {
                return Err(position_error());
            }
            let column = t.columns.remove(*index);
            let key = id.to_string();
            let cells: Extra = t
                .rows
                .iter_mut()
                .filter_map(|r| r.cells.remove(&key).map(|v| (r.id.to_string(), v)))
                .collect();
            Ok(Some(SheetOperation::RestoreColumn {
                seal: None,
                index: *index,
                column_json: json_text(&column)?,
                cells_json: json_text(&cells)?,
            }))
        }
        SheetOperation::Paste { cells } => {
            if cells.is_empty() || cells.len() > operations::MAX_BATCH {
                return Err(SaveError(format!(
                    "1〜{}セルの範囲を指定してください。",
                    operations::MAX_BATCH
                )));
            }
            let mut seen = HashSet::new();
            let mut back = Vec::new();
            for cell in cells {
                let mut target = cell.target.clone();
                if let CellTarget::Layout { reference } = &mut target {
                    reference.make_ascii_uppercase();
                }
                if !seen.insert(target.clone()) {
                    return Err(SaveError("貼り付け先が重複しています。".into()));
                }
                let value = previous(sheet, &target)?;
                if write(sheet, &target, cell.value.as_ref())? {
                    back.push(CellPatch { target, value });
                }
            }
            back.reverse();
            Ok((!back.is_empty()).then_some(SheetOperation::Paste { cells: back }))
        }
    }
}

fn table(sheet: &mut Sheet) -> Result<&mut TableSheet, SaveError> {
    if let Sheet::Table(t) = sheet {
        Ok(t)
    } else {
        Err(SaveError("明細シートを指定してください。".into()))
    }
}

fn position_error() -> SaveError {
    SaveError("対象の行・列の位置とIDを確認してください。".into())
}

// An insertion can resolve a previously missing name. Its inverse may restore
// that exact prior state, provided no intervening edit changed the workbook.
fn state(book: &SheetFile) -> Result<String, SaveError> {
    use sha2::{Digest, Sha256};
    let mut hash = Sha256::new();
    serde_json::to_writer(
        &mut hash,
        &(
            &book.sheets,
            &book.named_ranges,
            &book.extra,
            &book.meta.extra,
            &book.themes,
        ),
    )
    .map_err(|e| SaveError(e.to_string()))?;
    Ok(format!("{:x}", hash.finalize()))
}

fn json_text<T: Serialize>(value: &T) -> Result<String, SaveError> {
    serde_json::to_string(value).map_err(|e| SaveError(e.to_string()))
}

// JSON embedded in an inverse retains opaque numbers and cell values across
// JavaScript clients, whose JSON.parse otherwise rounds them to binary64.
mod wire_json {
    use serde::{Deserialize, Deserializer, Serialize, Serializer, de};
    pub(super) fn serialize<T: Serialize, S: Serializer>(
        value: &T,
        s: S,
    ) -> Result<S::Ok, S::Error> {
        s.serialize_str(&serde_json::to_string(value).map_err(serde::ser::Error::custom)?)
    }
    pub(super) fn deserialize<'de, T: de::DeserializeOwned, D: Deserializer<'de>>(
        d: D,
    ) -> Result<T, D::Error> {
        serde_json::from_str(&String::deserialize(d)?).map_err(de::Error::custom)
    }
}

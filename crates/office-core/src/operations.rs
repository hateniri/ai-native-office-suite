//! Document operations shared by local clients. Changes are staged on a clone
//! and checked by the same readers and writers as an interactive edit.
mod blocks;
pub(crate) mod formula;
mod sheets;
pub use blocks::{
    BlockRange, Position, block_text, count_blocks, heading_level, select_blocks, walk_blocks,
};
pub(crate) use blocks::{CellText, cell_text};
pub use formula::{Evaluator, computed_rows};
pub(crate) use sheets::{CellWrite, new_row, set_layout_cell, set_row_cells};
pub use sheets::{cell_address, column, find_sheet, sheet_info};

use crate::{Document, Id, SaveError, edit, validate};
use serde::Deserialize;
use serde_json::{Map, Value, json};

#[derive(Debug)]
pub struct Problem {
    pub code: &'static str,
    pub kind: Option<&'static str>,
    pub location: String,
    pub message: String,
}
impl Problem {
    pub fn invalid(location: &str, message: impl ToString) -> Self {
        Self {
            code: "validation_failed",
            kind: None,
            location: location.into(),
            message: message.to_string(),
        }
    }
    pub fn missing(location: &str, message: impl ToString) -> Self {
        Self {
            code: "not_found",
            ..Self::invalid(location, message)
        }
    }
    pub fn unsupported(message: impl ToString) -> Self {
        Self {
            code: "unsupported",
            ..Self::invalid("/", message)
        }
    }
}
impl From<SaveError> for Problem {
    fn from(e: SaveError) -> Self {
        Self::invalid("/", e)
    }
}
pub type Result<T> = std::result::Result<T, Problem>;
pub const MAX_BATCH: usize = 1000;

#[derive(Deserialize)]
#[serde(tag = "operation", rename_all = "snake_case", deny_unknown_fields)]
pub enum Change {
    DocInsertBlock {
        position: Position,
        block: Value,
    },
    DocUpdateBlock {
        block_id: Id,
        block: Value,
    },
    DocReplaceText {
        find: String,
        replace: String,
        #[serde(default)]
        scope: BlockRange,
    },
    DocMoveBlock {
        block_id: Id,
        new_position: Position,
    },
    DocDeleteBlock {
        block_id: Id,
    },
    DocUpdateMeta {
        meta: Map<String, Value>,
    },
    SheetAppendRows {
        sheet: String,
        rows: Vec<Map<String, Value>>,
    },
    SheetUpdateRows {
        sheet: String,
        updates: Vec<RowUpdate>,
    },
    SheetSetCell {
        sheet: String,
        #[serde(rename = "ref")]
        reference: String,
        value: Value,
    },
    SheetDeleteRows {
        sheet: String,
        row_ids: Vec<Id>,
    },
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RowUpdate {
    pub row_id: Id,
    pub cells: Map<String, Value>,
}

pub struct Prepared {
    pub bytes: Option<Vec<u8>>,
    pub result: Value,
    /// For confirmation and the recoverable deletion store, never the audit log.
    pub removed: Option<Value>,
}

pub fn prepare(source: &[u8], original: &Document, change: Change) -> Result<Prepared> {
    if source.starts_with(b"PK\x03\x04") {
        return Err(Problem::unsupported("パッケージは読み取り専用です。"));
    }
    let mut next = original.clone();
    let (result, removed) = match &mut next {
        Document::Doc(d) => blocks::apply(d, change)?,
        Document::Sheet(s) => sheets::apply(s, change)?,
        _ => {
            return Err(Problem::unsupported(
                "この形式では指定の変更を適用できません。",
            ));
        }
    };
    let bytes = if &next == original {
        None
    } else {
        if let Some(issue) = validate(&next)
            .into_iter()
            .find(|issue| issue.code != "non_nfc")
        {
            return Err(Problem::invalid(&issue.location, issue.message));
        }
        Some(match next {
            Document::Doc(d) => edit::checked_jmd_save(d)?,
            book => {
                // Verify that unchanged source extensions and explicit members survive
                // canonicalization before allowing a structural update or row removal.
                edit::checked_json_save(source, original.clone())?;
                edit::checked_json_model(book)?
            }
        })
    };
    Ok(Prepared {
        bytes,
        result,
        removed,
    })
}

fn fresh_id() -> Result<Id> {
    Id::generate().map_err(|e| Problem::invalid("/id", e))
}
fn done(result: Value) -> (Value, Option<Value>) {
    (result, None)
}
fn removed(diff: Value) -> (Value, Option<Value>) {
    (json!({}), Some(diff))
}

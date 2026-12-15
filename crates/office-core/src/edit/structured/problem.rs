use crate::SaveError;
use serde::Serialize;
use std::fmt;

#[derive(Debug, Clone, Serialize)]
pub struct Referrer {
    pub sheet: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cell: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub column: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub named_range: Option<String>,
    pub text: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct StructureError {
    pub code: &'static str,
    pub referrers: Vec<Referrer>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
}

#[derive(Debug)]
pub enum SheetEditError {
    Save(SaveError),
    Restore(SaveError),
    Structure(StructureError),
}
impl From<SaveError> for SheetEditError {
    fn from(error: SaveError) -> Self {
        Self::Save(error)
    }
}
impl From<StructureError> for SheetEditError {
    fn from(error: StructureError) -> Self {
        Self::Structure(error)
    }
}
impl SheetEditError {
    pub fn details(&self) -> Option<&StructureError> {
        match self {
            Self::Structure(e) => Some(e),
            Self::Save(_) | Self::Restore(_) => None,
        }
    }
}

impl StructureError {
    pub(super) fn new(code: &'static str) -> Self {
        Self {
            code,
            referrers: Vec::new(),
            path: None,
        }
    }
    pub(super) fn unknown(path: String) -> Self {
        Self {
            path: Some(path),
            ..Self::new("unknown_positional_data")
        }
    }
}

impl fmt::Display for SheetEditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let e = match self {
            Self::Save(error) | Self::Restore(error) => return error.fmt(f),
            Self::Structure(e) => e,
        };
        f.write_str(match e.code {
            "reference_would_break" => {
                "この削除で参照先が失われます。先に次の参照を直してください。"
            }
            "formula_unreadable" => "読み取れない数式があります。先に数式を確認してください。",
            "unknown_positional_data" => "位置に関係する可能性がある拡張項目を確認してください。",
            "structure_minimum" => "最後の行・列は削除できません。",
            _ => "この操作を適用できません。",
        })?;
        if let Some(path) = &e.path {
            write!(f, " {path}")?;
        }
        for r in e.referrers.iter().take(5) {
            let place = r
                .cell
                .as_ref()
                .or(r.column.as_ref())
                .or(r.named_range.as_ref());
            write!(
                f,
                " {} {} {}",
                r.sheet,
                place.map_or("", String::as_str),
                r.text
            )?;
        }
        if e.referrers.len() > 5 {
            write!(f, " ほか{}件", e.referrers.len() - 5)?;
        }
        Ok(())
    }
}
impl std::error::Error for SheetEditError {}

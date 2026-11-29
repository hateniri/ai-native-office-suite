use crate::Id;
use std::fmt;

/// Identity of the editable object, independent of its position in the file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum IssueTarget {
    Document(Id),
    Block(Id),
    Slide(Id),
    Sheet(Id),
    Column(Id),
    Row(Id),
    TableCell { row: Id, column: String },
    LayoutCell { sheet: Id, reference: String },
    NamedRange(String),
}

impl fmt::Display for IssueTarget {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Document(id) => write!(f, "document {id}"),
            Self::Block(id) => write!(f, "block {id}"),
            Self::Slide(id) => write!(f, "slide {id}"),
            Self::Sheet(id) => write!(f, "sheet {id}"),
            Self::Column(id) => write!(f, "column {id}"),
            Self::Row(id) => write!(f, "row {id}"),
            Self::TableCell { row, column } => write!(f, "row {row}, column {column}"),
            Self::LayoutCell { sheet, reference } => write!(f, "sheet {sheet}, cell {reference}"),
            Self::NamedRange(name) => write!(f, "named range {name}"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Issue {
    pub code: &'static str,
    /// Structural path also distinguishes occurrences of the same (invalid) ID.
    pub location: String,
    pub target: Option<IssueTarget>,
    pub message: String,
}

impl Issue {
    pub(crate) fn new(
        code: &'static str,
        location: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        Self {
            code,
            location: location.into(),
            target: None,
            message: message.into(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoadError {
    pub line: usize,
    pub column: usize,
    pub location: String,
    pub message: String,
}

impl LoadError {
    pub(crate) fn new(
        line: usize,
        column: usize,
        location: impl Into<String>,
        message: impl fmt::Display,
    ) -> Self {
        Self {
            line: line.max(1),
            column: column.max(1),
            location: location.into(),
            message: message.to_string(),
        }
    }
    pub(crate) fn at(text: &str, offset: usize, path: &str, message: impl fmt::Display) -> Self {
        let prefix = &text[..offset];
        Self::new(
            1 + prefix.bytes().filter(|b| *b == b'\n').count(),
            1 + prefix.rsplit('\n').next().unwrap_or("").chars().count(),
            path,
            message,
        )
    }
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "line {}, column {} ({}): {}",
            self.line, self.column, self.location, self.message
        )
    }
}
impl std::error::Error for LoadError {}

#[derive(Debug)]
pub struct SaveError(pub String);
impl fmt::Display for SaveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for SaveError {}

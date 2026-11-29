use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Issue {
    pub code: &'static str,
    /// JSON pointer, block ID, cell or package member.
    pub location: String,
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

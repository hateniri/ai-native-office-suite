//! Read an OOXML spreadsheet into a sparse, serializable layout model.
mod address;
mod drawing;
mod formula;
mod package;
mod sheet;
mod strings;
mod styles;
mod workbook;
mod xml;

pub mod convert;
pub mod ir;
pub mod report;
pub mod semantic;
pub use package::MAX_EXPANDED_BYTES;
pub use workbook::read_xlsx;

use ir::Warning;
use std::fmt;

#[derive(Debug, serde::Serialize)]
pub struct Error {
    pub message: String,
    pub warnings: Vec<Warning>,
}

impl Error {
    fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            warnings: Vec::new(),
        }
    }

    fn at(mut self, part: &str) -> Self {
        self.message = format!("{part}: {}", self.message);
        self
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(error: std::io::Error) -> Self {
        Self::new(error.to_string())
    }
}

pub type Result<T> = std::result::Result<T, Error>;

fn number(value: &str) -> Result<f64> {
    value
        .trim()
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())
        .ok_or_else(|| Error::new(format!("invalid number {value:?}")))
}

fn uint(value: &str) -> Result<u32> {
    value
        .trim()
        .parse()
        .map_err(|_| Error::new(format!("invalid unsigned integer {value:?}")))
}

fn boolean(value: &str) -> Result<bool> {
    match value.trim() {
        "true" | "1" => Ok(true),
        "false" | "0" => Ok(false),
        _ => Err(Error::new(format!("invalid boolean {value:?}"))),
    }
}

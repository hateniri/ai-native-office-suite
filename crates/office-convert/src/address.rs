use crate::{Error, Result, uint};

pub(crate) const MAX_ROW: u32 = 1_048_576;
pub(crate) const MAX_COL: u32 = 16_384;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Address {
    pub col: u32,
    pub row: u32,
}

pub(crate) fn column_number(s: &str) -> Option<u32> {
    if s.is_empty() || s.len() > 3 || !s.bytes().all(|b| b.is_ascii_alphabetic()) {
        return None;
    }
    let n = s.bytes().fold(0, |n, b| {
        n * 26 + u32::from(b.to_ascii_uppercase() - b'A' + 1)
    });
    (n <= MAX_COL).then_some(n)
}

pub(crate) fn column_name(mut col: u32) -> String {
    let mut letters = Vec::new();
    while col > 0 {
        col -= 1;
        letters.push(char::from(b'A' + (col % 26) as u8));
        col /= 26;
    }
    letters.iter().rev().collect()
}

impl Address {
    pub fn new(col: u32, row: u32) -> Result<Self> {
        if !(1..=MAX_COL).contains(&col) || !(1..=MAX_ROW).contains(&row) {
            return Err(Error::new(format!(
                "cell outside spreadsheet: column {col}, row {row}"
            )));
        }
        Ok(Self { col, row })
    }

    pub fn parse(s: &str) -> Result<Self> {
        let s = s.strip_prefix('$').unwrap_or(s);
        let cut = s.bytes().take_while(u8::is_ascii_alphabetic).count();
        let col =
            column_number(&s[..cut]).ok_or_else(|| Error::new(format!("invalid column in {s}")))?;
        let digits = s[cut..].strip_prefix('$').unwrap_or(&s[cut..]);
        Self::new(col, uint(digits)?)
    }

    pub fn a1(self) -> String {
        format!("{}{}", column_name(self.col), self.row)
    }
}

pub(crate) fn range(s: &str) -> Result<(String, Address)> {
    if let Some((from, to)) = s.split_once(':') {
        let from = Address::parse(from)?;
        let to = Address::parse(to)?;
        if from.row > to.row || from.col > to.col {
            return Err(Error::new(format!("reversed range {s}")));
        }
        Ok((format!("{}:{}", from.a1(), to.a1()), to))
    } else {
        let cell = Address::parse(s)?;
        Ok((cell.a1(), cell))
    }
}

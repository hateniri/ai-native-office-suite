//! Lex only the tokens needed for translation of shared A1 formulas. All other
//! tokens keep their original spelling, including quoted sheet names and strings.
use crate::address::{Address, MAX_COL, MAX_ROW, column_name, column_number};

fn identifier(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '.' | '$' | '\\') || !c.is_ascii()
}

fn quoted(s: &str, delimiter: u8) -> usize {
    let bytes = s.as_bytes();
    let mut i = 1;
    while i < bytes.len() {
        let c = bytes[i];
        i += 1;
        if c == delimiter {
            if bytes.get(i) != Some(&delimiter) {
                break;
            }
            i += 1;
        }
    }
    i
}

fn bracketed(s: &str) -> usize {
    let mut depth = 0;
    let mut escaped = false;
    for (pos, c) in s.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        match c {
            '\'' => escaped = true,
            '[' => depth += 1,
            ']' => {
                depth -= 1;
                if depth == 0 {
                    return pos + 1;
                }
            }
            _ => (),
        }
    }
    s.len()
}

fn shifted_axis(value: u32, absolute: bool, offset: i64, max: u32) -> Option<u32> {
    let shifted = i64::from(value) + if absolute { 0 } else { offset };
    (1..=i64::from(max))
        .contains(&shifted)
        .then_some(shifted as u32)
}

fn translate(word: &str, range_endpoint: bool, dc: i64, dr: i64) -> Option<String> {
    let unprefixed = word.strip_prefix('$').unwrap_or(word);
    let letters = unprefixed
        .bytes()
        .take_while(u8::is_ascii_alphabetic)
        .count();
    let col = &unprefixed[..letters];
    let row = if letters == 0 {
        word
    } else {
        &unprefixed[letters..]
    };
    if (col.is_empty() || row.is_empty()) && !range_endpoint {
        return None;
    }
    // Validate the entire token before shifting either axis. A defined name
    // such as A1_rate must survive a translation across the left grid edge.
    let row_number = if row.is_empty() {
        None
    } else {
        let digits = row.strip_prefix('$').unwrap_or(row);
        if digits.starts_with('0') || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        Some(
            digits
                .parse::<u32>()
                .ok()
                .filter(|n| (1..=MAX_ROW).contains(n))?,
        )
    };
    let mut result = String::new();
    if !col.is_empty() {
        let value = column_number(col)?;
        let absolute = word.starts_with('$');
        let Some(shifted) = shifted_axis(value, absolute, dc, MAX_COL) else {
            return Some("#REF!".into());
        };
        if absolute {
            result.push('$');
        }
        let letters = column_name(shifted);
        if col.bytes().all(|b| b.is_ascii_lowercase()) {
            result.push_str(&letters.to_ascii_lowercase());
        } else {
            result.push_str(&letters);
        }
    }
    if let Some(value) = row_number {
        let absolute = row.starts_with('$');
        let Some(shifted) = shifted_axis(value, absolute, dr, MAX_ROW) else {
            return Some("#REF!".into());
        };
        if absolute {
            result.push('$');
        }
        result.push_str(&shifted.to_string());
    }
    Some(result)
}

#[derive(Clone, Copy)]
enum Token {
    Other,
    Function,
    ReferenceCandidate { range_endpoint: bool },
}

/// Keep quoted sheet names, string literals and bracketed references intact.
pub(crate) fn lexemes(mut text: &str) -> impl Iterator<Item = &str> {
    std::iter::from_fn(move || {
        let first = text.chars().next()?;
        let len = match first {
            '"' | '\'' => quoted(text, first as u8),
            '[' => bracketed(text),
            c if identifier(c) => text.find(|c| !identifier(c)).unwrap_or(text.len()),
            c => c.len_utf8(),
        };
        let (word, tail) = text.split_at(len);
        text = tail;
        Some(word)
    })
}

fn tokens<'a>(formula: &'a str, mut token: impl FnMut(&'a str, Token)) {
    let mut pos = 0;
    for lexeme in lexemes(formula) {
        let word = lexeme.starts_with(identifier);
        let tail = &formula[pos + lexeme.len()..];
        let function = word && tail.trim_start().starts_with('(');
        // A sheet name may itself look like a cell, including both ends of a 3D sheet qualifier.
        let sheet_range = tail.strip_prefix(':').is_some_and(|s| {
            let n = if s.starts_with('\'') {
                quoted(s, b'\'')
            } else {
                s.find(|c| !identifier(c)).unwrap_or(s.len())
            };
            s[n..].starts_with('!')
        });
        let reference = word && !function && !tail.starts_with(['!', '[']) && !sheet_range;
        let range_endpoint = formula[..pos].ends_with(':') || tail.starts_with(':');
        let kind = if function {
            Token::Function
        } else if reference {
            Token::ReferenceCandidate { range_endpoint }
        } else {
            Token::Other
        };
        token(lexeme, kind);
        pos += lexeme.len();
    }
}

pub(crate) fn shift(formula: &str, from: Address, to: Address) -> String {
    let dc = i64::from(to.col) - i64::from(from.col);
    let dr = i64::from(to.row) - i64::from(from.row);
    let mut out = String::with_capacity(formula.len());
    tokens(formula, |word, kind| {
        if let Token::ReferenceCandidate { range_endpoint } = kind
            && let Some(s) = translate(word, range_endpoint, dc, dr)
        {
            out.push_str(&s);
        } else {
            out.push_str(word);
        }
    });
    out
}

pub(crate) fn future_functions(formula: &str) -> Vec<String> {
    let mut functions = Vec::new();
    tokens(formula, |word, kind| {
        if matches!(kind, Token::Function)
            && word
                .get(..6)
                .is_some_and(|s| s.eq_ignore_ascii_case("_xlfn."))
            && !functions.iter().any(|name| name == word)
        {
            functions.push(word.to_owned());
        }
    });
    functions
}

/// Template calculations must use local references. Retain the arithmetic,
/// tax parameters and status criteria used in forms. Arbitrary literals,
/// defined names and sheet-qualified expressions can contain instance data.
pub(crate) fn reusable(formula: &str) -> bool {
    let mut has_reference = false;
    let mut safe = true;
    tokens(formula, |word, kind| {
        safe &= match kind {
            Token::Function => matches!(
                word.to_ascii_uppercase().as_str(),
                "SUM"
                    | "SUMIF"
                    | "COUNT"
                    | "COUNTA"
                    | "COUNTIF"
                    | "ROUND"
                    | "ROUNDUP"
                    | "ROUNDDOWN"
            ),
            Token::ReferenceCandidate { .. } if Address::parse(word).is_ok() => {
                has_reference = true;
                true
            }
            _ => {
                word.trim().is_empty()
                    || matches!(
                        word,
                        "=" | "+"
                            | "-"
                            | "*"
                            | "/"
                            | "("
                            | ")"
                            | ":"
                            | ","
                            | "0"
                            | "0.1"
                            | "0.08"
                            | "\"10%\""
                            | "\"8%\""
                            | "\"OK\""
                            | "\"NG\""
                    )
            }
        }
    });
    safe && has_reference
}

/// Reference rectangles used for diagnostics when the engine rejects a layout
/// range before visiting its cells. Never expand a whole-column/row reference.
pub(crate) fn references(formula: &str, mut visit: impl FnMut(Option<&str>, Address, Address)) {
    let mut words = Vec::new();
    tokens(formula, |word, kind| {
        if !word.trim().is_empty() {
            words.push((word, kind));
        }
    });
    let endpoint = |mut i: usize, last: bool| {
        let mut sheet = None;
        if words.get(i + 1).is_some_and(|t| t.0 == "!") {
            let name = words[i].0;
            sheet = Some(
                name.strip_prefix('\'')
                    .and_then(|s| s.strip_suffix('\''))
                    .unwrap_or(name)
                    .replace("''", "'"),
            );
            i += 2;
        }
        let &(word, Token::ReferenceCandidate { range_endpoint }) = words.get(i)? else {
            return None;
        };
        // The core also accepts sheet.A1. OOXML normally spells it sheet!A1.
        let word = if let Some((name, address)) = word.rsplit_once('.') {
            sheet = Some(name.to_owned());
            address
        } else {
            word
        };
        let address = Address::parse(word).ok().or_else(|| {
            if !range_endpoint {
                return None;
            }
            let axis = word.strip_prefix('$').unwrap_or(word);
            if let Some(col) = column_number(axis) {
                Some(Address {
                    col,
                    row: if last { MAX_ROW } else { 1 },
                })
            } else {
                Address::new(if last { MAX_COL } else { 1 }, axis.parse().ok()?).ok()
            }
        })?;
        Some((sheet, address, i + 1))
    };
    let mut i = 0;
    while i < words.len() {
        let Some((sheet, start, next)) = endpoint(i, false) else {
            i += 1;
            continue;
        };
        i = next;
        if words.get(i).is_some_and(|t| t.0 == ":")
            && let Some((other_sheet, end, next)) = endpoint(i + 1, true)
        {
            i = next;
            if other_sheet.is_none() || sheet == other_sheet {
                visit(sheet.as_deref(), start, end);
            }
        } else {
            visit(sheet.as_deref(), start, start);
        }
    }
}

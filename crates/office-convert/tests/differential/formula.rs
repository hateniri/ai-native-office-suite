//! Translate A1 references in the oracle's shared-formula masters, including mixed anchors.
const LAST_COL: i32 = 16_384;
const LAST_ROW: i32 = 1_048_576;

fn column(s: &str) -> Option<i32> {
    if s.is_empty() || s.len() > 3 || !s.bytes().all(|c| c.is_ascii_alphabetic()) {
        return None;
    }
    let n = s.bytes().fold(0, |n, c| {
        n * 26 + i32::from(c.to_ascii_uppercase() - b'A' + 1)
    });
    (n <= LAST_COL).then_some(n)
}

fn letters(col: i32) -> String {
    let letter = char::from(b'A' + ((col - 1) % 26) as u8);
    if col <= 26 {
        letter.to_string()
    } else {
        format!("{}{letter}", letters((col - 1) / 26))
    }
}

pub fn a1(col: i32, row: i32) -> String {
    format!("{}{row}", letters(col))
}

fn axes(word: &str) -> (&str, &str) {
    let bare = word.trim_start_matches('$');
    let n = bare.bytes().take_while(u8::is_ascii_alphabetic).count();
    if n == 0 {
        ("", word)
    } else {
        word.split_at(word.len() - bare.len() + n)
    }
}

pub fn position(word: &str) -> Option<(i32, i32)> {
    let (col, row) = axes(word);
    let row = row.trim_start_matches('$').parse().ok()?;
    (1..=LAST_ROW)
        .contains(&row)
        .then_some((column(col.trim_start_matches('$'))?, row))
}

fn translated(word: &str, range: bool, dc: i32, dr: i32) -> Option<String> {
    let (col, row) = axes(word);
    if !range && (col.is_empty() || row.is_empty()) {
        return None;
    }
    let mut result = String::new();
    if !col.is_empty() {
        let n = column(col.trim_start_matches('$'))?;
        let n = if col.starts_with('$') {
            result.push('$');
            n
        } else {
            n + dc
        };
        // Validate the whole token before interpreting it as a cell reference.
        if !row.is_empty() && position(word).is_none() {
            return None;
        }
        if !(1..=LAST_COL).contains(&n) {
            return Some("#REF!".into());
        }
        let mut name = letters(n);
        if col.bytes().any(|b| b.is_ascii_lowercase()) {
            name.make_ascii_lowercase();
        }
        result.push_str(&name);
    }
    if !row.is_empty() {
        let n = row.trim_start_matches('$').parse::<i32>().ok()?;
        if !(1..=LAST_ROW).contains(&n) {
            return None;
        }
        let n = if row.starts_with('$') {
            result.push('$');
            n
        } else {
            n + dr
        };
        if !(1..=LAST_ROW).contains(&n) {
            return Some("#REF!".into());
        }
        result.push_str(&n.to_string());
    }
    Some(result)
}

// Keep quoted strings, sheet names and structured references intact. Work on whole
// tokens so that e.g. LOG10(), Table1[A1], and a defined name are never split.
pub(super) fn tokens(formula: &str) -> Vec<&str> {
    let mut tokens = Vec::new();
    let mut it = formula.char_indices().peekable();
    while let Some((start, c)) = it.next() {
        match c {
            '"' | '\'' => {
                while let Some((_, ch)) = it.next() {
                    if ch == c && it.next_if(|&(_, next)| next == c).is_none() {
                        break;
                    }
                }
            }
            '[' => {
                let mut depth = 1;
                while let Some((_, ch)) = it.next() {
                    match ch {
                        '\'' => {
                            it.next();
                        }
                        '[' => depth += 1,
                        ']' => {
                            depth -= 1;
                            if depth == 0 {
                                break;
                            }
                        }
                        _ => {}
                    }
                }
            }
            c if identifier(c) => while it.next_if(|&(_, ch)| identifier(ch)).is_some() {},
            _ => {}
        }
        let end = it.peek().map_or(formula.len(), |&(i, _)| i);
        tokens.push(&formula[start..end]);
    }
    tokens
}

fn identifier(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '$' | '_' | '.' | '\\') || !c.is_ascii()
}

pub fn shift(formula: &str, from: (i32, i32), to: (i32, i32)) -> String {
    let words = tokens(formula);
    let mut result = String::new();
    for (i, &word) in words.iter().enumerate() {
        let next = words.get(i + 1);
        let qualifier = matches!(next, Some(&"!" | &"["))
            || (next == Some(&":") && words.get(i + 3) == Some(&"!"));
        let function = words[i + 1..].iter().find(|w| !w.trim().is_empty()) == Some(&"(");
        let range = next == Some(&":") || i > 0 && words[i - 1] == ":";
        if !qualifier
            && !function
            && let Some(s) = translated(word, range, to.0 - from.0, to.1 - from.1)
        {
            result.push_str(&s);
        } else {
            result.push_str(word);
        }
    }
    result
}

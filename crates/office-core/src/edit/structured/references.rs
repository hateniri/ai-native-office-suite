use super::geometry::{Splice, is_address};
use super::problem::{Referrer, SheetEditError, StructureError};
use crate::{Id, SaveError, Sheet, SheetFile, TableSheet};
use serde::{Deserialize, Serialize};
use std::ops::Range;

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "source", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum FormulaPlace {
    Cell { sheet: usize, index: usize },
    Column { sheet: usize, index: usize },
}

impl FormulaPlace {
    pub(super) fn replace(&self, book: &mut SheetFile, text: String) -> Result<String, SaveError> {
        let bad = || SaveError("復元する数式の位置が一致しません。".into());
        match *self {
            Self::Cell { sheet, index } => {
                let Some(Sheet::Layout(l)) = book.sheets.get_mut(sheet) else {
                    return Err(bad());
                };
                let value = &mut l.cells.get_mut(index).ok_or_else(bad)?.value;
                let old = value.as_str().ok_or_else(bad)?.to_owned();
                *value = text.into();
                Ok(old)
            }
            Self::Column { sheet, index } => {
                let Some(Sheet::Table(t)) = book.sheets.get_mut(sheet) else {
                    return Err(bad());
                };
                t.columns
                    .get_mut(index)
                    .and_then(|c| c.formula.as_mut())
                    .map(|old| std::mem::replace(old, text))
                    .ok_or_else(bad)
            }
        }
    }
}

pub(super) enum Target<'a> {
    Layout {
        sheet: Id,
        name: &'a str,
        change: Splice,
    },
    Column {
        sheet: Id,
        name: &'a str,
        column: Id,
        column_name: &'a str,
    },
}

impl Target<'_> {
    fn sheet(&self) -> (Id, &str) {
        match *self {
            Self::Layout { sheet, name, .. } | Self::Column { sheet, name, .. } => (sheet, name),
        }
    }
    pub(super) fn matches(&self, s: &str) -> bool {
        let (id, name) = self.sheet();
        s == name || s == id.to_string()
    }
    fn column_matches(&self, s: &str) -> bool {
        matches!(self,Self::Column{column,column_name,..} if s==*column_name || s==column.to_string())
    }
}

struct Token<'a> {
    span: Range<usize>,
    raw: &'a str,
    string: Option<String>,
    resolved: bool,
}
const DELIMITERS: [char; 11] = ['+', '-', '*', '/', '(', ')', ',', '"', '=', '<', '>'];

/// Extract spans without evaluating anything, including calls unknown to the evaluator.
fn tokens<'a>(
    text: &'a str,
    book: &SheetFile,
    table: Option<&TableSheet>,
) -> Result<Vec<Token<'a>>, ()> {
    let mut input = text;
    let mut result = Vec::new();
    while !input.trim_start().is_empty() {
        input = input.trim_start();
        let start = text.len() - input.len();
        let named = |name: &str| {
            !name.is_empty()
                && input.strip_prefix(name).is_some_and(|tail| {
                    tail.trim_start()
                        .chars()
                        .next()
                        .is_none_or(|c| DELIMITERS.contains(&c) && c != '(' && c != '"')
                })
        };
        let local = table.and_then(|t| {
            t.columns
                .iter()
                .map(|c| c.name.as_str())
                .filter(|n| named(n))
                .max_by_key(|n| n.len())
        });
        let known = local.or_else(|| {
            book.named_ranges
                .iter()
                .map(|n| n.name.as_str())
                .filter(|n| named(n))
                .max_by_key(|n| n.len())
        });
        let (len, string) = if input.starts_with('"') {
            let mut stream = serde_json::Deserializer::from_str(input).into_iter::<String>();
            let value = stream.next().and_then(Result::ok).ok_or(())?;
            (stream.byte_offset(), Some(value))
        } else if let Some(name) = known {
            (name.len(), None)
        } else {
            let end = input.find(DELIMITERS).unwrap_or(input.len());
            (
                if end == 0 {
                    1
                } else {
                    input[..end].trim_end().len()
                },
                None,
            )
        };
        result.push(Token {
            span: start..start + len,
            raw: &input[..len],
            string,
            resolved: known.is_some(),
        });
        input = &input[len..];
    }
    Ok(result)
}

#[derive(Default)]
struct Arguments<'a> {
    lookup: bool,
    argument: usize,
    table: Option<&'a str>,
}

/// LOOKUP treats its second and third arguments as names, including JSON string literals.
fn analyse(
    text: &str,
    book: &SheetFile,
    sheet: Id,
    table: Option<&TableSheet>,
    target: &Target<'_>,
) -> Result<(String, bool), SheetEditError> {
    let tokens =
        tokens(text, book, table).map_err(|()| StructureError::new("formula_unreadable"))?;
    let mut stack: Vec<Arguments<'_>> = Vec::new();
    let mut rewritten = String::new();
    let mut copied = 0;
    let mut broken = false;
    for (i, t) in tokens.iter().enumerate() {
        match t.raw {
            "(" => {
                stack.push(Arguments {
                    lookup: i > 0 && tokens[i - 1].raw.eq_ignore_ascii_case("LOOKUP"),
                    ..Default::default()
                });
                continue;
            }
            ")" => {
                stack.pop();
                continue;
            }
            "," => {
                if let Some(f) = stack.last_mut() {
                    f.argument += 1;
                }
                continue;
            }
            _ => {}
        }
        if let Some(frame) = stack
            .last_mut()
            .filter(|f| f.lookup && matches!(f.argument, 1 | 2))
        {
            let name = t.string.as_deref().unwrap_or(t.raw);
            if frame.argument == 1 {
                frame.table = Some(name);
            } else if frame.table.is_some_and(|s| target.matches(s)) && target.column_matches(name)
            {
                broken = true;
            }
            continue;
        }
        if t.string.is_some() || tokens.get(i + 1).is_some_and(|n| n.raw == "(") {
            continue;
        }
        if table
            .is_some_and(|s| s.id == target.sheet().0 && s.columns.iter().any(|c| c.name == t.raw))
            && target.column_matches(t.raw)
        {
            broken = true;
        }
        if t.resolved {
            continue;
        }
        let (qualifier, name) = t
            .raw
            .rsplit_once('.')
            .map_or((None, t.raw), |(s, n)| (Some(s), n));
        if qualifier.is_some_and(|s| !target.matches(s)) {
            continue;
        }
        match target {
            Target::Column { .. } => {
                if qualifier.is_some() && target.column_matches(name) {
                    broken = true;
                }
            }
            Target::Layout {
                sheet: id, change, ..
            } => {
                if qualifier.is_none() && (sheet != *id || table.is_some()) || !is_address(name) {
                    continue;
                }
                match change.range(name)? {
                    None => broken = true,
                    Some(next) if next != name => {
                        let start = t.span.end - name.len();
                        rewritten.push_str(&text[copied..start]);
                        rewritten.push_str(&next);
                        copied = t.span.end;
                    }
                    _ => {}
                }
            }
        }
    }
    rewritten.push_str(&text[copied..]);
    Ok((rewritten, broken))
}

pub(super) struct References {
    pub formulas: Vec<(FormulaPlace, String)>,
    pub names: Vec<(usize, String)>,
}

pub(super) fn scan(book: &SheetFile, target: &Target<'_>) -> Result<References, SheetEditError> {
    let mut changes = References {
        formulas: Vec::new(),
        names: Vec::new(),
    };
    let mut broken = StructureError::new("reference_would_break");
    let mut unreadable = StructureError::new("formula_unreadable");
    let mut inspect = |id,
                       table: Option<&TableSheet>,
                       place: FormulaPlace,
                       location: Referrer,
                       removed: bool|
     -> Result<(), SheetEditError> {
        match analyse(&location.text, book, id, table, target) {
            Err(SheetEditError::Structure(e)) if e.code == "formula_unreadable" => {
                unreadable.referrers.push(location)
            }
            Err(e) => return Err(e),
            Ok(_) if removed => {}
            Ok((_, true)) => broken.referrers.push(location),
            Ok((next, false)) if next != location.text => changes.formulas.push((place, next)),
            _ => {}
        }
        Ok(())
    };
    for (sheet, s) in book.sheets.iter().enumerate() {
        match s {
            Sheet::Layout(l) => {
                for (index, c) in l.cells.iter().enumerate() {
                    if let Some(f) = c.value.as_str().filter(|s| s.trim_start().starts_with('=')) {
                        let removed = matches!(target,Target::Layout{sheet,change,..} if *sheet==l.id && change.range(&c.reference)?.is_none());
                        inspect(
                            l.id,
                            None,
                            FormulaPlace::Cell { sheet, index },
                            Referrer {
                                sheet: l.name.clone(),
                                cell: Some(c.reference.clone()),
                                column: None,
                                named_range: None,
                                text: f.into(),
                            },
                            removed,
                        )?;
                    }
                }
            }
            Sheet::Table(t) => {
                for (index, c) in t.columns.iter().enumerate() {
                    if let Some(f) = &c.formula {
                        let removed = matches!(target,Target::Column{sheet,column,..} if *sheet==t.id && *column==c.id);
                        inspect(
                            t.id,
                            Some(t),
                            FormulaPlace::Column { sheet, index },
                            Referrer {
                                sheet: t.name.clone(),
                                cell: None,
                                column: Some(c.name.clone()),
                                named_range: None,
                                text: f.clone(),
                            },
                            removed,
                        )?;
                    }
                }
            }
            Sheet::Unknown { .. } => {}
        }
    }
    for (index, n) in book.named_ranges.iter().enumerate() {
        let Some(t) = n.target.as_ref().filter(|t| target.matches(&t.sheet)) else {
            continue;
        };
        let next = match target {
            Target::Layout { change, .. } if is_address(&t.range) => change.range(&t.range)?,
            Target::Column { .. } if target.column_matches(&t.range) => None,
            _ => continue,
        };
        match next {
            None => broken.referrers.push(Referrer {
                sheet: t.sheet.clone(),
                cell: None,
                column: None,
                named_range: Some(n.name.clone()),
                text: n.name.clone(),
            }),
            Some(s) if s != t.range => changes.names.push((index, s)),
            _ => {}
        }
    }
    if !unreadable.referrers.is_empty() {
        return Err(unreadable.into());
    }
    if !broken.referrers.is_empty() {
        return Err(broken.into());
    }
    Ok(changes)
}

//! Read worksheet-scoped print names from the workbook using the oracle's formula tokens.
use super::formula::{a1, position, tokens};
use super::{Result, Sheet, Warning, oracle::warning, xml::Element};

pub(super) fn cell_range(s: &str) -> Option<String> {
    let (first, last) = s.split_once(':').map_or((s, None), |(a, b)| (a, Some(b)));
    let (x, y) = position(first)?;
    let from = a1(x, y);
    match last {
        Some(last) => {
            let (u, v) = position(last)?;
            (x <= u && y <= v).then(|| format!("{from}:{}", a1(u, v)))
        }
        None => Some(from),
    }
}

pub(super) fn read(
    workbook: &Element,
    part: &str,
    sheets: &mut [Sheet],
    warnings: &mut Vec<Warning>,
) -> Result<()> {
    for def in workbook
        .group("definedNames", "definedName")
        .filter(|n| n.attr("name") == Some("_xlnm.Print_Area"))
    {
        let local = def.parsed::<usize>("localSheetId")?;
        let text = def.text.trim();
        let words = tokens(text.strip_prefix('=').unwrap_or(text));
        let mut nesting = 0;
        // Quoted strings, sheet names and bracketed references are already single tokens.
        let areas = words.split(|&word| match word {
            "(" | "{" => {
                nesting += 1;
                false
            }
            ")" | "}" => {
                nesting -= 1;
                false
            }
            "," => nesting == 0,
            _ => false,
        });
        for area in areas {
            let expr = area.concat();
            let expr = expr.trim();
            let words = tokens(expr);
            let (qualifier, target) = match words.as_slice() {
                [name, "!", rest @ ..] => {
                    let raw = name
                        .strip_prefix('\'')
                        .and_then(|s| s.strip_suffix('\''))
                        .unwrap_or(name);
                    (Some(raw.replace("''", "'")), rest)
                }
                other => (None, other),
            };
            let sheet = local.or_else(|| {
                sheets
                    .iter()
                    .position(|s| Some(&s.name) == qualifier.as_ref())
            });
            if let Some(index) = sheet {
                let sheet = sheets
                    .get_mut(index)
                    .ok_or("invalid print area localSheetId")?;
                let reference = target.concat();
                let value = cell_range(&reference).unwrap_or_else(|| match target {
                    // A sheet-local name or whole-row/column reference keeps its spelling.
                    [_] | [_, ":", _] => reference,
                    _ => expr.to_owned(), // Preserve a dynamic print formula verbatim.
                });
                sheet.print_areas.push(value);
            } else {
                warnings.push(warning(
                    "unresolved_print_area",
                    format!("{part}#_xlnm.Print_Area"),
                    expr,
                ));
            }
        }
    }
    Ok(())
}

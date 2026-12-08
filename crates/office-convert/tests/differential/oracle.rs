#[path = "drawings.rs"]
mod drawings;
#[path = "package.rs"]
mod package;
#[path = "styles.rs"]
mod styles;

use super::areas;
use super::formula::{a1, position, shift};
use super::xml::{self, Element, Ns};
use super::{Cell, Result, Sheet, Workbook};
use chrono::{DateTime, NaiveDate, NaiveDateTime};
use office_convert::ir::CellFormat as Format;
use office_convert::ir::{Value, Warning};
use package::Package;
use serde_json::Number;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

pub(super) fn warning(
    code: &'static str,
    location: impl Into<String>,
    message: impl Into<String>,
) -> Warning {
    Warning {
        code,
        location: location.into(),
        severity: "warning",
        message: message.into(),
    }
}

// ST_Xstring contains escaped UTF-16 code units. Decode once, per text run.
fn xstring(s: &str) -> String {
    let mut units = Vec::new();
    let mut chars = s.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '_' && chars.peek() == Some(&'x') {
            let mut look = chars.clone().skip(1);
            let hex: String = look.by_ref().take(4).collect();
            if hex.len() == 4
                && hex.bytes().all(|b| b.is_ascii_hexdigit())
                && look.next() == Some('_')
            {
                units.push(u16::from_str_radix(&hex, 16).expect("four hex digits"));
                chars.nth(5);
                continue;
            }
        }
        units.extend_from_slice(ch.encode_utf16(&mut [0; 2]));
    }
    String::from_utf16_lossy(&units)
}

fn rich_text(container: &Element) -> String {
    let mut value = String::new();
    for child in container.children.iter().filter(|e| e.ns == Ns::Sheet) {
        match child.name.as_str() {
            "t" => value.push_str(&xstring(&child.text)),
            "r" => {
                for t in child.named("t") {
                    value.push_str(&xstring(&t.text));
                }
            }
            _ => {} // In particular rPh is pronunciation, not displayed text.
        }
    }
    value
}

fn flag(s: &str) -> Result<bool> {
    match s.trim() {
        "true" | "1" => Ok(true),
        "false" | "0" => Ok(false),
        _ => Err(format!("invalid boolean {s:?}").into()),
    }
}

fn decimal(raw: &str) -> Result<Number> {
    let raw = raw.trim();
    if let Ok(n) = raw.parse() {
        return Ok(n);
    }
    // Legal spreadsheet decimals such as +001. or .5 need a JSON spelling.
    let i = raw.find(['e', 'E']).unwrap_or(raw.len());
    let sign = if raw.starts_with('-') { "-" } else { "" };
    let mantissa = raw[..i].trim_start_matches(['+', '-']);
    let (whole, frac) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    if !mantissa.bytes().any(|c| c.is_ascii_digit()) {
        return Err(format!("invalid decimal {raw:?}").into());
    }
    let whole = whole.trim_start_matches('0');
    let digits = if whole.is_empty() { "0" } else { whole };
    let point = if frac.is_empty() { "" } else { "." };
    Ok(format!("{sign}{digits}{point}{frac}{}", &raw[i..]).parse()?)
}

fn serial(raw: &str, date_1904: bool) -> Result<Number> {
    let raw = raw.trim();
    let dt = DateTime::parse_from_rfc3339(raw)
        .map(|d| d.naive_utc())
        .or_else(|_| raw.parse::<NaiveDateTime>())
        .or_else(|_| {
            raw.parse::<NaiveDate>()
                .map(|d| d.and_time(chrono::NaiveTime::MIN))
        })?;
    let epoch: NaiveDate = if date_1904 {
        "1904-01-01"
    } else {
        "1899-12-31"
    }
    .parse()?;
    let mut days = (dt.date() - epoch).num_days();
    if !date_1904 && days >= 60 {
        days += 1;
    }
    let nanos = (dt.time() - chrono::NaiveTime::MIN)
        .num_nanoseconds()
        .ok_or("invalid time")?;
    Number::from_f64(days as f64 + nanos as f64 / 86_400_000_000_000.)
        .ok_or_else(|| "invalid date".into())
}

fn typed_value(cell: &Element, strings: &[Rc<str>], date_1904: bool) -> Result<Value> {
    let kind = cell.attr("t").unwrap_or("n");
    if kind == "inlineStr" {
        return Ok(cell
            .child("is")
            .map_or(Value::Empty, |e| Value::String(rich_text(e).into())));
    }
    let Some(v) = cell.child("v").map(|e| e.text.as_str()) else {
        return Ok(Value::Empty);
    };
    if v.is_empty() && kind != "str" {
        return Ok(Value::Empty);
    }
    Ok(match kind {
        "s" => Value::String(
            strings
                .get(v.trim().parse::<usize>()?)
                .ok_or("bad shared string index")?
                .clone(),
        ),
        "str" => Value::String(xstring(v).into()),
        "e" => Value::Error(v.into()),
        "n" | "" => Value::Number(decimal(v)?),
        "b" => Value::Boolean(flag(v)?),
        "d" => Value::Number(serial(v, date_1904)?),
        _ => Value::String(xstring(v).into()),
    })
}

fn worksheet(
    root: &Element,
    strings: &[Rc<str>],
    styles: &[Format],
    date_1904: bool,
    sheet: &mut Sheet,
    part: &str,
    warnings: &mut Vec<Warning>,
) -> Result<()> {
    for (node, code, message) in root
        .named("conditionalFormatting")
        .map(|n| (n, "conditional_formatting", "conditional formatting"))
        .chain(
            root.group("dataValidations", "dataValidation")
                .map(|n| (n, "data_validation", "data validation")),
        )
    {
        let range = node.attr("sqref").unwrap_or(&node.name);
        warnings.push(warning(code, format!("{part}#{range}"), message));
    }
    for m in root.group("mergeCells", "mergeCell") {
        let raw = m.required("ref")?;
        sheet
            .merges
            .insert(areas::cell_range(raw).ok_or_else(|| format!("invalid merge {raw}"))?);
    }
    let breaks = |group| {
        root.group(group, "brk")
            .map(|b| Ok(b.required("id")?.trim().parse()?))
            .collect::<Result<Vec<_>>>()
    };
    sheet.row_breaks = breaks("rowBreaks")?;
    sheet.column_breaks = breaks("colBreaks")?;
    if let Some(defaults) = root.child("sheetFormatPr") {
        sheet.base_column_width = defaults.parsed("baseColWidth")?;
        sheet.default_column_width = defaults.parsed("defaultColWidth")?;
        sheet.default_row_height = defaults.parsed("defaultRowHeight")?;
        sheet.default_rows_hidden = flag(defaults.attr("zeroHeight").unwrap_or("0"))?;
    }
    let mut columns = Vec::new();
    let axis_format = |style: &str| -> Result<Rc<Format>> {
        let i = style.trim().parse::<usize>()?;
        Ok(Rc::new(
            styles
                .get(i)
                .ok_or_else(|| format!("unknown axis style {i}"))?
                .clone(),
        ))
    };
    for c in root.group("cols", "col") {
        let first: u32 = c.required("min")?.trim().parse()?;
        let last: u32 = c.required("max")?.trim().parse()?;
        if first == 0 || first > last || last > 16_384 {
            return Err(format!("bad column interval {first}..={last}").into());
        }
        if let Some(width) = c.parsed::<f64>("width")? {
            sheet.columns.extend((first..=last).map(|col| (col, width)));
        }
        if flag(c.attr("hidden").unwrap_or("0"))? {
            sheet.hidden_columns.extend(first..=last);
        }
        if let Some(style) = c.attr("style") {
            let format = axis_format(style)?;
            sheet
                .column_styles
                .extend((first..=last).map(|i| (i, format.clone())));
            columns.push((first as i32..=last as i32, style));
        }
    }
    let mut masters = BTreeMap::new();
    let mut followers = Vec::new();
    let mut row = 0;
    for r in root.group("sheetData", "row") {
        row = r.parsed("r")?.unwrap_or(row + 1);
        let index = u32::try_from(row)?;
        if let Some(height) = r.parsed("ht")? {
            sheet.rows.insert(index, height);
        }
        match r
            .attr("hidden")
            .map(flag)
            .transpose()?
            .unwrap_or(sheet.default_rows_hidden)
        {
            true => {
                sheet.hidden_rows.insert(index);
            }
            false if sheet.default_rows_hidden => {
                sheet.visible_rows.insert(index);
            }
            false => {}
        }
        let apply_row = flag(r.attr("customFormat").unwrap_or("0"))?;
        let row_style = apply_row.then(|| r.attr("s").unwrap_or("0"));
        if let Some(style) = row_style {
            sheet.row_styles.insert(index, axis_format(style)?);
        }
        let mut col = 0;
        for c in r.named("c") {
            let pos = match c.attr("r") {
                Some(address) => {
                    position(address).ok_or_else(|| format!("invalid cell {address}"))?
                }
                None => (col + 1, row),
            };
            col = pos.0;
            let address = a1(col, pos.1);
            if let Some(t) = c.attr("t")
                && !matches!(t, "b" | "d" | "e" | "inlineStr" | "n" | "s" | "str")
            {
                warnings.push(warning("unknown_cell_type", format!("{part}#{address}"), t));
            }
            let style = c
                .attr("s")
                .or(row_style)
                .or_else(|| {
                    columns
                        .iter()
                        .rev()
                        .find(|(span, _)| span.contains(&col))
                        .map(|(_, s)| *s)
                })
                .unwrap_or("0")
                .trim()
                .parse::<usize>()?;
            let style = styles
                .get(style)
                .ok_or_else(|| format!("{address}: unknown style {style}"))?;
            let number_format =
                if c.attr("t") == Some("d") && style.number_format.as_ref() == "General" {
                    // CONV-1 represents ISO date cells by a serial and an explicit display format.
                    match c.child("v").map(|v| v.text.trim()) {
                        Some(v) if !v.is_empty() && v.parse::<NaiveDate>().is_err() => {
                            "yyyy-mm-dd hh:mm:ss".into()
                        }
                        _ => "yyyy-mm-dd".into(),
                    }
                } else {
                    style.number_format.clone()
                };
            let raw = typed_value(c, strings, date_1904).map_err(|e| format!("{address}: {e}"))?;
            let mut cell = Cell {
                value: raw,
                formula: None,
                cache: None,
                style: style.style.clone(),
                number_format,
            };
            if let Some(f) = c.child("f") {
                if f.attr("t") == Some("array") {
                    warnings.push(warning(
                        "array_formula",
                        format!("{part}#{address}"),
                        "array formula",
                    ));
                }
                cell.formula = Some(f.text.clone());
                if cell.value != Value::Empty {
                    cell.cache = Some(std::mem::replace(&mut cell.value, Value::Empty));
                }
                if f.attr("t") == Some("shared") {
                    let id = f.required("si")?.parse::<u32>()?;
                    if f.text.is_empty() {
                        followers.push((address.clone(), pos, id));
                    } else if masters.insert(id, (pos, &f.text)).is_some() {
                        return Err(format!("{address}: duplicate shared formula {id}").into());
                    }
                }
            }
            if sheet.cells.insert(address.clone(), cell).is_some() {
                return Err(format!("duplicate cell {address}").into());
            }
        }
    }
    for (address, dest, id) in followers {
        let (source, text) = masters
            .get(&id)
            .ok_or_else(|| format!("{address}: missing shared formula {id}"))?;
        sheet
            .cells
            .get_mut(&address)
            .expect("inserted follower")
            .formula = Some(shift(text, *source, dest));
    }
    for (address, cell) in &sheet.cells {
        if let Some(formula) = &cell.formula {
            let words: Vec<_> = super::formula::tokens(formula)
                .into_iter()
                .filter(|s| !s.trim().is_empty())
                .collect();
            let functions: BTreeSet<_> = words
                .windows(2)
                .filter(|w| {
                    w[1] == "("
                        && w[0]
                            .get(..6)
                            .is_some_and(|p| p.eq_ignore_ascii_case("_xlfn."))
                })
                .map(|w| w[0])
                .collect();
            for name in functions {
                warnings.push(warning(
                    "unknown_function",
                    format!("{part}#{address}"),
                    name,
                ));
            }
        }
    }
    Ok(())
}

pub fn read(bytes: &[u8]) -> Result<Workbook> {
    let mut warnings = Vec::new();
    let mut pkg = Package::open(bytes, &mut warnings)?;
    let book = pkg
        .related("", "officeDocument")
        .ok_or("missing workbook")?;
    let root = pkg.xml(&book, Ns::Sheet, "workbook")?;
    let epoch = flag(
        root.child("workbookPr")
            .and_then(|e| e.attr("date1904"))
            .unwrap_or("0"),
    )?;
    let mut strings = Vec::new();
    if let Some(part) = pkg.related(&book, "sharedStrings") {
        strings = pkg
            .xml(&part, Ns::Sheet, "sst")?
            .named("si")
            .map(|s| Rc::from(rich_text(s)))
            .collect();
    }
    let formats = match pkg.related(&book, "styles") {
        Some(part) => styles::read(
            &pkg.xml(&part, Ns::Sheet, "styleSheet")?,
            &part,
            &mut warnings,
        )?,
        None => vec![Format::default()],
    };
    let mut sheets = Vec::new();
    for entry in root.group("sheets", "sheet") {
        let id = entry
            .rel_id
            .as_deref()
            .ok_or("missing sheet relationship id")?;
        let rel = pkg.relation(&book, id)?;
        let mut sheet = Sheet {
            name: xstring(entry.required("name")?),
            visibility: entry.attr("state").unwrap_or("visible").into(),
            ..Sheet::default()
        };
        if rel.external {
            return Err(format!("external sheet {id}").into());
        }
        if rel.role() == Some("worksheet") {
            let ws = pkg.xml(&rel.target, Ns::Sheet, "worksheet")?;
            worksheet(
                &ws,
                &strings,
                &formats,
                epoch,
                &mut sheet,
                &rel.target,
                &mut warnings,
            )
            .map_err(|e| format!("{}: {e}", rel.target))?;
            drawings::read(&mut pkg, &ws, &rel.target, &mut sheet, &mut warnings)?;
        } else {
            warnings.push(warning("unsupported_sheet", rel.target, rel.uri));
        }
        sheets.push(sheet);
    }
    if sheets.is_empty() {
        return Err("workbook has no sheets".into());
    }
    areas::read(&root, &book, &mut sheets, &mut warnings)?;
    pkg.remaining_warnings(&mut warnings);
    Ok(Workbook { sheets, warnings })
}

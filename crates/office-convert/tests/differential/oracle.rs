use super::areas;
use super::formula::{a1, position, shift};
use super::xml::{self, Element, Ns};
use super::{Borders, Cell, Result, Sheet};
use chrono::{DateTime, NaiveDate, NaiveDateTime};
use office_convert::ir::Value;
use serde_json::Number;
use std::collections::BTreeMap;
use std::io::{BufReader, Cursor};
use std::rc::Rc;
use zip::ZipArchive;

type Archive<'a> = ZipArchive<Cursor<&'a [u8]>>;

fn part(zip: &mut Archive<'_>, path: &str, ns: Ns, name: &str) -> Result<Element> {
    let member = zip.by_name(path).map_err(|e| format!("{path}: {e}"))?;
    let root = xml::parse(BufReader::new(member)).map_err(|e| format!("{path}: {e}"))?;
    if (root.ns, root.name.as_str()) != (ns, name) {
        return Err(format!(
            "{path}: expected {ns:?} {name}, got {:?} {}",
            root.ns, root.name
        )
        .into());
    }
    Ok(root)
}

struct Relationship {
    kind: String,
    part: String,
}

fn relationships(zip: &mut Archive<'_>, source: &str) -> Result<BTreeMap<String, Relationship>> {
    let (dir, file) = source
        .rsplit_once('/')
        .map_or(("", source), |(d, f)| (&source[..d.len() + 1], f));
    let root = part(
        zip,
        &format!("{dir}_rels/{file}.rels"),
        Ns::Package,
        "Relationships",
    )?;
    let mut rels = BTreeMap::new();
    for rel in root.named("Relationship") {
        if rel.attr("TargetMode") == Some("External") {
            continue;
        }
        let kind = rel.required("Type")?;
        let Some(kind) = kind
            .strip_prefix("http://schemas.openxmlformats.org/officeDocument/2006/relationships/")
            .or_else(|| {
                kind.strip_prefix("http://purl.oclc.org/ooxml/officeDocument/relationships/")
            })
        else {
            continue;
        };
        let target = rel.required("Target")?;
        let mut segments: Vec<_> = dir.split('/').filter(|s| !s.is_empty()).collect();
        if target.starts_with('/') {
            segments.clear();
        }
        for segment in target.split('/') {
            match segment {
                "" | "." => {}
                ".." => {
                    segments.pop().ok_or("relationship escapes package")?;
                }
                s => segments.push(s),
            }
        }
        let id = rel.required("Id")?;
        if rels
            .insert(
                id.to_owned(),
                Relationship {
                    kind: kind.into(),
                    part: segments.join("/"),
                },
            )
            .is_some()
        {
            return Err(format!("duplicate relationship {source}#{id}").into());
        }
    }
    Ok(rels)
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

struct Style {
    borders: Rc<Borders>,
    number_format: Rc<str>,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            borders: Rc::default(),
            number_format: "General".into(),
        }
    }
}

fn styles(root: &Element) -> Result<Vec<Style>> {
    // Implied format codes (ISO/IEC 29500-1 §18.8.30, Japanese for locale-dependent IDs).
    // An explicit numFmt in the workbook takes precedence, including for a built-in ID.
    let mut codes = BTreeMap::new();
    for line in include_str!("builtin-formats.tsv").lines() {
        let (id, code) = line.split_once('\t').ok_or("bad built-in format table")?;
        codes.insert(id.parse::<u32>()?, Rc::<str>::from(code));
    }
    for fmt in root.group("numFmts", "numFmt") {
        let id = fmt.required("numFmtId")?.trim().parse()?;
        codes.insert(id, xstring(fmt.required("formatCode")?).into());
    }
    let mut borders = Vec::new();
    for b in root.group("borders", "border") {
        let edges = b
            .children
            .iter()
            .filter(|e| e.ns == Ns::Sheet)
            .filter_map(|e| Some((e.name.clone(), e.attr("style")?.to_owned())))
            .collect();
        borders.push(Rc::new(Borders {
            edges,
            up: flag(b.attr("diagonalUp").unwrap_or("0"))?,
            down: flag(b.attr("diagonalDown").unwrap_or("0"))?,
        }));
    }
    if borders.is_empty() {
        borders.push(Rc::default());
    }
    let bases: Vec<_> = root.group("cellStyleXfs", "xf").collect();
    let mut styles = Vec::new();
    for xf in root.group("cellXfs", "xf") {
        let parent = xf.parsed::<usize>("xfId")?;
        let base = parent.and_then(|p| bases.get(p).copied());
        let component = |id: &str, apply: &str| -> Result<u32> {
            for record in std::iter::once(xf).chain(base) {
                if let Some(value) = record.attr(id)
                    && flag(record.attr(apply).unwrap_or("true"))?
                {
                    return Ok(value.trim().parse()?);
                }
            }
            Ok(0)
        };
        let border = component("borderId", "applyBorder")?;
        let num = component("numFmtId", "applyNumberFormat")?;
        styles.push(Style {
            borders: borders
                .get(border as usize)
                .ok_or_else(|| format!("unknown border {border}"))?
                .clone(),
            number_format: codes
                .get(&num)
                .ok_or_else(|| format!("unresolved numFmtId {num}"))?
                .clone(),
        });
    }
    if styles.is_empty() {
        styles.push(Style::default());
    }
    Ok(styles)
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
        "n" => Value::Number(decimal(v)?),
        "b" => Value::Boolean(flag(v)?),
        "d" => Value::Number(serial(v, date_1904)?),
        other => return Err(format!("unsupported oracle cell type {other:?}").into()),
    })
}

fn worksheet(
    root: &Element,
    strings: &[Rc<str>],
    styles: &[Style],
    date_1904: bool,
    sheet: &mut Sheet,
) -> Result<()> {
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
        let row_style = r.attr("s").filter(|_| apply_row);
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
                borders: style.borders.clone(),
                number_format,
            };
            if let Some(f) = c.child("f") {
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
    Ok(())
}

pub fn read(bytes: &[u8]) -> Result<Vec<Sheet>> {
    let mut zip = ZipArchive::new(Cursor::new(bytes))?;
    let package = relationships(&mut zip, "")?;
    let book = &package
        .values()
        .find(|r| r.kind == "officeDocument")
        .ok_or("missing workbook")?
        .part;
    let root = part(&mut zip, book, Ns::Sheet, "workbook")?;
    let epoch = flag(
        root.child("workbookPr")
            .and_then(|e| e.attr("date1904"))
            .unwrap_or("0"),
    )?;
    let rels = relationships(&mut zip, book)?;
    let mut strings = Vec::new();
    if let Some(r) = rels.values().find(|r| r.kind == "sharedStrings") {
        strings = part(&mut zip, &r.part, Ns::Sheet, "sst")?
            .named("si")
            .map(|s| Rc::from(rich_text(s)))
            .collect();
    }
    let formats = match rels.values().find(|r| r.kind == "styles") {
        Some(r) => styles(&part(&mut zip, &r.part, Ns::Sheet, "styleSheet")?)?,
        None => vec![Style::default()],
    };
    let mut sheets = Vec::new();
    for entry in root.group("sheets", "sheet") {
        let id = entry
            .rel_id
            .as_ref()
            .ok_or("missing sheet relationship id")?;
        let r = rels
            .get(id)
            .ok_or_else(|| format!("missing sheet relationship {id}"))?;
        let mut sheet = Sheet {
            name: xstring(entry.required("name")?),
            visibility: entry.attr("state").unwrap_or("visible").into(),
            ..Sheet::default()
        };
        if r.kind != "worksheet" {
            return Err(format!("unsupported sheet relationship {}", r.kind).into());
        }
        let ws = part(&mut zip, &r.part, Ns::Sheet, "worksheet")?;
        worksheet(&ws, &strings, &formats, epoch, &mut sheet)
            .map_err(|e| format!("{}: {e}", r.part))?;
        sheets.push(sheet);
    }
    if sheets.is_empty() {
        return Err("workbook has no sheets".into());
    }
    areas::read(&root, &mut sheets)?;
    Ok(sheets)
}

use crate::address::{self, Address, MAX_COL, MAX_ROW};
use crate::ir::{Cell, CellFormat, Sheet, StyleRange, Value, Warning};
use crate::xml::{Attrs, Event, Ns, Path};
use crate::{Error, Result, boolean, formula, number, strings, uint};
use chrono::{DateTime, NaiveDate, NaiveDateTime, Timelike};
use serde_json::Number;
use std::{collections::BTreeMap, rc::Rc};

#[derive(Default)]
struct RawCell {
    kind: String,
    style: usize,
    reference: String,
    value: Option<String>,
    inline: Option<strings::RichText>,
    formula: Option<String>,
    shared: Option<u32>,
}

fn date_serial(raw: &str, date_1904: bool) -> Result<f64> {
    let raw = raw.trim();
    let dt = DateTime::parse_from_rfc3339(raw)
        .map(|d| d.naive_utc())
        .or_else(|_| raw.parse::<NaiveDateTime>())
        .or_else(|_| {
            raw.parse::<NaiveDate>()
                .map(|d| d.and_time(chrono::NaiveTime::MIN))
        })
        .map_err(|_| Error::new(format!("invalid ISO date {raw:?}")))?;
    let epoch = if date_1904 {
        (1904, 1, 1)
    } else {
        (1899, 12, 31)
    };
    let epoch = NaiveDate::from_ymd_opt(epoch.0, epoch.1, epoch.2).expect("valid Excel epoch");
    let mut days = (dt.date() - epoch).num_days();
    // Excel reserves serial 60 for its fictitious 1900-02-29.
    if !date_1904 && days >= 60 {
        days += 1;
    }
    let seconds = f64::from(dt.num_seconds_from_midnight()) + f64::from(dt.nanosecond()) / 1e9;
    Ok(days as f64 + seconds / 86400.0)
}

impl RawCell {
    fn typed(&self, shared: &[Rc<str>], date_1904: bool) -> Result<Value> {
        if self.kind == "inlineStr" {
            return Ok(self
                .inline
                .as_ref()
                .map(|s| Value::String(s.as_str().into()))
                .unwrap_or(Value::Empty));
        }
        let Some(v) = self.value.as_deref() else {
            return Ok(Value::Empty);
        };
        if v.is_empty() && self.kind != "str" {
            return Ok(Value::Empty);
        }
        Ok(match self.kind.as_str() {
            "n" | "" => Value::Number(cell_number(v)?),
            "s" => Value::String(
                shared
                    .get(uint(v)? as usize)
                    .ok_or_else(|| Error::new(format!("unknown shared string {v}")))?
                    .clone(),
            ),
            "str" => Value::String(strings::unescape(v).into()),
            "b" => Value::Boolean(boolean(v)?),
            "e" => Value::Error(v.to_owned()),
            "d" => Value::Number(
                Number::from_f64(date_serial(v, date_1904)?).expect("finite date serial"),
            ),
            _ => Value::String(strings::unescape(v).into()),
        })
    }
}

/// Keep the source decimal for both input cells and caches. Rounding either
/// through f64 before the recheck can hide a difference of one yen.
fn cell_number(raw: &str) -> Result<Number> {
    number(raw)?; // Keep the reader's finite-number validation.
    let raw = raw.trim();
    if let Ok(value) = raw.parse() {
        return Ok(value);
    }
    // OOXML also permits +01, .5 and 1., which are not JSON numbers.
    let (mantissa, exponent) = raw.split_at(raw.find(['e', 'E']).unwrap_or(raw.len()));
    let sign = if mantissa.starts_with('-') { "-" } else { "" };
    let unsigned = mantissa.trim_start_matches(['-', '+']);
    let (whole, fraction) = unsigned.split_once('.').unwrap_or((unsigned, ""));
    let digits = whole.trim_start_matches('0');
    let whole = if digits.is_empty() { "0" } else { digits };
    let point = if fraction.is_empty() { "" } else { "." };
    format!("{sign}{whole}{point}{fraction}{exponent}")
        .parse()
        .map_err(|_| Error::new(format!("invalid cell number {raw:?}")))
}

pub(crate) struct Worksheet<'a> {
    pub sheet: Sheet,
    pub drawings: Vec<String>,
    part: &'a str,
    strings: &'a [Rc<str>],
    formats: &'a [CellFormat],
    date_1904: bool,
    row: u32,
    col: u32,
    row_style: Option<u32>,
    row_styles: BTreeMap<u32, u32>,
    column_styles: BTreeMap<u32, u32>,
    raw: RawCell,
    masters: BTreeMap<u32, (Address, usize)>,
    followers: Vec<(u32, Address, usize)>,
}

impl<'a> Worksheet<'a> {
    pub fn new(
        sheet: Sheet,
        part: &'a str,
        strings: &'a [Rc<str>],
        formats: &'a [CellFormat],
        date_1904: bool,
    ) -> Self {
        Self {
            sheet,
            part,
            strings,
            formats,
            date_1904,
            row: 0,
            col: 0,
            row_style: None,
            row_styles: BTreeMap::new(),
            column_styles: BTreeMap::new(),
            raw: RawCell::default(),
            masters: BTreeMap::new(),
            followers: Vec::new(),
            drawings: Vec::new(),
        }
    }

    fn row(&mut self, a: &Attrs) -> Result<()> {
        self.row = a.get("r").map(uint).transpose()?.unwrap_or(self.row + 1);
        Address::new(1, self.row)?;
        self.col = 0;
        let custom_format = a.flag("customFormat", false)?;
        self.row_style = custom_format.then_some(a.get("s").map(uint).transpose()?.unwrap_or(0));
        if let Some(style) = self.row_style {
            self.row_styles.insert(self.row, style);
        }
        if let Some(h) = a.get("ht") {
            self.sheet.rows.insert(self.row, number(h)?);
        }
        if a.flag("hidden", self.sheet.default_rows_hidden)? {
            self.sheet.hidden_rows.insert(self.row);
        } else if self.sheet.default_rows_hidden {
            self.sheet.visible_rows.insert(self.row);
        }
        Ok(())
    }

    fn columns(&mut self, a: &Attrs) -> Result<()> {
        let min = uint(a.req("min")?)?;
        let max = uint(a.req("max")?)?;
        if min == 0 || max > MAX_COL || max < min {
            return Err(Error::new("invalid column interval"));
        }
        let width = a.get("width").map(number).transpose()?;
        let hidden = a.flag("hidden", false)?;
        let style = a.get("style").map(uint).transpose()?;
        for col in min..=max {
            if let Some(w) = width {
                self.sheet.columns.insert(col, w);
            }
            if hidden {
                self.sheet.hidden_columns.insert(col);
            }
            if let Some(s) = style {
                self.column_styles.insert(col, s);
            }
        }
        Ok(())
    }

    fn open_cell(&mut self, a: &Attrs, warnings: &mut Vec<Warning>) -> Result<()> {
        let addr = if let Some(r) = a.get("r") {
            Address::parse(r)?
        } else {
            Address::new(self.col + 1, self.row)?
        };
        self.col = addr.col;
        self.sheet.max_row = self.sheet.max_row.max(addr.row);
        self.sheet.max_column = self.sheet.max_column.max(addr.col);
        let style = a
            .get("s")
            .map(uint)
            .transpose()?
            .or(self.row_style)
            .or_else(|| self.column_styles.get(&self.col).copied())
            .unwrap_or(0);
        let kind = a.get("t").unwrap_or("n");
        self.raw = RawCell {
            kind: kind.into(),
            style: style as usize,
            reference: addr.a1(),
            ..Default::default()
        };
        if !matches!(kind, "n" | "s" | "str" | "inlineStr" | "b" | "e" | "d") {
            warnings.push(Warning::new(
                "unknown_cell_type",
                &format!("{}#{}", self.part, self.raw.reference),
                kind,
            ));
        }
        Ok(())
    }

    fn finish_cell(&mut self) -> Result<()> {
        let raw = std::mem::take(&mut self.raw);
        let addr = Address::parse(&raw.reference)?;
        let value = raw
            .typed(self.strings, self.date_1904)
            .map_err(|e| e.at(&raw.reference))?;
        let format = self
            .formats
            .get(raw.style)
            .ok_or_else(|| Error::new(format!("{}: unknown style {}", raw.reference, raw.style)))?;
        let number_format = if raw.kind == "d" && format.number_format.as_ref() == "General" {
            if raw.value.as_deref().is_some_and(|v| v.contains('T')) {
                "yyyy-mm-dd hh:mm:ss"
            } else {
                "yyyy-mm-dd"
            }
            .into()
        } else {
            format.number_format.clone()
        };
        if let Some(id) = raw.shared {
            let index = self.sheet.cells.len();
            if raw.formula.as_deref() == Some("") {
                self.followers.push((id, addr, index));
            } else if self.masters.insert(id, (addr, index)).is_some() {
                return Err(Error::new("duplicate shared formula master"));
            }
        }
        let (value, cached_value) = if raw.formula.is_some() {
            (Value::Empty, (value != Value::Empty).then_some(value))
        } else {
            (value, None)
        };
        self.sheet.cells.push(Cell {
            reference: raw.reference,
            value,
            formula: raw.formula,
            cached_value,
            number_format,
            style: format.style.clone(),
        });
        Ok(())
    }

    fn style_ranges(&self, indices: &BTreeMap<u32, u32>, axis: &str) -> Result<Vec<StyleRange>> {
        let mut ranges = Vec::<StyleRange>::new();
        for (&position, &id) in indices {
            let format = self
                .formats
                .get(id as usize)
                .ok_or_else(|| Error::new(format!("{axis} {position}: unknown style {id}")))?;
            if let Some(prev) = ranges.last_mut()
                && prev.last + 1 == position
                && &prev.format == format
            {
                prev.last = position;
            } else {
                ranges.push(StyleRange {
                    first: position,
                    last: position,
                    format: format.clone(),
                });
            }
        }
        Ok(ranges)
    }

    pub fn finish(&mut self, warnings: &mut Vec<Warning>) -> Result<()> {
        self.sheet.column_styles = self.style_ranges(&self.column_styles, "column")?;
        self.sheet.row_styles = self.style_ranges(&self.row_styles, "row")?;
        for &(id, dest, index) in &self.followers {
            let &(source, master) = self
                .masters
                .get(&id)
                .ok_or_else(|| Error::new(format!("{}: missing shared formula {id}", dest.a1())))?;
            let formula = self.sheet.cells[master]
                .formula
                .as_deref()
                .ok_or_else(|| Error::new("empty master formula"))?;
            self.sheet.cells[index].formula = Some(formula::shift(formula, source, dest));
        }
        for c in &self.sheet.cells {
            if let Some(f) = &c.formula {
                for func in formula::future_functions(f) {
                    warnings.push(Warning::new(
                        "unknown_function",
                        &format!("{}#{}", self.part, c.reference),
                        func,
                    ));
                }
            }
        }
        Ok(())
    }

    pub fn visit(&mut self, path: &Path, event: Event, warnings: &mut Vec<Warning>) -> Result<()> {
        path.root(Ns::Sheet, "worksheet")?;
        let is = |names: &[&str]| path.is(Ns::Sheet, names);
        let cell = ["worksheet", "sheetData", "row", "c"];
        match event {
            Event::Text(s) => {
                if is(&["worksheet", "sheetData", "row", "c", "f"]) {
                    if let Some(f) = &mut self.raw.formula {
                        f.push_str(&s);
                    }
                } else if is(&["worksheet", "sheetData", "row", "c", "v"]) {
                    if let Some(v) = &mut self.raw.value {
                        v.push_str(&s);
                    }
                } else if strings::inline_text(path)
                    && let Some(v) = &mut self.raw.inline
                {
                    v.push_str(&s);
                }
            }
            Event::End if is(&cell) => self.finish_cell()?,
            Event::End if strings::inline_text(path) => {
                if let Some(text) = &mut self.raw.inline {
                    text.finish_run();
                }
            }
            Event::Start(a) => match path.leaf() {
                "row" if is(&["worksheet", "sheetData", "row"]) => self.row(&a)?,
                "c" if is(&cell) => self.open_cell(&a, warnings)?,
                "f" if is(&["worksheet", "sheetData", "row", "c", "f"]) => {
                    self.raw.formula = Some(String::new());
                    match a.get("t") {
                        Some("shared") => self.raw.shared = Some(uint(a.req("si")?)?),
                        Some("array") => warnings.push(Warning::new(
                            "array_formula",
                            &format!("{}#{}", self.part, self.raw.reference),
                            "array formula",
                        )),
                        _ => (),
                    }
                }
                "v" if is(&["worksheet", "sheetData", "row", "c", "v"]) => {
                    self.raw.value = Some(String::new())
                }
                "is" if is(&["worksheet", "sheetData", "row", "c", "is"]) => {
                    self.raw.inline = Some(strings::RichText::default())
                }
                "dimension" if is(&["worksheet", "dimension"]) => {
                    self.sheet.declared_dimension = Some(address::range(a.req("ref")?)?.0)
                }
                "col" if is(&["worksheet", "cols", "col"]) => self.columns(&a)?,
                "mergeCell" if is(&["worksheet", "mergeCells", "mergeCell"]) => {
                    let (r, end) = address::range(a.req("ref")?)?;
                    self.sheet.merges.push(r);
                    self.sheet.max_column = self.sheet.max_column.max(end.col);
                    self.sheet.max_row = self.sheet.max_row.max(end.row);
                }
                "sheetFormatPr" if is(&["worksheet", "sheetFormatPr"]) => {
                    self.sheet.default_column_width =
                        a.get("defaultColWidth").map(number).transpose()?;
                    self.sheet.base_column_width = a.get("baseColWidth").map(uint).transpose()?;
                    self.sheet.default_row_height =
                        a.get("defaultRowHeight").map(number).transpose()?;
                    self.sheet.default_rows_hidden = a.flag("zeroHeight", false)?;
                }
                "pageSetUpPr" if is(&["worksheet", "sheetPr", "pageSetUpPr"]) => {
                    self.sheet.page.fit_to_page = a.flag("fitToPage", false)?
                }
                "pageSetup" if is(&["worksheet", "pageSetup"]) => {
                    if let Some(v) = a.get("orientation") {
                        self.sheet.page.orientation = v.into();
                    }
                    self.sheet.page.use_printer_defaults = a.flag("usePrinterDefaults", true)?;
                    if let Some(v) = a.get("paperSize") {
                        self.sheet.page.paper_size = uint(v)?;
                    }
                    if let Some(v) = a.get("fitToWidth") {
                        self.sheet.page.fit_to_width = uint(v)?;
                    }
                    if let Some(v) = a.get("fitToHeight") {
                        self.sheet.page.fit_to_height = uint(v)?;
                    }
                }
                "pageMargins" if is(&["worksheet", "pageMargins"]) => {
                    for key in ["top", "bottom", "right", "left", "header", "footer"] {
                        if let Some(v) = a.get(key) {
                            self.sheet.page.margins.insert(key.into(), number(v)?);
                        }
                    }
                }
                "brk" if is(&["worksheet", "rowBreaks", "brk"]) => {
                    self.sheet.page.row_breaks.push(uint(a.req("id")?)?)
                }
                "brk" if is(&["worksheet", "colBreaks", "brk"]) => {
                    self.sheet.page.column_breaks.push(uint(a.req("id")?)?)
                }
                "drawing" if is(&["worksheet", "drawing"]) => {
                    self.drawings.push(a.rel("id")?.into())
                }
                "conditionalFormatting" if is(&["worksheet", "conditionalFormatting"]) => warnings
                    .push(Warning::new(
                        "conditional_formatting",
                        &format!(
                            "{}#{}",
                            self.part,
                            a.get("sqref").unwrap_or("conditionalFormatting")
                        ),
                        "conditional formatting",
                    )),
                "dataValidation" if is(&["worksheet", "dataValidations", "dataValidation"]) => {
                    warnings.push(Warning::new(
                        "data_validation",
                        &format!(
                            "{}#{}",
                            self.part,
                            a.get("sqref").unwrap_or("dataValidation")
                        ),
                        "data validation",
                    ))
                }
                _ => (),
            },
            _ => (),
        }
        Ok(())
    }
}

pub(crate) fn marker(col: u32, row: u32) -> Result<String> {
    if col >= MAX_COL || row >= MAX_ROW {
        return Err(Error::new("drawing marker outside grid"));
    }
    Ok(Address::new(col + 1, row + 1)?.a1())
}

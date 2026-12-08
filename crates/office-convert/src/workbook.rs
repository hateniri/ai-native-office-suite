use crate::ir::{PageSettings, Sheet, Warning, Workbook};
use crate::package::Package;
use crate::sheet::Worksheet;
use crate::styles::{CellFormat, Styles};
use crate::xml::{Event, Ns};
use crate::{Error, Result, address, drawing, strings, uint};
use std::{
    collections::BTreeMap,
    io::{Read, Seek},
};

struct Entry {
    name: String,
    visibility: String,
    rel: String,
}

#[derive(Default)]
struct BookInfo {
    sheets: Vec<Entry>,
    date_1904: bool,
    print_areas: Vec<(Option<u32>, String)>,
}

fn book_info<R: Read + Seek>(pkg: &mut Package<R>, part: &str) -> Result<BookInfo> {
    let mut info = BookInfo::default();
    let mut print_area = None;
    pkg.xml(part, |p, e| {
        p.root(Ns::Sheet, "workbook")?;
        match e {
            Event::Start(a) if p.is(Ns::Sheet, &["workbook", "workbookPr"]) => {
                info.date_1904 = a.flag("date1904", false)?
            }
            Event::Start(a) if p.is(Ns::Sheet, &["workbook", "sheets", "sheet"]) => {
                info.sheets.push(Entry {
                    name: strings::unescape(a.req("name")?),
                    visibility: a.get("state").unwrap_or("visible").into(),
                    rel: a.rel("id")?.into(),
                });
            }
            Event::Start(a)
                if p.is(Ns::Sheet, &["workbook", "definedNames", "definedName"])
                    && a.get("name") == Some("_xlnm.Print_Area") =>
            {
                print_area = Some((a.get("localSheetId").map(uint).transpose()?, String::new()));
            }
            Event::Text(s) if p.is(Ns::Sheet, &["workbook", "definedNames", "definedName"]) => {
                if let Some((_, text)) = &mut print_area {
                    text.push_str(&s);
                }
            }
            Event::End if p.is(Ns::Sheet, &["workbook", "definedNames", "definedName"]) => {
                if let Some(area) = print_area.take() {
                    info.print_areas.push(area);
                }
            }
            _ => (),
        }
        Ok(())
    })?;
    if info.sheets.is_empty() {
        return Err(Error::new("workbook has no sheets").at(part));
    }
    Ok(info)
}

// Commas and exclamation points inside quoted sheet names belong to the name.
fn area_list(s: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut start = 0;
    let mut quoted = false;
    for (i, c) in s.char_indices() {
        if c == '\'' {
            quoted = !quoted;
        }
        if c == ',' && !quoted {
            parts.push(s[start..i].trim());
            start = i + 1;
        }
    }
    parts.push(s[start..].trim());
    parts
}

fn print_areas(
    info: &BookInfo,
    part: &str,
    warnings: &mut Vec<Warning>,
) -> Result<Vec<Vec<String>>> {
    let mut areas = vec![Vec::new(); info.sheets.len()];
    for (local, text) in &info.print_areas {
        for item in area_list(text.trim_start_matches('=')) {
            let (name, area) = item.rsplit_once('!').map_or((None, item), |(n, r)| {
                (
                    Some(
                        n.strip_prefix('\'')
                            .and_then(|n| n.strip_suffix('\''))
                            .unwrap_or(n)
                            .replace("''", "'"),
                    ),
                    r,
                )
            });
            let index = local.map(|i| i as usize).or_else(|| {
                name.as_ref()
                    .and_then(|name| info.sheets.iter().position(|s| s.name == *name))
            });
            if let Some(i) = index {
                let sheet = areas
                    .get_mut(i)
                    .ok_or_else(|| Error::new("print area references missing sheet").at(part))?;
                // Also preserve whole-column, whole-row and dynamic defined-name expressions.
                sheet.push(
                    address::range(area)
                        .map(|r| r.0)
                        .unwrap_or_else(|_| area.to_owned()),
                );
            } else {
                warnings.push(Warning::new(
                    "unresolved_print_area",
                    &format!("{part}#_xlnm.Print_Area"),
                    item,
                ));
            }
        }
    }
    Ok(areas)
}

pub fn read_xlsx<R: Read + Seek>(reader: R) -> Result<Workbook> {
    let mut warnings = Vec::new();
    let result = read_parts(reader, &mut warnings);
    warnings
        .sort_by(|a, b| (&a.location, a.code, &a.message).cmp(&(&b.location, b.code, &b.message)));
    match result {
        Ok(mut book) => {
            book.warnings = warnings;
            Ok(book)
        }
        Err(mut e) => {
            warnings.append(&mut e.warnings);
            e.warnings = warnings;
            Err(e)
        }
    }
}

fn read_parts<R: Read + Seek>(reader: R, warnings: &mut Vec<Warning>) -> Result<Workbook> {
    let mut pkg = Package::open(reader, warnings)?;
    let book = pkg
        .related("", "officeDocument")
        .ok_or_else(|| Error::new("missing officeDocument relationship"))?
        .to_owned();
    pkg.check_type(&book, "officeDocument")?;
    let info = book_info(&mut pkg, &book)?;
    let areas = print_areas(&info, &book, warnings)?;
    let mut shared = Vec::new();
    if let Some(part) = pkg.related(&book, "sharedStrings").map(String::from) {
        pkg.check_type(&part, "sharedStrings")?;
        let mut text = strings::RichText::default();
        pkg.xml(&part, |p, e| strings::shared(p, e, &mut text, &mut shared))?;
    }
    let formats = if let Some(part) = pkg.related(&book, "styles").map(String::from) {
        pkg.check_type(&part, "styles")?;
        let mut styles = Styles::default();
        pkg.xml(&part, |p, e| styles.visit(p, e))?;
        styles.finish(&part, warnings).map_err(|e| e.at(&part))?
    } else {
        vec![CellFormat::default()]
    };
    let mut sheets = Vec::new();
    let mut hashes = BTreeMap::new();
    let defaults = PageSettings::default();
    for (entry, areas) in info.sheets.into_iter().zip(areas) {
        let rel = pkg.target(&book, &entry.rel)?.clone();
        if rel.external || !pkg.has(&rel.target) {
            return Err(Error::new(format!("missing internal sheet {}", entry.name)));
        }
        let sheet = Sheet {
            name: entry.name,
            visibility: entry.visibility,
            page: PageSettings {
                print_areas: areas,
                ..defaults.clone()
            },
            ..Default::default()
        };
        if !rel.is("worksheet") {
            warnings.push(Warning::new("unsupported_sheet", &rel.target, rel.kind));
            sheets.push(sheet);
            continue;
        }
        pkg.check_type(&rel.target, "worksheet")?;
        let mut ws = Worksheet::new(sheet, &rel.target, &shared, &formats, info.date_1904);
        pkg.xml(&rel.target, |p, e| ws.visit(p, e, warnings))?;
        ws.finish_formulas(warnings)
            .map_err(|e| e.at(&rel.target))?;
        for id in &ws.drawings {
            let drawing = pkg.target(&rel.target, id)?;
            if !drawing.is("drawing") || drawing.external {
                return Err(Error::new("invalid drawing relationship").at(&rel.target));
            }
            let part = drawing.target.clone();
            pkg.check_type(&part, "drawing")?;
            ws.sheet
                .images
                .extend(drawing::images(&mut pkg, &part, &mut hashes, warnings)?);
        }
        sheets.push(ws.sheet);
    }
    pkg.finish(warnings)?;
    Ok(Workbook {
        sheets,
        page_defaults: defaults,
        date_1904: info.date_1904,
        warnings: Vec::new(),
    })
}

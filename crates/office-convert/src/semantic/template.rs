use super::{Form, Schema, extract};
use crate::{Result, address, convert, formula, ir};
use office_core::SheetFile;
use std::{
    collections::BTreeSet,
    io::{Read, Seek},
};

pub struct Template {
    pub sheet_file: SheetFile,
    pub schema: Schema,
}

/// A format can itself print a hard-coded account number, date or customer name.
/// Keep formatting tokens, locale codes and fixed units, including Japanese eras.
fn reusable_format(format: &str) -> bool {
    if format.eq_ignore_ascii_case("general") {
        return true;
    }
    fn unit(c: char) -> bool {
        c.is_whitespace() || "円年月日時分秒￥¥$€▲△▽▼+-()/.,:%".contains(c)
    }
    let mut chars = format.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                if !chars.by_ref().take_while(|&c| c != '"').all(unit) {
                    return false;
                }
            }
            '[' => {
                let code: String = chars.by_ref().take_while(|&c| c != ']').collect();
                if !matches!(
                    code.to_ascii_lowercase().as_str(),
                    "$-ja-jp"
                        | "$-411"
                        | "$-409"
                        | "dbnum1"
                        | "dbnum2"
                        | "dbnum3"
                        | "h"
                        | "m"
                        | "s"
                        | "red"
                        | "black"
                        | "blue"
                        | "green"
                ) {
                    return false;
                }
            }
            '\\' | '_' | '*' if chars.next().is_some_and(unit) => (),
            c if unit(c) || "0#?@;:ymdhsegb".contains(c.to_ascii_lowercase()) => (),
            _ => return false,
        }
    }
    true
}

fn sheet_name(form: Form, index: usize, names: &mut BTreeSet<String>) -> String {
    let base = match form {
        Form::Invoice => "請求書",
        Form::Estimate => "見積書",
        Form::PurchaseOrder => "発注書",
        Form::DailyReport => "作業日報",
        Form::Inspection => "点検表",
        Form::Application => "申請書",
        Form::Unknown => "様式",
    };
    if names.insert(base.into()) {
        base.into()
    } else {
        format!("{base} ({})", index + 1)
    }
}

pub fn xlsx_to_template(input: impl Read + Seek) -> Result<Template> {
    let (mut book, digest) = convert::read_with_digest(input)?;
    let mut sheets = Vec::new();
    let mut names = BTreeSet::new();
    for (index, sheet) in book.sheets.iter_mut().enumerate() {
        let mut analysis = extract::analyze(sheet, index)?;
        sheet.name = sheet_name(analysis.schema.form, index, &mut names);
        sheet.images.clear();
        sheet.page.print_areas.retain(|a| address::range(a).is_ok());
        for cell in &mut sheet.cells {
            cell.value = analysis
                .printing
                .remove(&cell.reference)
                .unwrap_or(ir::Value::Empty);
            cell.cached_value = None;
            cell.formula = cell.formula.take().filter(|f| formula::reusable(f));
            if !reusable_format(&cell.number_format) {
                cell.number_format = "General".into();
            }
        }
        sheets.push(analysis.schema);
    }
    let schema = Schema {
        schema_version: 1,
        sheets,
    };
    let hash = schema.sha256()?;
    let mut sheet_file = convert::to_jsheet(&book, digest)?.sheet_file;
    sheet_file
        .meta
        .source
        .get_or_insert_default()
        .insert("schema_sha256".into(), hash.into());
    Ok(Template { sheet_file, schema })
}

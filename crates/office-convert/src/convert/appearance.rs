use crate::{
    Result,
    address::{Address, column_name},
    ir,
};
use office_core::Extra;
use serde_json::{Value, json};
use std::collections::HashMap;

fn components(style: &ir::Style) -> Extra {
    let mut fields = Extra::new();
    // Keep CONV-13 range membership and its repair references stable.
    let font = &style.font;
    if font.name.is_some() || font.size.is_some() || font.bold || font.italic {
        fields.insert(
            "font".into(),
            json!({
                "name": font.name, "size": font.size, "bold": font.bold, "italic": font.italic
            }),
        );
    }
    if style.fill != ir::Fill::default() {
        fields.insert("fill".into(), json!(style.fill));
    }
    if style.alignment != ir::Alignment::default() {
        fields.insert("alignment".into(), json!(style.alignment));
    }
    fields
}

// Core normalizes text to NFC and rejects some controls, including a decoded
// OOXML _x000D_. Keep the original bytes of those exceptional style strings.
fn preserve_text(value: &mut Value) {
    match value {
        Value::String(s)
            if !unicode_normalization::is_nfc(s)
                || s.bytes().any(|b| b < b' ' && b != b'\t' && b != b'\n') =>
        {
            *value = json!({ "utf8_bytes": s.as_bytes() });
        }
        Value::Object(fields) => fields.values_mut().for_each(preserve_text),
        _ => {}
    }
}

fn row_ranges(cells: &[Address]) -> Vec<String> {
    cells
        .chunk_by(|a, b| a.row == b.row && a.col + 1 == b.col)
        .map(|run| match run {
            [one] => one.a1(),
            _ => format!("{}:{}", run[0].a1(), run[run.len() - 1].a1()),
        })
        .collect()
}

fn font_attributes(style: &ir::Style) -> Extra {
    let mut fields = Extra::new();
    if style.font.attributes != ir::FontAttributes::default() {
        fields.insert("font".into(), json!(style.font.attributes));
    }
    fields
}

struct CellLayer {
    extension: &'static str,
    warning: &'static str,
    description: &'static str,
    fields: fn(&ir::Style) -> Extra,
}

fn store_cells(
    sheet: &ir::Sheet,
    extra: &mut Extra,
    warnings: &mut Vec<ir::Warning>,
    layer: CellLayer,
) -> Result<()> {
    let mut indices = HashMap::new();
    let mut groups = Vec::new();
    for cell in &sheet.cells {
        let fields = (layer.fields)(&cell.style);
        if !fields.is_empty() {
            let index = *indices.entry(fields).or_insert_with_key(|fields| {
                let index = groups.len();
                groups.push((fields.clone(), Vec::new()));
                index
            });
            groups[index].1.push(Address::parse(&cell.reference)?);
        }
    }
    if groups.is_empty() {
        return Ok(());
    }

    for (_, cells) in &mut groups {
        cells.sort_unstable_by_key(|a| (a.row, a.col));
    }
    groups.sort_by_key(|(_, cells)| (cells[0].row, cells[0].col));

    let mut styles = Vec::with_capacity(groups.len());
    for (mut fields, cells) in groups {
        let ranges = row_ranges(&cells);
        let index = styles.len();
        warnings.push(ir::Warning::new(
            layer.warning,
            &format!("{}!{}", sheet.name, ranges[0]),
            format!(
                "同じ{}の{}セル（{}範囲）に帳場の名前付きスタイルを割り当ててください。元の書式と対象範囲は {}[{index}] に保存しました。",
                layer.description, cells.len(), ranges.len(), layer.extension
            ),
        ));
        fields.values_mut().for_each(preserve_text);
        fields.insert("ranges".into(), json!(ranges));
        styles.push(Value::Object(fields));
    }
    extra.insert(layer.extension.into(), Value::Array(styles));
    Ok(())
}

pub(super) fn store(
    sheet: &ir::Sheet,
    extra: &mut Extra,
    warnings: &mut Vec<ir::Warning>,
) -> Result<()> {
    for layer in [
        CellLayer {
            extension: "x-xlsx:cell_styles",
            warning: "unmapped_cell_style",
            description: "書式",
            fields: components,
        },
        CellLayer {
            extension: "x-xlsx:font_attributes",
            warning: "unmapped_font_attributes",
            description: "追加フォント属性",
            fields: font_attributes,
        },
    ] {
        store_cells(sheet, extra, warnings, layer)?;
    }
    for (ranges, axis, extension, warning) in [
        (
            &sheet.column_styles,
            "列",
            "x-xlsx:column_styles",
            "unmapped_column_style",
        ),
        (
            &sheet.row_styles,
            "行",
            "x-xlsx:row_styles",
            "unmapped_row_style",
        ),
    ] {
        if ranges.is_empty() {
            continue;
        }
        let mut entries = Vec::with_capacity(ranges.len());
        for (index, range) in ranges.iter().enumerate() {
            let label = |n: u32| {
                if axis == "列" {
                    column_name(n)
                } else {
                    n.to_string()
                }
            };
            let location = format!(
                "{}!{}:{}",
                sheet.name,
                label(range.first),
                label(range.last)
            );
            warnings.push(ir::Warning::new(warning, &location, format!(
                "空きセルを含む{axis}の既定書式に帳場の名前付きスタイルを割り当ててください。対象の{axis}と書式は {extension}[{index}] に保存しました。"
            )));
            let mut entry = json!(range);
            preserve_text(&mut entry);
            entries.push(entry);
        }
        extra.insert(extension.into(), Value::Array(entries));
    }
    Ok(())
}

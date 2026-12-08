use crate::{Result, address::Address, ir};
use office_core::Extra;
use serde_json::{Value, json};
use std::collections::HashMap;

fn components(style: &ir::Style) -> Extra {
    let mut fields = Extra::new();
    if style.font != ir::Font::default() {
        fields.insert("font".into(), json!(style.font));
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

/// Each entry identifies cells that need the same named-style assignment.
/// A missing component (or a cell outside all ranges) has its IR default.
pub(super) fn store(
    sheet: &ir::Sheet,
    extra: &mut Extra,
    warnings: &mut Vec<ir::Warning>,
) -> Result<()> {
    let mut indices = HashMap::new();
    let mut groups = Vec::new();
    for cell in &sheet.cells {
        let fields = components(&cell.style);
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
            "unmapped_cell_style",
            &format!("{}!{}", sheet.name, ranges[0]),
            format!(
                "同じ書式の{}セル（{}範囲）に帳場の名前付きスタイルを割り当ててください。元の書式と対象範囲は x-xlsx:cell_styles[{index}] に保存しました。",
                cells.len(), ranges.len()
            ),
        ));
        fields.values_mut().for_each(preserve_text);
        fields.insert("ranges".into(), json!(ranges));
        styles.push(Value::Object(fields));
    }
    extra.insert("x-xlsx:cell_styles".into(), Value::Array(styles));
    Ok(())
}

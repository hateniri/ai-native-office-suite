//! Compare compact IR and saved axis ranges with independently resolved OOXML positions.
use super::{
    AxisFormats, CellFormat, Result, Sheet, Workbook, differences, layout, locations, oracle,
    synthetic_workbooks,
};
use office_convert::ir::StyleRange;
use serde_json::{Value, json};
use std::{fmt::Write, fs, rc::Rc};

pub(super) fn expand(ranges: &[StyleRange], limit: u32) -> Result<AxisFormats> {
    let mut positions = AxisFormats::new();
    let mut end = 0;
    for range in ranges {
        if range.first <= end || range.last < range.first || range.last > limit {
            return Err(format!("invalid or overlapping axis range {range:?}").into());
        }
        let format = Rc::new(range.format.clone());
        positions.extend((range.first..=range.last).map(|i| (i, format.clone())));
        end = range.last;
    }
    Ok(positions)
}

fn runs(positions: &AxisFormats) -> Vec<(u32, u32, &CellFormat)> {
    let mut entries = positions.iter().peekable();
    let mut runs = Vec::new();
    while let Some((&first, format)) = entries.next() {
        let mut last = first;
        while entries
            .next_if(|&(&n, f)| n == last + 1 && f == format)
            .is_some()
        {
            last += 1;
        }
        runs.push((first, last, format.as_ref()));
    }
    runs
}

pub(super) fn axis_rows(input: &str, book: &Workbook) -> Result<String> {
    let mut table = String::new();
    for sheet in &book.sheets {
        for (axis, positions) in [("column", &sheet.column_styles), ("row", &sheet.row_styles)] {
            for (first, last, format) in runs(positions) {
                writeln!(
                    table,
                    "{input}\t{}\t{axis}\t{first}\t{last}\t{}",
                    sheet.name,
                    serde_json::to_string(format)?
                )?;
            }
        }
    }
    Ok(table)
}

pub(super) fn check_saved_defaults(source: &Sheet, sheet: &Value) {
    for (extension, positions) in [
        ("x-xlsx:column_styles", &source.column_styles),
        ("x-xlsx:row_styles", &source.row_styles),
    ] {
        let expected: Vec<_> = runs(positions)
            .into_iter()
            .map(|(first, last, format)| {
                let mut entry = json!(format);
                entry["first"] = first.into();
                entry["last"] = last.into();
                entry
            })
            .collect();
        assert_eq!(
            sheet.get(extension).cloned(),
            (!expected.is_empty()).then(|| json!(expected)),
            "{} {extension}",
            source.name
        );
    }
}

#[test]
fn font_attributes_and_sparse_axis_defaults() -> Result<()> {
    let temp = synthetic_workbooks()?;
    let bytes = fs::read(temp.path().join("font-defaults.xlsx"))?;
    let expected = oracle::read(&bytes)?;
    let mut actual = layout(&bytes)?;
    let clean = differences(&actual, &expected);
    assert!(clean.groups().into_iter().all(<[_]>::is_empty), "{clean:?}");

    let sheet = &expected.sheets[0];
    let attributes = |addr: &str| json!(sheet.cells[addr].style.font.attributes);
    assert_eq!(
        attributes("B1"),
        json!({"color":{"theme":"4","tint":"-0.125"}, "underline":"doubleAccounting",
                                        "strike":true, "family":0, "charset":128, "scheme":"major"})
    );
    for addr in ["C1", "B2", "B3"] {
        assert_eq!(attributes(addr), attributes("B1"));
    }
    assert_eq!(
        attributes("F1"),
        json!({"color":{"auto":"1"}, "underline":"none",
                                        "strike":false, "family":2, "charset":0, "scheme":"none"})
    );
    assert_eq!(attributes("A2"), attributes("F1"));
    assert_eq!(
        attributes("C2"),
        json!({"color":{"indexed":"23"}, "underline":"single"})
    );
    assert_eq!(
        attributes("D2"),
        json!({"color":{"rgb":"FF102030"}, "underline":"double"})
    );
    for addr in ["D1", "B4", "B5"] {
        assert_eq!(attributes(addr), json!({}), "{addr}");
        assert_eq!(
            sheet.cells[addr].number_format.as_ref(),
            "General",
            "{addr}"
        );
    }
    let columns = &sheet.column_styles;
    assert_eq!(columns.keys().copied().collect::<Vec<_>>(), [2, 3, 4, 6]);
    assert_eq!(
        sheet.row_styles.keys().copied().collect::<Vec<_>>(),
        [2, 4, 5, 7]
    );
    let column = &columns[&4];
    assert_eq!(column.style, sheet.cells["B1"].style);
    assert_eq!(&*column.number_format, "0\"円\"");
    assert_eq!(json!(column.protection), json!({"locked":"0","hidden":"1"}));
    assert_eq!(
        json!(column.additional_alignment),
        json!({"textRotation":"45","shrinkToFit":"1"})
    );
    assert_eq!(column.style.borders["diagonal"], "thin");
    assert_eq!(column.style.fill.foreground["rgb"], "FFFFFF00");
    assert_eq!(&sheet.row_styles[&7], column);
    let empty = &expected.sheets[1];
    assert!(empty.cells.is_empty());
    assert_eq!(&empty.column_styles[&16_384], column);
    assert_eq!(empty.row_styles[&1_048_576], columns[&6]);

    let changed = &mut actual.sheets[0];
    Rc::make_mut(&mut changed.cells.get_mut("E1").unwrap().style)
        .font
        .attributes
        .underline = None;
    changed.column_styles.remove(&3);
    changed.row_styles.insert(4, columns[&2].clone());
    let diffs = differences(&actual, &expected);
    assert_eq!(locations(&diffs.font_attributes), ["表!E1 font_attributes"]);
    assert_eq!(locations(&diffs.column_styles), ["表 column_style[3]"]);
    assert_eq!(locations(&diffs.row_styles), ["表 row_style[4]"]);
    Ok(())
}

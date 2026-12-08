//! Compare the CLI's saved style ranges with the original OOXML, by cell address.
use super::{Result, Sheet, conv14, formula, oracle, pinned_inputs, synthetic_workbooks};
use office_convert::ir::Style;
use office_core::SaveMode;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::{fs, path::Path, process::Command};

fn decode_style_text(value: &mut Value) {
    let Some(fields) = value.as_object_mut() else {
        return;
    };
    if let Some(raw) = fields.remove("utf8_bytes") {
        assert!(fields.is_empty());
        let bytes = serde_json::from_value(raw).unwrap();
        *value = String::from_utf8(bytes).unwrap().into();
    } else {
        fields.values_mut().for_each(decode_style_text);
    }
}

fn saved_ranges<'a>(name: &str, sheet: &'a Value, key: &str) -> BTreeMap<String, &'a Value> {
    let mut by_address = BTreeMap::new();
    let mut unique = HashSet::new();
    if let Some(entries) = sheet.get(key) {
        let groups = entries.as_array().unwrap();
        assert!(!groups.is_empty(), "{name}: redundant extension");
        for group in groups {
            let mut fields = group.as_object().unwrap().clone();
            let ranges = fields.remove("ranges").unwrap();
            assert!(
                !fields.is_empty() && unique.insert(fields),
                "{name}: empty or repeated style"
            );
            let ranges = ranges.as_array().unwrap();
            assert!(!ranges.is_empty());
            for range in ranges {
                let range = range.as_str().unwrap();
                let (from, to) = range.split_once(':').unwrap_or((range, range));
                let (first, row) = formula::position(from).unwrap();
                let (last, end_row) = formula::position(to).unwrap();
                assert!(row == end_row && first <= last, "{name}!{range}");
                for col in first..=last {
                    let addr = formula::a1(col, row);
                    assert!(
                        by_address.insert(addr.clone(), group).is_none(),
                        "{name}!{addr}: overlap"
                    );
                }
            }
        }
    }

    by_address
}

fn check_sheet(source: &Sheet, sheet: &Value) {
    let name = &source.name;
    assert_eq!(sheet["name"], *name);
    let cells: BTreeSet<_> = sheet["cells"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["ref"].as_str().unwrap())
        .collect();
    assert_eq!(
        cells,
        source.cells.keys().map(String::as_str).collect(),
        "{name}"
    );
    let mut by_address = saved_ranges(name, sheet, "x-xlsx:cell_styles");
    let mut font_attributes = saved_ranges(name, sheet, "x-xlsx:font_attributes");
    let defaults = json!(Style::default());
    for (addr, cell) in &source.cells {
        let mut expected = json!(cell.style);
        let attrs = json!(cell.style.font.attributes);
        let group = font_attributes.remove(addr);
        let keys = attrs.as_object().unwrap().keys();
        if keys.len() == 0 {
            assert!(group.is_none(), "{name}!{addr}: redundant font attributes");
        } else {
            let group = group.unwrap_or_else(|| panic!("{name}!{addr}: missing font attributes"));
            assert_eq!(group.as_object().unwrap().len(), 2);
            assert_eq!(group["font"], attrs, "{name}!{addr} font attributes");
            for key in keys {
                expected["font"].as_object_mut().unwrap().remove(key);
            }
        }
        let saved = by_address.remove(addr);
        let mut styled = false;
        for key in ["font", "fill", "alignment"] {
            let present = expected[key] != defaults[key];
            styled |= present;
            assert_eq!(
                saved.and_then(|g| g.get(key)),
                present.then_some(&expected[key]),
                "{name}!{addr} {key}"
            );
        }
        assert_eq!(saved.is_some(), styled, "{name}!{addr}: redundant range");
    }
    assert!(
        by_address.is_empty() && font_attributes.is_empty(),
        "{name}: extension covers absent cells"
    );
    conv14::check_saved_defaults(source, sheet);
}

fn check_workbook(path: &Path) -> Result<()> {
    let converted = Command::new(env!("CARGO_BIN_EXE_xlsx2jsheet"))
        .arg(path)
        .output()?;
    if path.extension().is_some_and(|ext| ext == "xls") {
        assert!(!converted.status.success() && converted.stdout.is_empty());
        assert!(
            String::from_utf8_lossy(&converted.stderr)
                .contains("OLE2/encrypted workbook is unsupported")
        );
        return Ok(());
    }
    assert!(
        converted.status.success(),
        "{}: {}",
        path.display(),
        String::from_utf8_lossy(&converted.stderr)
    );
    let restored = office_core::load(&converted.stdout)?;
    let saved = office_core::save(&restored, SaveMode::SingleText)?;
    assert!(
        saved == converted.stdout,
        "{}: re-save changed bytes",
        path.display()
    );
    let mut jsheet: Value = serde_json::from_slice(&saved)?;
    let source = oracle::read(&fs::read(path)?)?;
    let sheets = jsheet["sheets"].as_array_mut().unwrap();
    assert_eq!(source.sheets.len(), sheets.len());
    for (original, sheet) in source.sheets.iter().zip(sheets) {
        for key in [
            "x-xlsx:cell_styles",
            "x-xlsx:font_attributes",
            "x-xlsx:column_styles",
            "x-xlsx:row_styles",
        ] {
            if let Some(groups) = sheet.get_mut(key) {
                groups
                    .as_array_mut()
                    .unwrap()
                    .iter_mut()
                    .for_each(decode_style_text);
            }
        }
        check_sheet(original, sheet);
    }
    Ok(())
}

#[test]
fn saved_and_reloaded_cell_styles_match_quick_xml() -> Result<()> {
    for input in pinned_inputs()? {
        check_workbook(&input.path)?;
    }
    let synthetic = synthetic_workbooks()?;
    for name in [
        "font-defaults.xlsx",
        "appearance.xlsx",
        "layout.xlsx",
        "stamps.xlsx",
        "warnings.xlsx",
    ] {
        check_workbook(&synthetic.path().join(name))?;
    }
    Ok(())
}

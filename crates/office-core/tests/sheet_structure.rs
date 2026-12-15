use office_core::{FileEdit, SaveMode, StructureError, edit_file_with_inverse, load, save};
use serde_json::{Value, json};

const SAMPLE: &[u8] = include_bytes!("../../office-web/samples/estimate.jsheet");
const IDS: [&str; 3] = [
    "01KCB0E0000000000000000001",
    "01KCB0E0000000000000000002",
    "01KCB0E0000000000000000003",
];

fn book() -> Value {
    let mut v: Value = serde_json::from_slice(SAMPLE).unwrap();
    v["sheets"][0]["columns"] = json!([
        {"id":"01KCB0E0000000000000000011","name":"B10","type":"number"},
        {"id":"01KCB0E0000000000000000012","name":"計","type":"formula","formula":"= B10 * 2"}
    ]);
    v["sheets"][0]["rows"] = json!([]);
    v["sheets"][1] = json!({"id":IDS[1],"kind":"layout","name":"帳票","grid":{"columns":28,"rows":40},
        "cells":[{"ref":"B10","value":1,"x-cell":{"at":"B10"}},{"ref":"B11","value":2},{"ref":"B12","value":3},
        {"ref":"D30","value":"= sum( B10:B12 ) + MYFUNC( B10 ,\"B10\")"}],
        "merges":[{"range":"A9:C12"},{"range":"B11:B12"}],
        "borders":[{"range":"C10:C12","preset":"box"},{"range":"C11","preset":"box"}],
        "print":{"repeat_rows":[10,11,12]}});
    v["sheets"].as_array_mut().unwrap().push(
        json!({"id":IDS[2],"name":"参照","kind":"layout","grid":{"columns":2,"rows":2},
        "cells":[{"ref":"A1","value":"= 帳票.B10:B12"}]}),
    );
    v["named_ranges"] = json!([{"name":"先頭","target":{"sheet":"帳票","range":"A30"}}]);
    v
}
fn bytes(v: &Value) -> Vec<u8> {
    save(
        &load(&serde_json::to_vec(v).unwrap()).unwrap(),
        SaveMode::SingleText,
    )
    .unwrap()
}
fn edits(sheet: usize, op: Value) -> Vec<FileEdit> {
    serde_json::from_value(json!([{"sheet_id":IDS[sheet],"operation":op}])).unwrap()
}
fn splice(axis: &str, index: u32, count: u32, insert: bool) -> Value {
    json!({"kind":"layout_splice","change":{"axis":axis,"index":index,"count":count,"insert":insert}})
}
fn apply(original: &[u8], e: &[FileEdit]) -> (Vec<u8>, Vec<FileEdit>) {
    let (next, back) = edit_file_with_inverse(original, e).unwrap();
    (next.unwrap_or_else(|| original.to_vec()), back)
}
fn roundtrip(original: &[u8], sheet: usize, op: Value) -> Value {
    let (next, back) = apply(original, &edits(sheet, op));
    assert_ne!(next, original);
    let wire = serde_json::to_vec(&back).unwrap();
    let (restored, redo) = apply(
        &next,
        &serde_json::from_slice::<Vec<FileEdit>>(&wire).unwrap(),
    );
    assert_eq!(
        String::from_utf8_lossy(&restored),
        String::from_utf8_lossy(original)
    );
    assert_eq!(apply(&restored, &redo).0, next);
    serde_json::from_slice(&next).unwrap()
}
fn rejected(v: &Value, s: usize, op: Value, code: &str) -> StructureError {
    let original = bytes(v);
    let error = edit_file_with_inverse(&original, &edits(s, op)).unwrap_err();
    let details = error.details().unwrap();
    assert_eq!(details.code, code, "{error}");
    assert_eq!(original, bytes(v));
    details.clone()
}
fn formula(v: &Value, s: usize, at: &str) -> String {
    v["sheets"][s]["cells"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["ref"] == at)
        .unwrap()["value"]
        .as_str()
        .unwrap()
        .into()
}

#[test]
fn layout_insert_tracks_spans_names_styles_and_print_across_sheets() {
    let v = book();
    let after = roundtrip(&bytes(&v), 1, splice("row", 10, 1, true));
    let l = &after["sheets"][1];
    assert_eq!(
        formula(&after, 1, "D31"),
        "= sum( B11:B13 ) + MYFUNC( B11 ,\"B10\")"
    );
    assert_eq!(formula(&after, 2, "A1"), "= 帳票.B11:B13");
    assert_eq!(after["sheets"][0]["columns"][1]["formula"], "= B10 * 2");
    assert_eq!(after["named_ranges"][0]["target"]["range"], "A31");
    assert_eq!(l["merges"][0]["range"], "A9:C13");
    assert_eq!(l["borders"][0]["range"], "C11:C13");
    assert_eq!(l["print"]["repeat_rows"], json!([11, 12, 13]));
    assert_eq!(l["cells"][0]["x-cell"], json!({"at":"B10"}));
    for (pos, expected) in [(11, "B10:B13"), (13, "B10:B12"), (41, "B10:B12")] {
        let next = roundtrip(&bytes(&v), 1, splice("row", pos, 1, true));
        assert!(formula(&next, 1, if pos == 41 { "D30" } else { "D31" }).contains(expected));
    }
}

#[test]
fn partial_deletions_and_column_splices_restore_original_bytes() {
    let mut v = book();
    v["sheets"][1]["grid"]["column_widths_px"] = json!({"B":120.5,"AA":40});
    for (idx, expected) in [(11, "= 帳票.B10:B11"), (12, "= 帳票.B10:B11")] {
        let next = roundtrip(&bytes(&v), 1, splice("row", idx, 1, false));
        assert_eq!(formula(&next, 2, "A1"), expected);
        assert_eq!(next["sheets"][1]["merges"].as_array().unwrap().len(), 1);
    }
    let next = roundtrip(&bytes(&v), 1, splice("column", 2, 1, true));
    assert_eq!(
        next["sheets"][1]["grid"]["column_widths_px"],
        json!({"C":120.5,"AB":40})
    );
    let next = roundtrip(&bytes(&v), 1, splice("column", 27, 1, false));
    assert_eq!(
        next["sheets"][1]["grid"]["column_widths_px"],
        json!({"B":120.5})
    );
}

#[test]
fn single_cross_sheet_named_and_full_range_deletions_report_every_referrer() {
    let mut v = book();
    v["named_ranges"][0]["target"]["range"] = json!("B10:B12");
    let e = rejected(&v, 1, splice("row", 10, 3, false), "reference_would_break");
    assert_eq!(e.referrers.len(), 3);
    assert!(
        e.referrers
            .iter()
            .any(|r| r.named_range.as_deref() == Some("先頭"))
    );
    assert!(
        e.referrers
            .iter()
            .any(|r| r.sheet == "参照" && r.cell.as_deref() == Some("A1"))
    );
    let e = rejected(&v, 1, splice("row", 10, 1, false), "reference_would_break");
    assert_eq!(e.referrers.len(), 1);
    assert_eq!(e.referrers[0].text, v["sheets"][1]["cells"][3]["value"]);
}

#[test]
fn removed_formulas_are_excluded_and_empty_repeat_rows_are_omitted() {
    let mut v = book();
    v["sheets"][1]["cells"] = json!([{"ref":"B11","value":"= B11"}]);
    v["sheets"][1]["print"]["repeat_rows"] = json!([11]);
    let next = roundtrip(&bytes(&v), 1, splice("row", 11, 1, false));
    assert_eq!(next["sheets"][1]["print"], json!({}));
    assert_eq!(next["sheets"][1]["borders"].as_array().unwrap().len(), 1);
    rejected(&v, 1, splice("row", 1, 40, false), "structure_minimum");
    rejected(&v, 1, splice("column", 1, 28, false), "structure_minimum");
}

#[test]
fn lexer_preserves_text_and_named_values_and_rejects_unreadable_strings() {
    let mut v = book();
    v["named_ranges"]
        .as_array_mut()
        .unwrap()
        .push(json!({"name":"A1","value":8}));
    v["sheets"][1]["cells"][3]["value"] =
        json!(" = uNknOwn( A1 + b10 , \"B10\\\"z\", $B$10, B10 : B12 ) ");
    let next = roundtrip(&bytes(&v), 1, splice("row", 1, 1, true));
    assert_eq!(
        formula(&next, 1, "D31"),
        " = uNknOwn( A1 + b11 , \"B10\\\"z\", $B$10, B11 : B13 ) "
    );
    v["sheets"][2]["cells"][0]["value"] = json!("= FOO(\"閉じない)");
    for op in [splice("row", 3, 1, true), splice("column", 3, 1, false)] {
        let e = rejected(&v, 1, op, "formula_unreadable");
        assert_eq!(e.referrers[0].sheet, "参照");
    }
    let id = v["sheets"][0]["columns"][0]["id"].clone();
    rejected(
        &v,
        0,
        json!({"kind":"delete_column","index":0,"id":id}),
        "formula_unreadable",
    );
}

#[test]
fn extension_paths_are_checked_without_blocking_cell_metadata_or_unrelated_strings() {
    let mut v = book();
    for path in [
        "/sheets/1",
        "/sheets/1/grid",
        "/named_ranges/0",
        "/sheets/1/print",
        "/sheets/1/merges/0",
        "/sheets/1/borders/0",
        "",
    ] {
        v.pointer_mut(path).unwrap()["x/field"] = json!(false);
        let e = rejected(&v, 1, splice("row", 10, 1, true), "unknown_positional_data");
        assert_eq!(e.path.unwrap(), format!("{path}/x~1field"));
        v.pointer_mut(path)
            .unwrap()
            .as_object_mut()
            .unwrap()
            .remove("x/field");
    }
    v["sheets"][0]["x-meta"] = json!({"refs":["計"]});
    let op = json!({"kind":"delete_column","index":1,"id":v["sheets"][0]["columns"][1]["id"]});
    let e = rejected(&v, 0, op.clone(), "unknown_positional_data");
    assert_eq!(e.path.as_deref(), Some("/sheets/0/x-meta/refs/0"));
    v["sheets"][0]["x-meta"] = json!("計算");
    v["sheets"][0]["columns"][1]["x-column"] = json!("計");
    roundtrip(&bytes(&v), 0, op);
}

#[test]
fn table_column_checks_bare_qualified_and_lookup_names_and_restores_rows() {
    let mut v = book();
    v["sheets"][1]["cells"][0]["x-cell"] = json!("帳票内");
    let id = v["sheets"][0]["columns"][0]["id"].clone();
    let op = json!({"kind":"delete_column","index":0,"id":id});
    let e = rejected(&v, 0, op.clone(), "reference_would_break");
    assert_eq!(e.referrers[0].column.as_deref(), Some("計"));
    v["sheets"][0]["columns"][1]["formula"] = json!("= 1");
    for text in [
        "= SUM(明細.B10)",
        "= LOOKUP(1, 明細, B10)",
        "= lookup(IF(1,1,0), \"明細\", \"B10\")",
    ] {
        v["sheets"][2]["cells"][0]["value"] = json!(text);
        let e = rejected(&v, 0, op.clone(), "reference_would_break");
        assert_eq!(e.referrers[0].text, text);
    }
    v["sheets"][2]["cells"][0]["value"] = json!("= \"明細.B10\"");
    v["named_ranges"][0]["target"] = json!({"sheet":"明細","range":"B10"});
    rejected(&v, 0, op.clone(), "reference_would_break");
    v["named_ranges"] = json!([]);
    let next = roundtrip(&bytes(&v), 0, op);
    rejected(
        &next,
        0,
        json!({"kind":"delete_column","index":0,"id":next["sheets"][0]["columns"][0]["id"]}),
        "structure_minimum",
    );
    roundtrip(
        &bytes(&v),
        0,
        json!({"kind":"insert_column","index":1,"column":{"name":"追加","id":"01KCB0E0000000000000000099","type":"text","x-payload":{"n":1}}}),
    );
}

#[test]
fn estimate_supports_row_and_column_operations_in_the_original_source() {
    let v: Value = serde_json::from_slice(SAMPLE).unwrap();
    let canonical = SAMPLE;
    roundtrip(
        canonical,
        0,
        json!({"kind":"insert_row","index":0,"row":{"id":"01KCB0E0000000000000000099","cells":{}}}),
    );
    roundtrip(
        canonical,
        0,
        json!({"kind":"delete_row","index":0,"id":v["sheets"][0]["rows"][0]["id"]}),
    );
    roundtrip(canonical, 1, splice("row", 1, 1, true));
    roundtrip(canonical, 1, splice("row", 2, 1, false));
    roundtrip(
        canonical,
        0,
        json!({"kind":"delete_column","index":2,"id":v["sheets"][0]["columns"][2]["id"]}),
    );
}

#[test]
fn both_width_models_reopen_and_reset_to_identical_bytes() {
    let mut v = book();
    v["sheets"][0]["columns"][0]["x-col"] = json!({"ref":"B10"});
    v["sheets"][1]["grid"]["x-grid"] = json!({"other":true});
    for sheet in [0, 1] {
        let source = bytes(&v);
        let op = json!({"kind":"set_width","column":1,"width_px":156});
        let next = roundtrip(&source, sheet, op);
        let (reset, _) = apply(
            &bytes(&next),
            &edits(
                sheet,
                json!({"kind":"set_width","column":1,"width_px":null}),
            ),
        );
        assert_eq!(reset, source);
        assert_eq!(
            next["sheets"][0]["columns"][0]["x-col"],
            json!({"ref":"B10"})
        );
        assert_eq!(next["sheets"][1]["grid"]["x-grid"], json!({"other":true}));
        assert_eq!(
            if sheet == 0 {
                &next["sheets"][0]["columns"][0]["width_px"]
            } else {
                &next["sheets"][1]["grid"]["column_widths_px"]["A"]
            },
            156
        );
    }
}

#[test]
fn numeric_width_spelling_and_column_number_order_survive_serialization() {
    for n in ["120", "120.5", "120.50", "1.20e2"] {
        let mut v = book();
        v["sheets"][0]["columns"][0]["width_px"] = serde_json::from_str(n).unwrap();
        v["sheets"][1]["grid"]["column_widths_px"] =
            serde_json::from_str(r#"{"AA":50,"B":80}"#).unwrap();
        let baseline = String::from_utf8(bytes(&v)).unwrap();
        let normalized = serde_json::from_str::<serde_json::Number>(n).unwrap();
        let raw = baseline.replace(
            &format!("\"width_px\": {normalized}"),
            &format!("\"width_px\": {n}"),
        );
        let canonical = save(&load(raw.as_bytes()).unwrap(), SaveMode::SingleText).unwrap();
        let text = std::str::from_utf8(&canonical).unwrap();
        assert!(text.contains(&format!("\"width_px\": {n}")), "{n}");
        let widths = &text[text.find("\"column_widths_px\"").unwrap()..];
        assert!(widths.find("\"B\"").unwrap() < widths.find("\"AA\"").unwrap());
        assert_eq!(
            save(&load(&canonical).unwrap(), SaveMode::SingleText).unwrap(),
            canonical
        );
    }
    let mut v = book();
    v["sheets"][1]["grid"]["column_widths_px"] = json!({});
    assert!(
        !String::from_utf8(bytes(&v))
            .unwrap()
            .contains("column_widths_px")
    );
}

#[test]
fn invalid_width_values_keys_and_interactive_bounds_are_rejected() {
    let v = book();
    for bad in [json!(0), json!(-0.5), json!("120"), Value::Null] {
        for path in ["/sheets/0/columns/0", "/sheets/1/grid"] {
            let mut bad_book = v.clone();
            if path.ends_with("grid") {
                bad_book.pointer_mut(path).unwrap()["column_widths_px"] = json!({"B":bad});
            } else {
                bad_book.pointer_mut(path).unwrap()["width_px"] = bad.clone();
            }
            assert!(
                load(&serde_json::to_vec(&bad_book).unwrap()).is_err(),
                "{path} {bad}"
            );
        }
    }
    for key in ["AC", "a", "0", "A0"] {
        let mut bad = v.clone();
        bad["sheets"][1]["grid"]["column_widths_px"] = json!({key:120});
        assert!(load(&serde_json::to_vec(&bad).unwrap()).is_err(), "{key}");
    }
    for n in [0, 4097] {
        assert!(
            edit_file_with_inverse(
                &bytes(&v),
                &edits(1, json!({"kind":"set_width","column":1,"width_px":n}))
            )
            .is_err()
        );
    }
}

#[test]
fn numeric_spellings_survive_replay_of_column_and_width_inverses() {
    let mut v = book();
    v["sheets"][0]["columns"][1]["width_px"] = json!(120);
    v["sheets"][1]["grid"]["column_widths_px"] = json!({"Z":120});
    let baseline = String::from_utf8(bytes(&v))
        .unwrap()
        .replace("\"width_px\": 120", "\"width_px\": 1.20E2")
        .replace("\"Z\": 120", "\"Z\": 1.20E2");
    roundtrip(
        baseline.as_bytes(),
        0,
        json!({"kind":"set_width","column":2,"width_px":140}),
    );
    roundtrip(
        baseline.as_bytes(),
        0,
        json!({"kind":"delete_column","index":1,"id":v["sheets"][0]["columns"][1]["id"]}),
    );
    roundtrip(baseline.as_bytes(), 1, splice("column", 26, 1, false));
}

#[test]
fn known_rich_text_is_content_and_only_its_extensions_block_column_deletion() {
    let mut v = book();
    let op = json!({"kind":"delete_column","index":1,"id":v["sheets"][0]["columns"][1]["id"]});
    v["sheets"][1]["cells"][1]["value"] = json!([{"t":"text","text":"計"}]);
    roundtrip(&bytes(&v), 0, op.clone());
    v["sheets"][1]["cells"][1]["value"][0]["x-formula"] = json!({"key":"計"});
    let e = rejected(&v, 0, op, "unknown_positional_data");
    assert_eq!(
        e.path.as_deref(),
        Some("/sheets/1/cells/1/value/0/x-formula/key")
    );
}

#[test]
fn a_refusal_keeps_all_locations_and_shows_five_in_the_user_message() {
    let mut v = book();
    v["sheets"][1]["cells"] = Value::Array(
        (1..=7)
            .map(|n| json!({"ref":format!("F{n}"),"value":"= B10"}))
            .collect(),
    );
    let error =
        edit_file_with_inverse(&bytes(&v), &edits(1, splice("row", 10, 1, false))).unwrap_err();
    assert_eq!(error.details().unwrap().referrers.len(), 7);
    let message = error.to_string();
    assert!(message.contains("F5") && !message.contains("F6") && message.contains("ほか2件"));
}

#[test]
fn undoing_an_insert_can_restore_a_previously_unresolved_name() {
    let mut v = book();
    v["sheets"][2]["cells"][0]["value"] = json!("= SUM(明細.予定)");
    let inserted = json!({"kind":"insert_column","index":2,"column":{"id":"01KCB0E0000000000000000088","name":"予定","type":"number"}});
    let after = roundtrip(&bytes(&v), 0, inserted);
    rejected(
        &after,
        0,
        json!({"kind":"delete_column","index":2,"id":"01KCB0E0000000000000000088"}),
        "reference_would_break",
    );
}

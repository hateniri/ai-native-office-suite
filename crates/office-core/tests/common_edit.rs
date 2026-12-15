use office_core::{Document, FileEdit, Id, edit_file_grouped, load};
use serde_json::{Value, json};
const REPORT: &[u8] = include_bytes!("../../office-web/samples/report.jmd");
const CONTRACT: &[u8] = include_bytes!("../../office-web/samples/contract.jmd");
const DECK: &[u8] = include_bytes!("../../office-web/samples/proposal.jslide");
const SHEET: &[u8] = include_bytes!("../../office-web/samples/estimate.jsheet");
const ID: &str = "01KCD100000000000000AB0001";
const BODY: &str = "01KCD100000000000000AB0002";
fn apply(src: &[u8], ops: Value) -> Result<(Vec<u8>, Vec<Vec<FileEdit>>), String> {
    let edits: Vec<FileEdit> = serde_json::from_value(ops).map_err(|e| e.to_string())?;
    let (out, groups) = edit_file_grouped(src, &edits).map_err(|e| e.to_string())?;
    Ok((out.unwrap_or_else(|| src.to_vec()), groups))
}
fn roundtrip(src: &[u8], action: Value) -> Vec<u8> {
    let (next, inverses) = apply(src, json!([action])).unwrap();
    assert_ne!(src, next);
    assert_eq!(inverses.len(), 1);
    let (undo, _) = apply(&next, json!(inverses[0])).unwrap();
    assert_eq!(src, undo);
    next
}
fn blocks(src: &[u8]) -> Vec<Id> {
    let Document::Doc(d) = load(src).unwrap() else {
        panic!()
    };
    d.blocks.iter().map(|b| b.id().unwrap()).collect()
}
#[test]
fn document_splices_moves_and_opaque_blocks_restore_the_original_spelling() {
    let ids = blocks(REPORT);
    let next = roundtrip(REPORT, json!({"op":"insert_paragraph","index":1,"id":ID}));
    assert_eq!(blocks(&next)[1].to_string(), ID);
    for op in [
        json!({"op":"delete_block","id":ids[1]}),
        json!({"op":"move_block","id":ids[0],"to":1}),
        json!({"op":"move_block","id":ids[1],"to":0}),
    ] {
        roundtrip(REPORT, op);
    }
    let mut raw = REPORT.to_vec();
    raw.extend_from_slice("\n\n::: vendor-widget color=blue\n原文を保持\n:::\n".as_bytes());
    roundtrip(
        &raw,
        json!({"op":"delete_block","id":blocks(&raw).last().unwrap()}),
    );
}
#[test]
fn each_input_owns_its_inverse_and_an_inserted_paragraph_accepts_text() {
    let a = json!({"op":"insert_paragraph","index":1,"id":ID});
    let b = json!({"block_id":ID,"inline_path":[0],"text":"追加した段落"});
    let c = json!({"op":"set_title","title":"  検証版  "});
    let (step1, _) = apply(REPORT, json!([a])).unwrap();
    let (step2, _) = apply(REPORT, json!([a, b])).unwrap();
    let (mut at, groups) = apply(REPORT, json!([a, b, c])).unwrap();
    assert_eq!(groups.len(), 3);
    for (group, expected) in groups
        .iter()
        .rev()
        .zip([step2.as_slice(), step1.as_slice(), REPORT])
    {
        at = apply(&at, json!(group)).unwrap().0;
        assert_eq!(at, expected);
    }
}
#[test]
fn slide_splices_moves_and_deletion_preserve_notes_layout_and_extensions() {
    let mut deck: Value = serde_json::from_slice(DECK).unwrap();
    deck["slides"][1]["x-retained"] = json!({"version":5,"note":["原文"]});
    let src = serde_json::to_vec(&deck).unwrap();
    let first = &deck["slides"][0]["id"];
    let second = &deck["slides"][1]["id"];
    let new = roundtrip(
        &src,
        json!({"op":"insert_slide","index":1,"id":ID,"body_id":BODY}),
    );
    let read: Value = serde_json::from_slice(&new).unwrap();
    assert_eq!(read["slides"][1]["layout"], "title-and-body");
    assert_eq!(read["slides"][1]["blocks"][0]["items"][0]["id"], BODY);
    for op in [
        json!({"op":"delete_slide","id":second}),
        json!({"op":"move_slide","id":second,"to":0}),
        json!({"op":"move_slide","id":first,"to":1}),
    ] {
        roundtrip(&src, op);
    }
}
#[test]
fn minimum_sizes_protected_signature_and_duplicate_ids_are_rejected_atomically() {
    let ids = blocks(CONTRACT);
    let doc = load(CONTRACT).unwrap();
    let Document::Doc(d) = doc else { panic!() };
    let sig = d
        .blocks
        .iter()
        .position(|b| {
            json!(b)["attrs"]["classes"]
                .as_array()
                .is_some_and(|a| a.iter().any(|v| v == "signature"))
        })
        .unwrap();
    let signature_row_id = d.blocks[sig].children()[0].id().unwrap();
    for op in [
        json!({"op":"insert_paragraph","index":1,"id":signature_row_id}),
        json!({"op":"delete_block","id":ids[sig]}),
        json!({"op":"move_block","id":ids[sig],"to":sig-1}),
        json!({"op":"insert_paragraph","index":1,"id":ids[0]}),
    ] {
        assert!(apply(CONTRACT, json!([op])).is_err());
    }
    let raw = std::str::from_utf8(REPORT)
        .unwrap()
        .split_once("\n---\n")
        .unwrap()
        .0
        .to_string()
        + "\n---\n\n本文\n";
    assert!(
        apply(
            raw.as_bytes(),
            json!([{"op":"delete_block","id":blocks(raw.as_bytes())[0]}])
        )
        .is_err()
    );
    let mut deck: Value = serde_json::from_slice(DECK).unwrap();
    deck["slides"].as_array_mut().unwrap().truncate(1);
    let src = serde_json::to_vec(&deck).unwrap();
    let id = &deck["slides"][0]["id"];
    for op in [
        json!({"op":"delete_slide","id":id}),
        json!({"op":"insert_slide","id":id,"body_id":BODY,"index":0}),
        json!({"op":"insert_slide","id":ID,"body_id":ID,"index":0}),
    ] {
        assert!(apply(&src, json!([op])).is_err());
    }
}
#[test]
fn titles_on_all_three_formats_keep_every_other_field_and_validate_character_count() {
    for src in [REPORT, SHEET, DECK, CONTRACT] {
        let next = roundtrip(src, json!({"op":"set_title","title":"  題名変更  "}));
        assert_eq!(load(&next).unwrap().meta().title, "題名変更");
        roundtrip(src, json!({"op":"set_title","title":"字".repeat(200)}));
        for title in ["  ".to_owned(), "字".repeat(201)] {
            assert!(apply(src, json!([{"op":"set_title","title":title}])).is_err());
        }
    }
}
#[test]
fn table_row_moves_keep_ids_cells_and_formulas_and_reverse_in_both_directions() {
    let v: Value = serde_json::from_slice(SHEET).unwrap();
    let old = &v["sheets"][0];
    for (index, to) in [(0, 1), (1, 0)] {
        let next = roundtrip(
            SHEET,
            json!({"sheet_id":old["id"],"operation":{"kind":"move_row","index":index,"to":to,"id":old["rows"][index]["id"]}}),
        );
        let data: Value = serde_json::from_slice(&next).unwrap();
        assert_eq!(data["sheets"][0]["rows"][to], old["rows"][index]);
        assert_eq!(data["sheets"][0]["columns"], old["columns"]);
    }
}
#[test]
fn recoverable_legacy_values_require_the_issued_restore_data() {
    let mut v: Value = serde_json::from_slice(SHEET).unwrap();
    let table = &mut v["sheets"][0];
    let id = table["id"].clone();
    let row = table["rows"][0]["id"].clone();
    let col = table["columns"][1]["id"].clone();
    table["rows"][0]["cells"][col.as_str().unwrap()] = json!("外部の旧値");
    table["columns"][1]["width_px"] = json!(120.5);
    let raw = serde_json::to_vec(&v).unwrap();
    for operation in [
        json!({"kind":"delete_row","id":row,"index":0}),
        json!({"kind":"set_width","column":2,"width_px":128}),
    ] {
        let (edited, groups) = apply(&raw, json!([{"sheet_id":id,"operation":operation}])).unwrap();
        let mut back = json!(groups[0]);
        assert!(back[0]["operation"]["seal"].is_string());
        let restored = apply(&edited, back.clone()).unwrap().0;
        assert_eq!(restored, raw);
        back[0]["operation"].as_object_mut().unwrap().remove("seal");
        assert!(apply(&edited, back).unwrap_err().contains("元に戻せません"));
    }
    let old = &v["sheets"][0];
    let mut restored_col = old["columns"][1].clone();
    let dummy = Id::generate().unwrap();
    restored_col["id"] = json!(dummy);
    restored_col["name"] = json!("復元欄");
    let request = json!({"sheet_id":id,"operation":{"kind":"restore_column","index":1,"column_json":restored_col.to_string(),
        "cells_json":json!({row.as_str().unwrap():"外部の旧値"}).to_string()}});
    assert!(
        apply(&raw, json!([request]))
            .unwrap_err()
            .contains("元に戻せません")
    );
}

#[test]
fn restoring_a_deleted_column_accepts_only_the_original_exceptional_cells() {
    let mut v: Value = serde_json::from_slice(SHEET).unwrap();
    let t = &mut v["sheets"][0];
    let tid = t["id"].clone();
    t["columns"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id":ID,"name":"旧数値","type":"number"}));
    for row in t["rows"].as_array_mut().unwrap() {
        row["cells"][ID] = json!("旧来の値");
    }
    let index = t["columns"].as_array().unwrap().len() - 1;
    let raw = serde_json::to_vec(&v).unwrap();
    let (after, groups) = apply(
        &raw,
        json!([{"sheet_id":tid,"operation":{"kind":"delete_column","index":index,"id":ID}}]),
    )
    .unwrap();
    let inverse = json!(groups[0]);
    assert_eq!(apply(&after, inverse.clone()).unwrap().0, raw);
    let mut stale = inverse.clone();
    stale[0]["operation"]["seal"] = json!("以前のプロセス");
    assert!(apply(&after, stale).unwrap_err().contains("元に戻せません"));
    let mut valid = inverse;
    let cells: Value =
        serde_json::from_str(valid[0]["operation"]["cells_json"].as_str().unwrap()).unwrap();
    let cells = Value::Object(
        cells
            .as_object()
            .unwrap()
            .keys()
            .map(|k| (k.clone(), json!(12)))
            .collect(),
    );
    valid[0]["operation"]["cells_json"] = json!(cells.to_string());
    valid[0]["operation"]["seal"] = Value::Null;
    valid.as_array_mut().unwrap().truncate(1);
    assert!(apply(&after, valid).is_ok());
}

#[test]
fn restoring_noncanonical_spelling_can_itself_be_reversed_without_losing_source_bytes() {
    let mut one = SHEET.to_vec();
    one.extend_from_slice(b"  \n");
    let mut two = SHEET.to_vec();
    two.extend_from_slice(b"\t\n");
    let (_, inverse) = apply(&one, json!([{"op":"set_title","title":"本文の控え"}])).unwrap();
    let spelling = inverse[0].last().unwrap();
    let (restored, back) = apply(&two, json!([spelling])).unwrap();
    assert_eq!(restored, one);
    assert_eq!(apply(&restored, json!(back[0])).unwrap().0, two);
}

use office_core::{FileEdit, edit_file};
use serde_json::{Value, json};

const INVOICE: &[u8] = include_bytes!("../../../tests/fixtures/invoice.jsheet");
const PROPOSAL: &[u8] = include_bytes!("../../../tests/fixtures/proposal.jslide");

fn parse(bytes: &[u8]) -> Value {
    serde_json::from_slice(bytes).unwrap()
}
fn apply(source: &Value, ops: Vec<Value>) -> Result<Option<Vec<u8>>, office_core::SaveError> {
    let edits: Vec<FileEdit> = serde_json::from_value(Value::Array(ops)).unwrap();
    edit_file(&serde_json::to_vec(source).unwrap(), &edits)
}
fn cell(source: &Value, col: usize, value: Value) -> Value {
    let table = &source["sheets"][0];
    json!({"sheet_id":table["id"],"target":{"kind":"table","row_id":table["rows"][0]["id"],
        "column_id":table["columns"][col]["id"]},"value":value})
}
fn layout(source: &Value, reference: &str, value: Value) -> Value {
    json!({"sheet_id":source["sheets"][1]["id"],"target":{"kind":"layout","reference":reference},"value":value})
}
fn block(b: &Value, text: &str) -> Value {
    json!({"block_id":b["id"],"inline_path":[0],"text":text})
}

#[test]
fn sheet_edits_preserve_exact_numbers_formulas_and_extensions() {
    let mut original = parse(INVOICE);
    original["sheets"][0]["columns"][0]["x-style"] = json!({"from":"plugin"});
    original["sheets"][0]["rows"][0]["cells"]["vendor"] = json!([{"v":null}]);
    original["sheets"].as_array_mut().unwrap().push(json!({
        "id":"01J9Z3K7Q8M2N4P6R8T0V2X490","name":"追加","kind":"plugin","payload":[1,2]}));
    let literal = "900719925474099312345678.0000000000000007";
    let ops = vec![
        cell(&original, 1, json!({"kind":"number","value":literal})),
        layout(
            &original,
            "A3",
            json!({"kind":"text","value":"= ROUND(SUM(明細.金額), 0)"}),
        ),
    ];
    let mut expected = original.clone();
    expected["format_version"] = json!("1.1");
    let id = expected["sheets"][0]["columns"][1]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    expected["sheets"][0]["rows"][0]["cells"][id] = serde_json::from_str(literal).unwrap();
    expected["sheets"][1]["cells"][1]["value"] = json!("= ROUND(SUM(明細.金額), 0)");
    let output = apply(&original, ops.clone()).unwrap().unwrap();
    assert_eq!(parse(&output), expected);
    assert!(apply(&expected, ops).unwrap().is_none());
}

#[test]
fn editing_a_migrated_sheet_preserves_other_caches_and_drops_a_replaced_formulas_cache() {
    let mut source = parse(INVOICE);
    source["format_version"] = json!("1.0");
    let sheet = &mut source["sheets"][1];
    sheet["x-xlsx:dimensions"] = json!({
        "column_width_unit": "excel_character", "row_height_unit": "pt",
        "column_widths": {"2": 10}, "row_heights": {}, "x-vendor": [1, 2]
    });
    let cell = &mut sheet["cells"][1];
    cell["x-xlsx:formula"] = json!("=UNKNOWN()");
    cell["value"] = json!([{"t":"text","text":"=literal"}]);
    let cache = cell["value"].clone();
    let change = |r, v| layout(&source, r, json!({"kind":"text","value":v}));
    let saved = parse(&apply(&source, vec![change("A1", "表紙")]).unwrap().unwrap());
    let saved_sheet = &saved["sheets"][1];
    assert_eq!(saved_sheet["dimensions"]["x-vendor"], json!([1, 2]));
    assert!(saved_sheet.get("x-xlsx:dimensions").is_none());
    assert_eq!(saved_sheet["cells"][1]["value"], "=UNKNOWN()");
    assert_eq!(saved_sheet["cells"][1]["cached_value"], cache);
    assert!(saved_sheet["cells"][1].get("x-xlsx:formula").is_none());
    for replacement in ["=1+2", "明細"] {
        let saved = parse(
            &apply(&source, vec![change("A3", replacement)])
                .unwrap()
                .unwrap(),
        );
        let cell = &saved["sheets"][1]["cells"][1];
        assert_eq!(cell["value"], replacement);
        assert!(cell.get("cached_value").is_none());
    }
}

#[test]
fn table_values_use_column_types_and_protect_structured_or_computed_cells() {
    let mut original = parse(INVOICE);
    let label = original["sheets"][0]["columns"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    original["sheets"][0]["rows"][0]["cells"][&label] = json!([{"t":"text","text":"品目","x":7}]);
    for (col, value) in [
        (0, json!({"kind":"text","value":"消去"})),
        (1, json!({"kind":"number","value":"NaN"})),
        (2, json!({"kind":"number","value":"1.5"})),
        (3, json!({"kind":"text","value":"未登録"})),
        (4, json!({"kind":"empty"})),
    ] {
        assert!(apply(&original, vec![cell(&original, col, value)]).is_err());
    }
    let op = cell(&original, 2, json!({"kind":"empty"}));
    let output = parse(&apply(&original, vec![op.clone()]).unwrap().unwrap());
    let price = original["sheets"][0]["columns"][2]["id"].as_str().unwrap();
    assert!(output["sheets"][0]["rows"][0]["cells"][price].is_null());
    assert_eq!(
        output["sheets"][0]["rows"][0]["cells"][&label],
        original["sheets"][0]["rows"][0]["cells"][&label]
    );
    assert!(apply(&original, vec![op.clone(), op]).is_err());
    original["sheets"][0]["columns"][0]["type"] = json!("plugin");
    original["sheets"][0]["rows"][0]["cells"][&label] = json!("文字");
    assert!(
        apply(
            &original,
            vec![cell(&original, 0, json!({"kind":"text","value":"変更"}))]
        )
        .is_err()
    );
}

#[test]
fn json_edits_refuse_ambiguous_targets_and_source_data_the_writer_would_erase() {
    let base = parse(INVOICE);
    let op = cell(&base, 1, json!({"kind":"number","value":"4"}));
    let mut duplicate = base.clone();
    duplicate["sheets"][0]["rows"][1]["id"] = base["sheets"][0]["rows"][0]["id"].clone();
    assert!(apply(&duplicate, vec![op.clone()]).is_err());
    let mut cached = base.clone();
    let computed = base["sheets"][0]["columns"][4]["id"].as_str().unwrap();
    cached["sheets"][0]["rows"][0]["cells"][computed] = json!(999);
    assert!(apply(&cached, vec![op.clone()]).is_err());
    let mut omitted = base;
    omitted["sheets"][1]["borders"] = json!([]);
    assert!(
        apply(&omitted, vec![op])
            .unwrap_err()
            .to_string()
            .contains("/sheets/1/borders")
    );
    assert!(apply(&omitted, vec![]).unwrap().is_none());
}

#[test]
fn slide_text_edits_leave_roles_notes_layout_unknown_blocks_and_marks_intact() {
    let mut original = parse(PROPOSAL);
    let group = &mut original["slides"][0]["blocks"][0];
    group["x-role"] = json!({"color":"blue"});
    group["items"][0]["content"][0]["x-run"] = json!([1, null]);
    group["items"]
        .as_array_mut()
        .unwrap()
        .push(json!({"type":"widget","id":"01J9Z3K7Q8M2N4P6R8T0V2X491","data":{"next":[1]}}));
    let op = block(&group["items"][0], "次週は三つの現場で試します。");
    let mut expected = original.clone();
    expected["format_version"] = json!(office_core::CURRENT_VERSION);
    expected["slides"][0]["blocks"][0]["items"][0]["content"][0]["text"] = op["text"].clone();
    assert_eq!(
        parse(&apply(&original, vec![op.clone()]).unwrap().unwrap()),
        expected
    );
    assert!(apply(&expected, vec![op]).unwrap().is_none());
    let unknown = &original["slides"][0]["blocks"][0]["items"][1];
    assert!(apply(&original, vec![block(unknown, "置換")]).is_err());
}

#[test]
fn slide_titles_notes_and_nested_text_share_one_atomic_edit() {
    let mut original = parse(PROPOSAL);
    let id = original["slides"][1]["id"].clone();
    let note = block(&original["slides"][0]["notes_blocks"][0], "次の確認");
    let ops = vec![
        json!({"slide_id":id,"field":"title","text":"決定事項"}),
        json!({"slide_id":id,"field":"notes","text":"説明する"}),
        note.clone(),
    ];
    let changed = parse(&apply(&original, ops.clone()).unwrap().unwrap());
    assert_eq!(changed["slides"][1]["title"], "決定事項");
    assert_eq!(changed["slides"][1]["notes"], "説明する");
    assert_eq!(
        changed["slides"][0]["notes_blocks"][0]["content"][0]["text"],
        "次の確認"
    );
    assert!(apply(&changed, ops.clone()).unwrap().is_none());
    original["slides"][0]["blocks"][0]["items"][0]["id"] = note["block_id"].clone();
    assert!(apply(&original, ops).is_err());
}

#[test]
fn slide_table_cells_and_child_headings_keep_their_formats_and_positions() {
    let mut original = parse(PROPOSAL);
    let table = json!({"id":"01J9Z3K7Q8M2N4P6R8T0V2X480","type":"table","children":[
        {"id":"01J9Z3K7Q8M2N4P6R8T0V2X481","type":"table_row","children":[
            {"id":"01J9Z3K7Q8M2N4P6R8T0V2X482","type":"table_cell","content":[{"t":"text","text":"表中","marks":["bold"]}]},
            {"id":"01J9Z3K7Q8M2N4P6R8T0V2X483","type":"table_cell","children":[
                {"id":"01J9Z3K7Q8M2N4P6R8T0V2X484","type":"heading","attrs":{"level":1},
                 "content":[{"t":"text","text":"詳細"}]}]}]}]});
    let cells = &table["children"][0]["children"];
    let edits = vec![
        block(&cells[0], "次回"),
        block(&cells[1]["children"][0], "確認"),
    ];
    original["slides"][1]["blocks"] = json!([{"role":"body","items":[table]}]);
    let after = parse(&apply(&original, edits).unwrap().unwrap());
    let mut expected = original;
    expected["format_version"] = json!(office_core::CURRENT_VERSION);
    let cells = &mut expected["slides"][1]["blocks"][0]["items"][0]["children"][0]["children"];
    cells[0]["content"][0]["text"] = json!("次回");
    cells[1]["children"][0]["content"][0]["text"] = json!("確認");
    assert_eq!(after, expected);
}

use office_core::{
    Document, Sheet,
    forms::validate_form,
    load,
    operations::{Evaluator, Problem},
};
use serde_json::{Value, json};

const VALID: &str = include_str!("../../../tests/fixtures/forms/invoice-valid.jsheet");
const FIXED: &str = include_str!("../../../tests/fixtures/invoice.jsheet");
const MISSING: &str = include_str!("../../../tests/fixtures/forms/invoice-missing.jsheet");
const INCORRECT: &str = include_str!("../../../tests/fixtures/forms/invoice-incorrect.jsheet");
fn model() -> Value {
    serde_json::from_str(VALID).unwrap()
}
fn set_cell(v: &mut Value, name: &str, value: Value) {
    let cell = v["sheets"][1]["cells"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|c| c["ref"] == name)
        .unwrap();
    cell["value"] = value;
}
fn calculate(v: &Value, addr: &str) -> Result<Value, Problem> {
    let Document::Sheet(b) = load(&serde_json::to_vec(v).unwrap()).unwrap() else {
        panic!()
    };
    let Sheet::Layout(s) = &b.sheets[1] else {
        panic!()
    };
    let c = s.cells.iter().find(|c| c.reference == addr).unwrap();
    Evaluator::new(&b).layout_cell(s, c)
}
fn report(input: &[u8]) -> Value {
    let doc = load(input).unwrap();
    serde_json::to_value(validate_form(&doc, "invoice-jp").unwrap()).unwrap()
}
fn codes(r: &Value) -> Vec<&str> {
    r["issues"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| {
            assert!(i["location"].as_str().unwrap().starts_with('/'));
            assert!(!i["message"].as_str().unwrap().is_empty());
            i["code"].as_str().unwrap()
        })
        .collect()
}

#[test]
fn invoice_uses_named_cells_and_rounds_once_per_rate() {
    let r = report(VALID.as_bytes());
    assert!(codes(&r).is_empty(), "{r}");
    assert_eq!(
        r["totals"],
        json!([{"rate":10,"gross":218,"tax":19},{"rate":8,"gross":195,"tax":14}])
    );
    assert_eq!(r["total"], 413);
    for (method, f, a, b) in [
        ("切り上げ", "ROUNDUP", 20, 15),
        ("四捨五入", "ROUND", 20, 14),
    ] {
        let mut v = model();
        set_cell(&mut v, "B6", json!(method));
        set_cell(&mut v, "B9", json!(format!("= {f}(B8 * 10 / 110, 0)")));
        set_cell(&mut v, "B11", json!(format!("= {f}(B10 * 8 / 108, 0)")));
        let r = report(&serde_json::to_vec(&v).unwrap());
        assert!(codes(&r).is_empty(), "{r}");
        assert_eq!(
            (
                r["totals"][0]["tax"].as_i64(),
                r["totals"][1]["tax"].as_i64()
            ),
            (Some(a), Some(b))
        );
    }
}

#[test]
fn missing_and_invalid_invoice_items_are_reported_without_guessing() {
    let fixed = report(FIXED.as_bytes());
    assert_eq!(
        codes(&fixed),
        [
            "registration_number.missing",
            "issuer.missing",
            "recipient.missing",
            "transaction_date.missing",
            "rounding.missing",
            "gross_10.missing",
            "tax_10.missing"
        ]
    );
    assert_eq!(fixed["total"], 378400);
    let missing = report(MISSING.as_bytes());
    assert_eq!(
        codes(&missing),
        [
            "registration_number.missing",
            "issuer.missing",
            "rounding.missing"
        ]
    );
    assert!(missing["totals"][0]["tax"].is_null());
    let bad = report(INCORRECT.as_bytes());
    assert_eq!(
        codes(&bad),
        [
            "registration_number.invalid",
            "transaction_date.invalid",
            "reduced_mark.missing",
            "tax_10.mismatch",
            "gross_8.mismatch",
            "tax_8.mismatch"
        ]
    );
}

#[test]
fn conditional_aggregates_share_row_and_layout_values_with_exact_decimals() {
    let mut v = model();
    assert_eq!(calculate(&v, "B13").unwrap(), 2);
    let price = v["sheets"][0]["columns"][2]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    v["sheets"][0]["rows"][0]["cells"][&price] = json!(9007199254740993i64);
    assert_eq!(calculate(&v, "B8").unwrap(), 9007199254741102i64);
    set_cell(
        &mut v,
        "B13",
        json!("= COUNTIF(明細.単価, 1.09e2) + SUMIF(明細.品目, \"お茶\", 明細.金額)"),
    );
    assert_eq!(calculate(&v, "B13").unwrap(), 96);
    set_cell(&mut v, "B13", json!("= 請求書.B9 + 8%消費税額"));
    assert!(calculate(&v, "B13").unwrap().is_number());
    v["sheets"][0]["columns"][4]["formula"] = json!("= COUNTIF(明細.税率区分, \"10%\") * 数量");
    assert_eq!(calculate(&v, "B12").unwrap(), 8);
}

#[test]
fn formula_errors_identify_cells_and_unknown_functions_leave_the_source_intact() {
    for (formula, kind) in [
        ("= B8", "circular_reference"),
        ("= B9", "circular_reference"),
        ("= 1/0", "div_by_zero"),
        ("= SUM(消えた表.金額)", "unresolved_reference"),
        ("= SUM(明細.品目)", "type_mismatch"),
        ("= SUMIF(明細.税率区分, 10, 明細.金額)", "type_mismatch"),
        (
            "= SUMIF(明細.税率区分, \"10%\", 明細.品目)",
            "type_mismatch",
        ),
    ] {
        let mut v = model();
        set_cell(&mut v, "B8", json!(formula));
        let e = calculate(&v, "B8").unwrap_err();
        assert_eq!((e.code, e.kind), ("formula_error", Some(kind)), "{formula}");
        assert!(e.location.contains("/cells/B"), "{e:?}");
    }
    let mut v = model();
    set_cell(&mut v, "B8", json!("= FUTURE(明細.金額)"));
    let original = v.clone();
    assert_eq!(calculate(&v, "B8").unwrap_err().code, "unsupported");
    assert_eq!(v, original);
}

#[test]
fn generation_fills_native_fields_and_preserves_literal_jmd_text() {
    use office_core::forms::generate_from_template;
    const LETTER: &[u8] = include_bytes!("../../../tests/fixtures/forms/letter-template.jmd");
    let template = load(LETTER).unwrap();
    let data = json!({"fields":{"件名":"ご請求","宛名":"*青葉*","金額":413}});
    let output = generate_from_template(LETTER, &template, data, "送付状", "local").unwrap();
    assert_ne!(template.id(), output.id);
    let Document::Doc(d) = load(&output.bytes).unwrap() else {
        panic!()
    };
    assert_eq!(d.header.meta.title, "送付状");
    assert_eq!(
        office_core::operations::block_text(&d.blocks[1]),
        "*青葉* 御中"
    );
    assert_eq!(
        office_core::operations::block_text(&d.blocks[2]),
        "請求金額は 413 円です。"
    );
    for (data, location) in [
        (json!({"fields":{"件名":"題"}}), "/data/fields/宛名"),
        (json!({"fields":{"件名":[]}}), "/data/fields/件名"),
    ] {
        let err = generate_from_template(LETTER, &template, data, "題", "local")
            .err()
            .unwrap();
        assert_eq!(
            (err.code, err.location.as_str()),
            ("validation_failed", location)
        );
    }
}

#[test]
fn filling_layout_fields_preserves_literal_values_and_unrelated_rich_content() {
    use office_core::forms::generate_from_template;
    let mut v = model();
    let extra = json!({"t":"future","content":[{"t":"field","name":"対象外"}],"config":null});
    let rich = json!([{"type":"paragraph","attrs":{},"children":[],"content":[
        {"t":"link","href":"#entry","content":[{"t":"field","name":"宛名","ext":1}]},
        {"t":"text","text":" 様","marks":[]}, extra
    ]}]);
    set_cell(&mut v, "B2", rich.clone());
    set_cell(&mut v, "B3", json!("{{field:宛名}}"));
    set_cell(&mut v, "B4", json!("{{field:個数}}"));
    let source = serde_json::to_vec(&v).unwrap();
    let data = json!({"fields":{"宛名":"=1/0","個数":12}});
    let new =
        generate_from_template(&source, &load(&source).unwrap(), data, "請求書", "local").unwrap();
    let sheet: Value = serde_json::from_slice(&new.bytes).unwrap();
    let cells = sheet["sheets"][1]["cells"].as_array().unwrap();
    let at = |name| &cells.iter().find(|c| c["ref"] == name).unwrap()["value"];
    let mut filled = rich;
    filled[0]["content"][0]["content"][0] = json!({"t":"text","text":"=1/0","ext":1});
    assert_eq!(at("B2"), &filled);
    assert_eq!(at("B3"), &json!([{"t":"text","text":"=1/0"}]));
    assert_eq!(at("B4"), 12);
}

#[test]
fn invoice_distinguishes_unfilled_rich_fields_from_invalid_typed_values() {
    let mut v = model();
    set_cell(
        &mut v,
        "B2",
        json!([{"type":"paragraph", "content":[
            {"t":"ruby","base":"青葉","ruby":"あおば"}, {"t":"text","text":"社","marks":["bold"]},
            {"t":"future","content":[{"t":"field","name":"opaque"}]}
        ]}]),
    );
    set_cell(
        &mut v,
        "B3",
        json!([{"t":"text","text":"T12345"},
        {"t":"link","href":"#id","content":[{"t":"text","text":"67890123"}]}]),
    );
    assert!(codes(&report(&serde_json::to_vec(&v).unwrap())).is_empty());
    set_cell(
        &mut v,
        "B2",
        json!([{"t":"text","text":"株式会社"},
        {"t":"link","href":"#name","content":[{"t":"field","name":"社名"}]}]),
    );
    set_cell(&mut v, "B3", json!([{"t":"text","text":"t1234567890123"}]));
    set_cell(&mut v, "B4", json!([{"t":"text","text":"　 "}]));
    set_cell(&mut v, "B5", json!(20261129));
    assert_eq!(
        codes(&report(&serde_json::to_vec(&v).unwrap())),
        [
            "registration_number.invalid",
            "issuer.missing",
            "recipient.missing",
            "transaction_date.invalid",
        ]
    );
}

#[test]
fn empty_line_items_point_to_the_identified_table() {
    let mut v = model();
    let sheet = v["sheets"][0]["id"].as_str().unwrap().to_owned();
    v["sheets"][0]["rows"] = json!([]);
    let result = report(&serde_json::to_vec(&v).unwrap());
    let issue = result["issues"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["code"] == "line_items.missing")
        .unwrap();
    assert_eq!(issue["location"], format!("/sheets/{sheet}/rows"));
}

#[test]
fn invoice_formulas_compare_exact_values_and_only_evaluate_the_selected_if_arm() {
    let mut v = model();
    for (formula, expected) in [
        ("= IF(0.1 + 0.2 = 0.3, 5, 1 / 0)", 5),
        ("= IF(1 = \"1\", 未定義.A1, 6)", 6),
    ] {
        set_cell(&mut v, "B13", json!(formula));
        assert_eq!(calculate(&v, "B13").unwrap(), expected);
    }
    set_cell(&mut v, "B13", json!("= IF(true, 1 / 0, 7)"));
    assert_eq!(calculate(&v, "B13").unwrap_err().kind, Some("div_by_zero"));
}

#[test]
fn comparisons_use_the_other_operands_type_for_blanks_and_unicode_text_equality() {
    let mut v = model();
    v["sheets"][1]["cells"].as_array_mut().unwrap().extend([
        json!({"ref": "J20", "value": "abc"}),
        json!({"ref": "J21", "value": [{"t": "text", "text": "aBc"}]}),
        json!({"ref": "J22", "value": null}),
    ]);
    // J25 is absent. J22 is a physical blank.
    for (condition, expected) in [
        ("J25=0", "y"),
        (r#"J20="ABC""#, "y"),
        ("0=J25", "y"),
        ("J25=FALSE", "y"),
        ("FALSE=J22", "y"),
        ("J22=J25", "y"),
        (r#"J25="""#, "y"),
        ("J25=TRUE", "n"),
        (r#"J25="0""#, "n"),
        (r#"""=0"#, "n"),
        ("0=FALSE", "n"),
        (r#"J20<>"ABC""#, "n"),
        (r#"J21<>"AbD""#, "y"),
        ("J20=J21", "y"),
        (r#""Ａ"="A""#, "n"),
        (r#""É"="é""#, "y"),
        (r#""ＡＢＣ"="ａｂｃ""#, "y"),
        (r#""é"<>"É""#, "n"),
        (r#""ａｂｃ"<>"ＡＢＣ""#, "n"),
        (r#""É"<>"e""#, "y"),
        (r#""É "<>"é""#, "y"),
        (r#""µ"="Μ""#, "y"),
        (r#""ſ"="S""#, "y"),
        ("J25>=0", "y"),
        ("J25>=1", "n"),
        ("-1<J25", "y"),
        (r#"J25<"A""#, "y"),
        (r#"""<=J22"#, "y"),
        ("TRUE>J25", "y"),
        ("J22>FALSE", "n"),
        (r#""AbB"<J20"#, "y"),
        (r#""A12">="a12""#, "y"),
        (r#"1<"ア""#, "y"),
        (r#"1<"ß""#, "y"),
        (r#""{"<FALSE"#, "y"),
        ("J20>=1", "y"),
        ("FALSE>J20", "y"),
    ] {
        let formula = format!(r#"=IF({condition},"y","n")"#);
        set_cell(&mut v, "B13", json!(formula));
        assert_eq!(calculate(&v, "B13").unwrap(), expected, "{formula}");
    }
}

#[test]
fn countif_and_sumif_share_text_and_blank_criteria_across_ranges_and_tables() {
    let mut v = model();
    let item = v["sheets"][0]["columns"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    for (row, value) in [json!("abc"), json!("ABC"), json!("ＡＢＣ"), Value::Null]
        .into_iter()
        .enumerate()
    {
        v["sheets"][0]["rows"][row]["cells"][&item] = value;
    }
    let cells = v["sheets"][1]["cells"].as_array_mut().unwrap();
    cells.extend([
        json!({"ref": "J20", "value": [{"t": "text", "text": "abc"}]}),
        json!({"ref": "J21", "value": "ABC"}),
        json!({"ref": "J22", "value": "ＡＢＣ"}),
        json!({"ref": "K20", "value": 109}),
        json!({"ref": "K21", "value": 109}),
        json!({"ref": "K22", "value": 100}),
        json!({"ref": "K23", "value": 95}),
        json!({"ref": "J24", "value": 0}),
        json!({"ref": "J25", "value": false}),
        json!({"ref": "J26", "value": "00"}),
        json!({"ref": "J27", "value": "=\"\""}),
        json!({"ref": "J28", "value": [{"t": "text", "text": "É"}]}),
        json!({"ref": "J29", "value": "é"}),
        json!({"ref": "J30", "value": "ａｂｃ"}),
        json!({"ref": "K28", "value": 2}),
        json!({"ref": "K29", "value": 3}),
    ]);
    for (formula, expected) in [
        (r#"=COUNTIF(J20:J23,"AbC")"#, 2),
        (r#"=COUNTIF(明細.品目,"AbC")"#, 2),
        (r#"=COUNTIF(J20:J23,"ａｂｃ")"#, 1),
        (r#"=COUNTIF(明細.品目,"ａｂｃ")"#, 1),
        (r#"=COUNTIF(J20:J30,"ａｂｃ")"#, 2),
        (r#"=COUNTIF(J20:J30,"é")"#, 2),
        (r#"=SUMIF(J20:J23,"ａｂｃ",K20:K23)"#, 100),
        (r#"=SUMIF(明細.品目,"ａｂｃ",明細.単価)"#, 100),
        (r#"=SUMIF(J20:J30,"é",K20:K30)"#, 5),
        (r#"=SUMIF(J20:J23,"AbC",K20:K23)"#, 218),
        (r#"=SUMIF(明細.品目,"AbC",明細.単価)"#, 218),
        (r#"=SUMIF(J20:J23,"",K20:K23)"#, 95),
        (r#"=SUMIF(明細.品目,"",明細.単価)"#, 95),
        (r#"=COUNTIF(J23:J27,"")"#, 2),
        ("=COUNTIF(J23:J27,0)", 2),
        ("=COUNTIF(J23:J27,J23)", 2),
        ("=COUNTIF(明細.単価,J23)", 0),
        ("=COUNTIF(J23:J27,FALSE)", 1),
    ] {
        set_cell(&mut v, "B13", json!(formula));
        assert_eq!(calculate(&v, "B13").unwrap(), expected, "{formula}");
    }
}

#[test]
fn table_criteria_fold_sigma_and_check_ambiguity_even_without_rows() {
    let mut v = model();
    let table = &mut v["sheets"][0];
    let item = table["columns"][0]["id"].as_str().unwrap().to_owned();
    for (row, label) in table["rows"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .zip(["ΑΣ", "İ", "ß", "ας"])
    {
        row["cells"][&item] = json!(label);
    }
    for (formula, expected) in [
        (r#"=COUNTIF(明細.品目,"ασ")"#, 2),
        (r#"=SUMIF(明細.品目,"ΑΣ",明細.単価)"#, 204),
    ] {
        set_cell(&mut v, "B13", json!(formula));
        assert_eq!(calculate(&v, "B13").unwrap(), expected, "{formula}");
    }
    v["sheets"][0]["rows"] = json!([]);
    for (formula, codepoint) in [
        (r#"=COUNTIF(明細.品目,"İ")"#, "U+0130"),
        (r#"=SUMIF(明細.品目,"ß",明細.単価)"#, "U+00DF"),
    ] {
        set_cell(&mut v, "B13", json!(formula));
        let error = calculate(&v, "B13").unwrap_err();
        assert_eq!(error.code, "unsupported", "{formula}");
        assert!(error.message.contains(codepoint), "{}", error.message);
    }
}

#[test]
fn text_formulas_choose_the_live_branch_and_keep_digits_and_spaces() {
    let mut v = model();
    set_cell(&mut v, "B2", json!([{"t":"text","text":"　札😀幌 "}]));
    set_cell(&mut v, "B3", json!("007000"));
    for (formula, expected) in [
        (r#"=IF(A40="", "　年　月", UNKNOWN())"#, "　年　月"),
        (r#"=IF(""=A40, "", 1/0)"#, ""),
        (r#"=IF(A40>=1,1/0,IF(0>=A40,"空欄","?"))"#, "空欄"),
        (
            r#"=IF(B3="",UNKNOWN(),LEFT($B$3)&MID(B3,2,2)&RIGHT(B3))"#,
            "0070",
        ),
        (
            r#"=CONCATENATE(LEFT(B2,2),MID(B2,3,1),RIGHT(B2,2),A40)"#,
            "　札😀幌 ",
        ),
        (
            r#"=IF(1.000000000000000001>=1, "a""b)&,"&-2*3+7, UNKNOWN())"#,
            "a\"b)&,1",
        ),
        (
            r#"=CONCATENATE(9007199254740993,":",0.1+0.2,true)"#,
            "9007199254740993:0.3TRUE",
        ),
        (r#"=LEFT(B2,0)&MID(B2,999,2)&RIGHT("札",99)"#, "札"),
    ] {
        set_cell(&mut v, "B13", json!(formula));
        assert_eq!(calculate(&v, "B13").unwrap(), expected, "{formula}");
    }
    for (formula, kind) in [
        (r#"=MID("文字",0,1)"#, Some("invalid_argument")),
        (r#"=RIGHT("文字",-1)"#, Some("invalid_argument")),
        (r#"="1"+2"#, Some("type_mismatch")),
        (r#"=CONCATENATE("金額",1/3)"#, None),
    ] {
        set_cell(&mut v, "B13", json!(formula));
        assert_eq!(calculate(&v, "B13").unwrap_err().kind, kind, "{formula}");
    }
    for (value, cache) in [
        (Value::Null, json!("")),
        (Value::Null, json!(0)),
        (Value::Null, json!(false)),
        (json!("abc"), json!("ABC")),
        (json!([{"t": "text", "text": "abc"}]), json!("ABC")),
        (json!("3"), json!(3)),
        (json!(" "), json!("")),
    ] {
        assert!(!Evaluator::values_equal(&value, &cache).unwrap());
    }
}

#[test]
fn layout_ranges_align_numeric_criteria_and_handle_sparse_grids() {
    let mut v = model();
    set_cell(&mut v, "B2", json!("=1/10"));
    set_cell(&mut v, "B3", json!("10%"));
    set_cell(&mut v, "B4", json!("=2/10"));
    for (formula, expected) in [
        (r#"=COUNTIF($B2:B$4,"10%")"#, json!(2)),
        (r#"=SUMIF(B2:B4,0.1)"#, json!(0.1)),
        (r#"=SUM(B2:B3,B4)"#, json!(0.3)),
    ] {
        set_cell(&mut v, "B13", json!(formula));
        assert_eq!(calculate(&v, "B13").unwrap(), expected, "{formula}");
    }
    v["sheets"][1]["grid"]["columns"] = json!(16384);
    v["sheets"][1]["grid"]["rows"] = json!(1048576);
    set_cell(&mut v, "B13", json!(r#"=COUNTIF(D1:XFD1048576,"")"#));
    assert_eq!(calculate(&v, "B13").unwrap(), 16_381u64 * 1_048_576);

    // Punctuation in a table column name is not a layout range or operator.
    v["sheets"][0]["columns"][2]["name"] = json!("単価:税込&表示");
    set_cell(&mut v, "B13", json!("=COUNTA(明細.単価:税込&表示)"));
    assert_eq!(
        calculate(&v, "B13").unwrap(),
        v["sheets"][0]["rows"].as_array().unwrap().len()
    );
}

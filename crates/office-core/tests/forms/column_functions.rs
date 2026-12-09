use super::{check, errors, eval, model, set_table_value};
use office_core::{Document, Sheet, load, operations::computed_rows};
use serde_json::{Value, json};

#[test]
fn average_divides_by_the_number_of_nonempty_cells_without_rounding() {
    let mut book = model();
    check(&mut book, &[("average(明細.金額)", json!(103.25))]);
    for (i, value) in [json!(-2.5), Value::Null, json!(0.5), json!(0)]
        .into_iter()
        .enumerate()
    {
        set_table_value(&mut book, i, 1, value);
    }
    check(&mut book, &[("AVERAGE(明細.数量)*3", json!(-2))]);
    assert_eq!(
        eval(&mut book, "AVERAGE(明細.数量)").unwrap_err().code,
        "unsupported"
    );
    book["sheets"][0]["rows"] = json!([]);
    errors(&mut book, &[("AVERAGE(明細.数量)", "div_by_zero")]);
}

#[test]
fn count_includes_zero_and_negative_numbers_and_skips_empty_cells() {
    let mut book = model();
    set_table_value(&mut book, 0, 1, json!(0));
    set_table_value(&mut book, 1, 1, json!(-1));
    set_table_value(&mut book, 2, 1, Value::Null);
    check(
        &mut book,
        &[
            ("COUNT(明細.数量)", json!(3)),
            ("COUNT(明細.金額)", json!(3)),
        ],
    );
    book["sheets"][0]["rows"] = json!([]);
    check(&mut book, &[("COUNT(明細.数量)", json!(0))]);
}

#[test]
fn counta_counts_empty_strings_zero_and_false_but_skips_null() {
    let mut book = model();
    book["sheets"][0]["columns"][4]["type"] = json!("formula");
    book["sheets"][0]["columns"][4]["formula"] =
        json!(r#"= IF(品目="封筒","",IF(品目="便箋",0,IF(品目="りんご",false,請求書.C1)))"#);
    check(
        &mut book,
        &[
            ("COUNTA(明細.品目)", json!(4)),
            ("COUNTA(明細.金額)", json!(3)),
        ],
    );
    book["sheets"][0]["rows"] = json!([]);
    check(&mut book, &[("COUNTA(明細.品目)", json!(0))]);
}

#[test]
fn min_ignores_null_and_compares_exact_numbers() {
    let mut book = model();
    check(&mut book, &[("MIN(明細.単価)", json!(95))]);
    let least: Value = serde_json::from_str("-9007199254740993.25").unwrap();
    set_table_value(&mut book, 0, 1, Value::Null);
    set_table_value(&mut book, 1, 1, json!(-9007199254740993_i64));
    set_table_value(&mut book, 2, 1, least.clone());
    check(&mut book, &[("MIN(明細.数量)", least)]);
    book["sheets"][0]["rows"] = json!([]);
    check(&mut book, &[("MIN(明細.数量)", Value::Null)]);
}

#[test]
fn max_returns_a_negative_maximum_and_null_when_all_values_are_empty() {
    let mut book = model();
    let greatest: Value = serde_json::from_str("-9007199254740992.75").unwrap();
    for i in 0..4 {
        set_table_value(&mut book, i, 1, Value::Null);
    }
    check(
        &mut book,
        &[
            ("MAX(明細.数量)", Value::Null),
            ("MIN(明細.数量)", Value::Null),
        ],
    );
    errors(&mut book, &[("AVERAGE(明細.数量)", "div_by_zero")]);
    set_table_value(&mut book, 1, 1, json!(-9007199254740993_i64));
    set_table_value(&mut book, 2, 1, greatest.clone());
    check(&mut book, &[("MAX(明細.数量)", greatest)]);
}

#[test]
fn column_functions_validate_the_column_and_propagate_computed_cell_errors() {
    let mut book = model();
    book["sheets"][0]["columns"][4]["type"] = json!("formula");
    book["sheets"][0]["columns"][4]["formula"] = json!("= false");
    for op in ["AVERAGE", "COUNT", "MIN", "MAX"] {
        errors(
            &mut book,
            &[
                (&format!("{op}(明細.品目)"), "type_mismatch"),
                (&format!("{op}(明細.金額)"), "type_mismatch"),
            ],
        );
    }
    book["sheets"][0]["columns"][4]["formula"] = json!("= 1/0");
    for op in ["AVERAGE", "COUNT", "COUNTA", "MIN", "MAX"] {
        errors(
            &mut book,
            &[
                (&format!("{op}(明細.金額)"), "div_by_zero"),
                (&format!("{op}(明細.不存在)"), "unresolved_reference"),
                (&format!("{op}()"), "invalid_formula"),
                (&format!("{op}(明細.数量,明細.単価)"), "invalid_formula"),
            ],
        );
    }
}

#[test]
fn lookup_reads_the_matched_row_and_preserves_the_return_cells_type_and_precision() {
    let mut book = model();
    set_table_value(&mut book, 1, 1, Value::Null);
    check(
        &mut book,
        &[
            (r#"LOOKUP("りんご",明細,税率区分)"#, json!("8%（軽減）")),
            (r#"LOOKUP("便箋",明細,数量)"#, Value::Null),
        ],
    );
    book["sheets"][0]["columns"][4]["type"] = json!("formula");
    book["sheets"][0]["columns"][4]["formula"] =
        json!(r#"= IF(品目="便箋",9007199254740993.25,IF(品目="りんご",false,1/0))"#);
    check(
        &mut book,
        &[
            (
                r#"LOOKUP("便箋",明細,"金額")"#,
                serde_json::from_str("9007199254740993.25").unwrap(),
            ),
            (r#"LOOKUP("りんご",明細,金額)"#, json!(false)),
        ],
    );
    errors(
        &mut book,
        &[
            (r#"LOOKUP("封筒",明細,金額)"#, "div_by_zero"),
            (r#"LOOKUP("封筒",不存在,金額)"#, "unresolved_reference"),
            (r#"LOOKUP("封筒",請求書,金額)"#, "unresolved_reference"),
            (r#"LOOKUP("封筒",明細,不存在)"#, "unresolved_reference"),
            (r#"LOOKUP("封筒",明細)"#, "invalid_formula"),
            (r#"LOOKUP("封筒",明細,品目,数量)"#, "invalid_formula"),
            ("LOOKUP(1/0,明細,金額)", "div_by_zero"),
        ],
    );
    book["sheets"][0]["columns"]
        .as_array_mut()
        .unwrap()
        .swap(0, 4);
    book["sheets"][0]["columns"][0]["formula"] = json!("= 1/0");
    errors(&mut book, &[("LOOKUP(1,明細,数量)", "div_by_zero")]);
}

#[test]
fn lookup_reports_an_unresolved_reference_when_no_row_matches() {
    let mut book = model();
    let missing = [(r#"LOOKUP("はがき",明細,単価)"#, "unresolved_reference")];
    errors(&mut book, &missing);
    book["sheets"][0]["rows"] = json!([]);
    errors(&mut book, &missing);
}

#[test]
fn lookup_returns_the_first_equal_key_in_stored_row_order() {
    let mut book = model();
    set_table_value(&mut book, 3, 0, json!("りんご"));
    let lookup = r#"LOOKUP("りんご",明細,単価)"#;
    check(&mut book, &[(lookup, json!(100))]);
    book["sheets"][0]["rows"].as_array_mut().unwrap().swap(2, 3);
    check(&mut book, &[(lookup, json!(95))]);
}

#[test]
fn lookup_compares_numeric_keys_exactly_in_the_first_column() {
    let mut book = model();
    set_table_value(&mut book, 0, 1, json!(9007199254740992_i64));
    set_table_value(&mut book, 1, 1, json!(9007199254740993_i64));
    set_table_value(&mut book, 3, 1, json!(-1));
    book["sheets"][0]["columns"]
        .as_array_mut()
        .unwrap()
        .swap(0, 1);
    check(
        &mut book,
        &[
            ("LOOKUP(9007199254740992+1,明細,品目)", json!("便箋")),
            ("LOOKUP(-1,明細,品目)", json!("お茶")),
        ],
    );
}

#[test]
fn table_only_evaluation_resolves_local_columns_and_lookup_table_names() {
    let mut source = model();
    source["sheets"][0]["columns"][4]["formula"] = json!("= LOOKUP(品目,明細,単価) + COUNT(数量)");
    let Document::Sheet(book) = load(&serde_json::to_vec(&source).unwrap()).unwrap() else {
        panic!()
    };
    let Sheet::Table(table) = &book.sheets[0] else {
        panic!()
    };
    let rows = computed_rows(table).unwrap();
    let id = table.columns[4].id.to_string();
    assert_eq!(
        rows.iter().map(|row| &row.cells[&id]).collect::<Vec<_>>(),
        [&json!(113), &json!(113), &json!(104), &json!(99)]
    );
}

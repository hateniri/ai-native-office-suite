use super::{calculate, model, set_cell};
use office_core::{Document, SaveMode, Sheet, load, operations::Evaluator, save};
use serde_json::{Value, json};

#[path = "column_functions.rs"]
mod column_functions;
#[path = "text_format.rs"]
mod text_format;

fn eval(book: &mut Value, expr: &str) -> Result<Value, office_core::operations::Problem> {
    set_cell(book, "B13", json!(format!("= {expr}")));
    calculate(book, "B13")
}

fn check(book: &mut Value, cases: &[(&str, Value)]) {
    for (expr, expected) in cases {
        assert_eq!(eval(book, expr).unwrap(), *expected, "{expr}");
    }
}

fn errors(book: &mut Value, cases: &[(&str, &str)]) {
    for (expr, kind) in cases {
        let problem = eval(book, expr).unwrap_err();
        assert_eq!(
            (problem.code, problem.kind),
            ("formula_error", Some(*kind)),
            "{expr}"
        );
        assert!(problem.location.contains("/cells/"), "{expr}: {problem:?}");
    }
}

#[test]
fn iferror_preserves_success_and_only_evaluates_the_selected_fallback() {
    let mut book = model();
    check(
        &mut book,
        &[
            ("IFERROR(1 / 0, 7)", json!(7)),
            ("IFERROR(不存在.A1, -2)", json!(-2)),
            ("IFERROR(IFERROR(1/0,1/0),3)", json!(3)),
            ("IFERROR(0, 未実装())", json!(0)),
            ("IFERROR(false, 1/0)", json!(false)),
            (r#"IFERROR("",1/0)"#, json!("")),
            (r#"IFERROR("a,(\"b)", 1/0)"#, json!("a,(\"b)")),
            ("IFERROR(C1, 1/0)", Value::Null),
            ("IFERROR(1/3, 99) * 3", json!(1)),
        ],
    );
    errors(
        &mut book,
        &[
            ("IFERROR(1/0, 1/0)", "div_by_zero"),
            ("IFERROR(1,)", "invalid_formula"),
            ("IFERROR(1,2,3)", "invalid_formula"),
        ],
    );
}

#[test]
fn iferror_recovers_from_syntax_errors_in_its_first_argument() {
    let mut book = model();
    errors(
        &mut book,
        &[("1+", "invalid_formula"), ("IFERROR(1)", "invalid_formula")],
    );
    check(
        &mut book,
        &[("IFERROR(1+,0)", json!(0)), ("IFERROR(1,2+)", json!(1))],
    );
    errors(&mut book, &[("IFERROR(1+,2+)", "invalid_formula")]);
    assert_eq!(
        eval(&mut book, "IFERROR(PLUGIN_FUTURE(1),0)")
            .unwrap_err()
            .code,
        "unsupported"
    );
}

#[test]
fn and_requires_every_argument_to_be_boolean() {
    let mut book = model();
    check(
        &mut book,
        &[
            ("and(true)", json!(true)),
            ("AND(true,1=1,false)", json!(false)),
        ],
    );
    errors(
        &mut book,
        &[
            ("AND()", "invalid_formula"),
            ("AND(true,)", "invalid_formula"),
            ("AND(false,C1)", "type_mismatch"),
            ("AND(true,0)", "type_mismatch"),
            ("AND(false,1/0)", "div_by_zero"),
        ],
    );
}

#[test]
fn or_evaluates_later_arguments_even_after_true() {
    let mut book = model();
    check(
        &mut book,
        &[
            ("OR(false)", json!(false)),
            ("OR(false,1=2,true)", json!(true)),
        ],
    );
    errors(
        &mut book,
        &[
            ("OR()", "invalid_formula"),
            ("OR(true,C1)", "type_mismatch"),
            ("OR(true,-1)", "type_mismatch"),
            ("OR(true,1/0)", "div_by_zero"),
        ],
    );
}

#[test]
fn not_inverts_one_boolean() {
    let mut book = model();
    check(
        &mut book,
        &[("NOT(true)", json!(false)), ("NOT(1=2)", json!(true))],
    );
    errors(
        &mut book,
        &[
            ("NOT()", "invalid_formula"),
            ("NOT(false,true)", "invalid_formula"),
            ("NOT(C1)", "type_mismatch"),
            ("NOT(0)", "type_mismatch"),
            ("NOT(1/0)", "div_by_zero"),
        ],
    );
}

#[test]
fn concat_joins_display_text_and_empty_cells_in_order() {
    let mut book = model();
    set_cell(
        &mut book,
        "B6",
        json!([{"t":"text","text":"𠮷","marks":["bold"]}]),
    );
    check(
        &mut book,
        &[
            (r#"CONCAT("京都")"#, json!("京都")),
            ("CONCAT(C1)", json!("")),
            (r#"CONCAT(B6,C1,"","野",LEFT("家屋"))"#, json!("𠮷野家")),
        ],
    );
    errors(
        &mut book,
        &[
            ("CONCAT()", "invalid_formula"),
            (r#"CONCAT("円",-1)"#, "type_mismatch"),
            ("CONCAT(false)", "type_mismatch"),
            (r#"CONCAT("円",1/0)"#, "div_by_zero"),
        ],
    );
}

#[test]
fn date_requires_integer_parts_and_a_real_four_digit_calendar_date() {
    let mut book = model();
    check(
        &mut book,
        &[
            ("DATE(2024,2,28+1)", json!("2024-02-29")),
            ("DATE(2000,2,29)", json!("2000-02-29")),
            ("DATE(0,1,1)", json!("0000-01-01")),
            ("DATE(9999,12,31)", json!("9999-12-31")),
        ],
    );
    errors(
        &mut book,
        &[
            ("DATE(2024,1)", "invalid_formula"),
            ("DATE(2024,1,1,1)", "invalid_formula"),
            ("DATE(1900,2,29)", "invalid_date"),
            ("DATE(2024,4,31)", "invalid_date"),
            ("DATE(2024,0,1)", "invalid_date"),
            ("DATE(2024,13,1)", "invalid_date"),
            ("DATE(2024,1,0)", "invalid_date"),
            ("DATE(-1,1,1)", "invalid_date"),
            ("DATE(10000,1,1)", "invalid_date"),
            ("DATE(1e99,1,1)", "invalid_date"),
            ("DATE(2000.5,1,1)", "invalid_date"),
            ("DATE(2000,2.5,1)", "invalid_date"),
            ("DATE(2000,1,3/2)", "invalid_date"),
            ("DATE(2000,1,C1)", "type_mismatch"),
            (r#"DATE("2000",1,1)"#, "type_mismatch"),
            ("DATE(2000,1,1/0)", "div_by_zero"),
        ],
    );
}

#[test]
fn today_returns_the_local_calendar_day_and_accepts_no_arguments() {
    use chrono::{Datelike, Local, NaiveDate};

    let mut book = model();
    set_cell(&mut book, "B13", json!("= TODAY()"));
    let doc = load(&serde_json::to_vec(&book).unwrap()).unwrap();
    let Document::Sheet(sheet) = &doc else {
        panic!()
    };
    let Sheet::Layout(layout) = &sheet.sheets[1] else {
        panic!()
    };
    let cell = layout.cells.iter().find(|c| c.reference == "B13").unwrap();
    let saved = save(&doc, SaveMode::SingleText).unwrap();
    let before = Local::now().date_naive();
    let value = Evaluator::new(sheet).layout_cell(layout, cell).unwrap();
    let after = Local::now().date_naive();
    let text = value.as_str().unwrap();
    let day = NaiveDate::parse_from_str(text, "%Y-%m-%d").unwrap();
    assert_eq!(text.len(), 10);
    assert!(day == before || day == after);
    let date = format!("DATE({},{},{})", day.year(), day.month(), day.day());
    assert_eq!(eval(&mut book, &date).unwrap(), value);
    errors(
        &mut book,
        &[
            ("TODAY(1)", "invalid_formula"),
            ("TODAY(1/0)", "invalid_formula"),
        ],
    );
    assert_eq!(cell.value, "= TODAY()");
    assert_eq!(save(&doc, SaveMode::SingleText).unwrap(), saved);
}

#[test]
fn abs_preserves_exact_magnitudes_and_empty_cells() {
    let mut book = model();
    check(
        &mut book,
        &[
            (
                "ABS(-9007199254740993.25) = 9007199254740993.25",
                json!(true),
            ),
            ("ABS(0.25)", json!(0.25)),
            ("ABS(0)", json!(0)),
            ("ABS(C1)", Value::Null),
        ],
    );
    errors(
        &mut book,
        &[
            ("ABS(1/0)", "div_by_zero"),
            (r#"ABS("1")"#, "type_mismatch"),
        ],
    );
}

#[test]
fn int_floors_and_rounds_differ_on_negative_fractions() {
    let mut book = model();
    check(
        &mut book,
        &[
            ("INT(2.9)", json!(2)),
            ("INT(-1.5)", json!(-2)),
            ("INT(-2)", json!(-2)),
            ("INT(-1/3)", json!(-1)),
            ("INT(C1)", Value::Null),
            ("ROUNDDOWN(-1.5,0)", json!(-1)),
            ("ROUNDUP(-1.1,0)", json!(-2)),
            ("ROUND(2.5,0)", json!(3)),
            ("ROUND(-2.5,0)", json!(-3)),
        ],
    );
    errors(
        &mut book,
        &[("INT(1/0)", "div_by_zero"), ("INT(false)", "type_mismatch")],
    );
}

#[test]
fn left_counts_unicode_scalars_from_the_start() {
    let mut book = model();
    check(
        &mut book,
        &[
            (r#"LEFT("𠮷野家",2.8)"#, json!("𠮷野")),
            (r#"LEFT("𠮷野家")"#, json!("𠮷")),
            (r#"LEFT("東京",0)"#, json!("")),
            (r#"LEFT("東京",1e99)"#, json!("東京")),
            ("LEFT(C1)", json!("")),
        ],
    );
    errors(
        &mut book,
        &[
            (r#"LEFT("abc",-0.1)"#, "invalid_argument"),
            (r#"LEFT("a",1/0)"#, "div_by_zero"),
        ],
    );
}

#[test]
fn right_counts_unicode_scalars_from_the_end() {
    let mut book = model();
    check(
        &mut book,
        &[
            (r#"RIGHT("東京𠮷",2.8)"#, json!("京𠮷")),
            (r#"RIGHT("東京𠮷")"#, json!("𠮷")),
            (r#"RIGHT("〒",1e99)"#, json!("〒")),
            (r#"RIGHT("東京",0)"#, json!("")),
            ("RIGHT(C1,3)", json!("")),
        ],
    );
    errors(
        &mut book,
        &[
            (r#"RIGHT("abc",-1)"#, "invalid_argument"),
            ("RIGHT(1/0)", "div_by_zero"),
        ],
    );
}

#[test]
fn mid_uses_one_based_unicode_positions_and_clips_at_the_end() {
    let mut book = model();
    check(
        &mut book,
        &[
            (r#"MID("T𠮷あ12",2.9,2.9)"#, json!("𠮷あ")),
            (r#"MID("東京",2,100)"#, json!("京")),
            (r#"MID("東京",1e99,2)"#, json!("")),
            (r#"MID("東京",1,0)"#, json!("")),
            ("MID(C1,1,1)", json!("")),
        ],
    );
    errors(
        &mut book,
        &[
            (r#"MID("a",0,1)"#, "invalid_argument"),
            (r#"MID("a",1,-1)"#, "invalid_argument"),
            (r#"MID("a",1,1/0)"#, "div_by_zero"),
        ],
    );
}

#[test]
fn len_counts_unicode_scalars_and_empty_text() {
    let mut book = model();
    set_cell(
        &mut book,
        "B6",
        json!([{"t":"text","text":"𠮷野","marks":["bold"]}]),
    );
    check(
        &mut book,
        &[
            (r#"LEN("T𠮷👩‍💻")"#, json!(5)),
            (r#"LEN("")"#, json!(0)),
            ("LEN(C1)", json!(0)),
            (r#"LEN("-12")"#, json!(3)),
            ("LEN(B6)", json!(2)),
            ("LEFT(B6)", json!("𠮷")),
        ],
    );
    errors(
        &mut book,
        &[("LEN(1/0)", "div_by_zero"), ("LEN(-12)", "type_mismatch")],
    );
}

#[test]
fn eomonth_handles_leap_centuries_negative_offsets_and_invalid_dates() {
    let mut book = model();
    check(
        &mut book,
        &[
            ("EOMONTH(B5,1)", json!("2026-12-31")),
            (r#"EOMONTH("2024-03-31",-1.9)"#, json!("2024-02-29")),
            (r#"EOMONTH("2000-01-31",1.9)"#, json!("2000-02-29")),
            (r#"EOMONTH("1900-02-01",0)"#, json!("1900-02-28")),
            (r#"EOMONTH("2025-01-03",-1)"#, json!("2024-12-31")),
            (r#"EOMONTH("9999-12-01",0)"#, json!("9999-12-31")),
        ],
    );
    errors(
        &mut book,
        &[
            (r#"EOMONTH("2023-02-29",0)"#, "invalid_date"),
            (r#"EOMONTH("2024-2-1",0)"#, "invalid_date"),
            (r#"EOMONTH("9999-12-01",1)"#, "invalid_date"),
            (r#"EOMONTH("0000-01-01",-1)"#, "invalid_date"),
            (r#"EOMONTH("",0)"#, "invalid_date"),
            ("EOMONTH(C1,0)", "type_mismatch"),
            ("EOMONTH(B5,C1)", "type_mismatch"),
            ("EOMONTH(B5,1e99)", "invalid_date"),
            ("EOMONTH(B5,1/0)", "div_by_zero"),
        ],
    );
}

fn set_table_value(book: &mut Value, row: usize, column: usize, value: Value) {
    let id = book["sheets"][0]["columns"][column]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    book["sheets"][0]["rows"][row]["cells"][&id] = value;
}

#[test]
fn sumifs_sums_exactly_for_rows_meeting_every_condition() {
    let mut book = model();
    set_table_value(&mut book, 0, 2, json!(-109));
    set_table_value(&mut book, 3, 2, Value::Null);
    check(
        &mut book,
        &[
            (
                r#"SUMIFS(明細.金額,明細.税率区分,"10%",明細.単価,"<0")"#,
                json!(-109),
            ),
            (
                r#"SUMIFS(明細.金額,明細.単価,">=100",明細.数量,1,明細.品目,"<>りんご")"#,
                json!(109),
            ),
            (r#"SUMIFS(明細.金額,明細.品目,"お茶")"#, json!(0)),
            (r#"SUMIFS(明細.金額,明細.単価,">999")"#, json!(0)),
        ],
    );
    errors(
        &mut book,
        &[
            ("SUMIFS(明細.金額,明細.単価,1/0)", "div_by_zero"),
            ("SUMIFS(明細.品目,明細.単価,109)", "type_mismatch"),
            ("SUMIFS(明細.金額)", "invalid_formula"),
        ],
    );
}

#[test]
fn countifs_counts_matching_rows_and_skips_null_criteria_cells() {
    let mut book = model();
    set_table_value(&mut book, 0, 1, json!(-2));
    set_table_value(&mut book, 1, 1, Value::Null);
    check(
        &mut book,
        &[
            (r#"COUNTIFS(明細.税率区分,"10%",明細.数量,"<0")"#, json!(1)),
            (r#"COUNTIFS(明細.税率区分,"10%",明細.数量,">=0")"#, json!(0)),
            (r#"COUNTIFS(明細.数量,-2)"#, json!(1)),
            (r#"COUNTIFS(明細.品目,"お*")"#, json!(0)),
        ],
    );
    errors(
        &mut book,
        &[
            ("COUNTIFS(明細.数量,1/0)", "div_by_zero"),
            ("COUNTIFS(明細.品目,1)", "type_mismatch"),
            ("COUNTIFS(明細.数量,1,明細.単価)", "invalid_formula"),
        ],
    );
    book["sheets"][0]["rows"] = json!([]);
    check(
        &mut book,
        &[
            ("COUNTIFS(明細.数量,1)", json!(0)),
            ("SUMIFS(明細.金額,明細.数量,1)", json!(0)),
        ],
    );
}

#[test]
fn single_and_multiple_criteria_share_operators_and_exact_number_comparisons() {
    let mut book = model();
    set_table_value(&mut book, 0, 2, json!(9007199254740993_i64));
    set_table_value(&mut book, 1, 2, json!(9007199254740992_i64));
    for (criterion, count) in [
        ("=100", 1),
        ("<>100", 3),
        (">9.007199254740992e15", 1),
        ("<=95", 1),
        ("<100", 1),
        (">=100", 3),
    ] {
        for op in ["COUNTIF", "COUNTIFS"] {
            assert_eq!(
                eval(&mut book, &format!(r#"{op}(明細.単価,"{criterion}")"#)).unwrap(),
                count
            );
        }
    }
    check(
        &mut book,
        &[
            (
                r#"SUMIF(明細.単価,">9007199254740992",明細.金額)"#,
                json!(9007199254740993_i64),
            ),
            (
                r#"SUMIFS(明細.金額,明細.単価,">9007199254740992")"#,
                json!(9007199254740993_i64),
            ),
            (r#"COUNTIF(明細.品目,"=お茶")"#, json!(1)),
        ],
    );
    errors(
        &mut book,
        &[
            (r#"COUNTIF(明細.単価,"109")"#, "type_mismatch"),
            (r#"COUNTIFS(明細.単価,">=abc")"#, "type_mismatch"),
        ],
    );
}

#[test]
fn conditional_ranges_must_share_a_table_and_only_selected_amounts_are_read() {
    let mut book = model();
    book["sheets"].as_array_mut().unwrap().push(json!({
        "id":"01J9Z3K7Q8M2N4P6R8T0V2X701","kind":"table","name":"別表",
        "columns":[{"id":"01J9Z3K7Q8M2N4P6R8T0V2X702","name":"数量","type":"number"}],"rows":[]
    }));
    errors(
        &mut book,
        &[
            ("SUMIFS(明細.金額,別表.数量,1)", "range_mismatch"),
            ("COUNTIFS(明細.数量,1,別表.数量,1)", "range_mismatch"),
        ],
    );
    book["sheets"][0]["columns"][4]["formula"] = json!(r#"= IF(品目="お茶",1/0,単価)"#);
    check(
        &mut book,
        &[(r#"SUMIFS(明細.金額,明細.税率区分,"10%")"#, json!(218))],
    );
    errors(
        &mut book,
        &[
            (r#"SUMIFS(明細.金額,明細.品目,"お茶")"#, "div_by_zero"),
            (r#"COUNTIFS(明細.金額,">0")"#, "div_by_zero"),
        ],
    );
}

#[test]
fn unknown_functions_remain_unevaluated_across_iferror_and_file_roundtrips() {
    check_unevaluated_roundtrip(
        "= IFERROR(PLUGIN_FUTURE(1), 42)",
        "= IFERROR(PLUGIN_FUTURE(数量), 99)",
    );
}

#[test]
fn text_stays_unevaluated_and_retains_its_format_argument_on_save() {
    check_unevaluated_roundtrip(
        r#"= IFERROR(TEXT(109,"hh:mm"), 42)"#,
        r##"= TEXT(数量,"#,##0.0#")"##,
    );
}

fn check_unevaluated_roundtrip(formula: &str, column_formula: &str) {
    let mut source = model();
    set_cell(&mut source, "B13", json!(formula));
    source["sheets"][0]["columns"][4]["formula"] = json!(column_formula);
    let doc = load(&serde_json::to_vec(&source).unwrap()).unwrap();
    let canonical = save(&doc, SaveMode::SingleText).unwrap();
    let decoded = load(&canonical).unwrap();
    let Document::Sheet(book) = &decoded else {
        panic!()
    };
    let (Sheet::Table(table), Sheet::Layout(layout)) = (&book.sheets[0], &book.sheets[1]) else {
        panic!()
    };
    let mut evaluator = Evaluator::new(book);
    let cell = layout.cells.iter().find(|c| c.reference == "B13").unwrap();
    assert_eq!(
        evaluator.layout_cell(layout, cell).unwrap_err().code,
        "unsupported"
    );
    assert_eq!(
        evaluator
            .table_cell(table, &table.rows[0], &table.columns[4])
            .unwrap_err()
            .code,
        "unsupported"
    );
    assert_eq!(cell.value, formula);
    assert_eq!(table.columns[4].formula.as_deref(), Some(column_formula));
    assert_eq!(
        table.rows[0].cells[&table.columns[4].id.to_string()],
        Value::Null
    );
    assert_eq!(save(&decoded, SaveMode::SingleText).unwrap(), canonical);
}

#[test]
fn computed_table_rows_can_use_row_local_criteria_and_scalar_functions() {
    let mut source = model();
    source["sheets"][0]["columns"][4]["formula"] =
        json!("= IFERROR(SUMIFS(単価,品目,品目) + INT(-1.5),0)");
    let Document::Sheet(book) = load(&serde_json::to_vec(&source).unwrap()).unwrap() else {
        panic!()
    };
    let Sheet::Table(table) = &book.sheets[0] else {
        panic!()
    };
    let id = table.columns[4].id.to_string();
    let rows = office_core::operations::computed_rows(table).unwrap();
    for (row, expected) in rows.iter().zip([107, 107, 98, 93]) {
        assert_eq!(row.cells[&id], expected);
    }
    assert_eq!(rows.len(), 4);
    assert!(table.rows.iter().all(|row| row.cells[&id].is_null()));
}

#[test]
fn reading_neighbors_cannot_change_iferror_results_after_a_cycle() {
    let mut source = model();
    let cells = source["sheets"][1]["cells"].as_array_mut().unwrap();
    for (address, formula) in [
        ("C1", "= IFERROR(C2,10)"),
        ("C2", "= IFERROR(C1,20)"),
        ("C3", "= C3"),
        ("C4", "= IFERROR(C3,42)"),
    ] {
        cells.push(json!({"ref":address, "value":formula}));
    }
    assert_eq!(
        calculate(&source, "C3").unwrap_err().kind,
        Some("circular_reference")
    );
    assert_eq!(calculate(&source, "C4").unwrap(), 42);
    let Document::Sheet(book) = load(&serde_json::to_vec(&source).unwrap()).unwrap() else {
        panic!()
    };
    let Sheet::Layout(layout) = &book.sheets[1] else {
        panic!()
    };
    for order in [["C1", "C2"], ["C2", "C1"]] {
        let mut shared = Evaluator::new(&book);
        for address in order {
            let cell = layout
                .cells
                .iter()
                .find(|c| c.reference == address)
                .unwrap();
            let alone = Evaluator::new(&book)
                .layout_cell(layout, cell)
                .map_err(|e| (e.code, e.kind));
            let together = shared
                .layout_cell(layout, cell)
                .map_err(|e| (e.code, e.kind));
            assert_eq!(together, alone, "{address}");
        }
    }
}

#[test]
fn layout_rectangles_include_the_edges_and_evaluate_sparse_cells_and_formulas() {
    let mut book = model();
    set_cell(&mut book, "B10", json!(1));
    set_cell(&mut book, "B11", json!("= B10 + 2"));
    set_cell(&mut book, "B12", json!(0.5));
    book["named_ranges"].as_array_mut().unwrap().push(json!({
        "name":"試験範囲","target":{"sheet":"請求書","range":"B10:C12"}
    }));
    check(
        &mut book,
        &[
            ("SUM(B10:B12)", json!(4.5)),
            ("SUM(請求書.B10:C12)", json!(4.5)),
            ("AVERAGE(試験範囲)", json!(1.5)),
            ("COUNT(B10:C12)", json!(3)),
            ("MIN(B10:C12)", json!(0.5)),
            ("MAX(B10:C12)", json!(3)),
            ("SUM(C10:C12)", json!(0)),
            ("COUNTA(C10:C12)", json!(0)),
        ],
    );
    errors(
        &mut book,
        &[
            ("SUM(B10:B13)", "circular_reference"),
            ("SUM(B12:B10)", "unresolved_reference"),
            ("SUM(B10:B9999999)", "unresolved_reference"),
        ],
    );
}

#[test]
fn ordered_and_unequal_expressions_preserve_precision_and_equality_semantics() {
    let mut book = model();
    check(
        &mut book,
        &[
            ("0.1+0.2>=0.3", json!(true)),
            ("9007199254740993>9007199254740992", json!(true)),
            ("3<=2", json!(false)),
            ("-2 < -1", json!(true)),
            ("2<>2.0", json!(false)),
            ("IF(3>2,7,1/0)", json!(7)),
            (r#""あ"<"い""#, json!(true)),
            (r#"1<>"1""#, json!(true)),
            ("true<>false", json!(true)),
        ],
    );
    errors(
        &mut book,
        &[(r#"1>"1""#, "type_mismatch"), ("C1<=2", "type_mismatch")],
    );
}

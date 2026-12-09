use super::{check, check_unevaluated_roundtrip, errors, eval, model, set_cell};
use serde_json::json;

#[test]
fn formats_numbers_with_exact_rounding_grouping_yen_and_percent() {
    let mut book = model();
    check(
        &mut book,
        &[
            (r##"TEXT(1234.5,"#,##0")"##, json!("1,235")),
            (r##"TEXT(1234.56,"#,##0.00")"##, json!("1,234.56")),
            (r#"TEXT(0.125,"0%")"#, json!("13%")),
            (r#"TEXT(1500,"¥#,##0")"#, json!("¥1,500")),
            (r#"TEXT(-2.5,"0")"#, json!("-3")),
            (r#"text(7,"0.000")"#, json!("7.000")),
            (r#"TEXT(-9.99995,"¥#,##0.00%")"#, json!("-¥1,000.00%")),
            (r#"TEXT(-0.004,"¥0.00")"#, json!("-¥0.00")),
            (r#"TEXT(0,"0.00%")"#, json!("0.00%")),
            (
                r##"TEXT(9007199254740993.125,"#,##0.00")"##,
                json!("9,007,199,254,740,993.13"),
            ),
        ],
    );
}

#[test]
fn formatting_a_reference_rounds_only_the_result_string() {
    let mut book = model();
    set_cell(&mut book, "B8", json!("= 1 / 3"));
    set_cell(&mut book, "B6", json!("0.00"));
    check(
        &mut book,
        &[(r#"AND(TEXT(B8,B6)="0.33",B8*3=1)"#, json!(true))],
    );
    let places = 4097;
    let expr = format!(r#"TEXT(2/3,"0.{}")"#, "0".repeat(places));
    assert_eq!(
        eval(&mut book, &expr).unwrap(),
        format!("0.{}7", "6".repeat(places - 1))
    );
}

#[test]
fn formats_calendar_dates_with_all_four_patterns() {
    let mut book = model();
    check(
        &mut book,
        &[
            (r#"TEXT("2026-01-05","yyyy/mm/dd")"#, json!("2026/01/05")),
            (r#"TEXT(DATE(2026,1,5),"yyyy-mm-dd")"#, json!("2026-01-05")),
            (
                r#"TEXT("2026-01-05","yyyy年m月d日")"#,
                json!("2026年1月5日"),
            ),
            (
                r#"TEXT("2026-01-05","yyyy年mm月dd日")"#,
                json!("2026年01月05日"),
            ),
            (r#"TEXT(DATE(7,1,5),"yyyy年m月d日")"#, json!("0007年1月5日")),
            (
                r#"TEXT(EOMONTH("2000-01-31",1),"yyyy/mm/dd")"#,
                json!("2000/02/29"),
            ),
            (r#"TEXT(TODAY(),"yyyy-mm-dd")=TODAY()"#, json!(true)),
        ],
    );
}

#[test]
fn unsupported_formats_and_crossed_types_survive_iferror_and_resaving() {
    for pattern in [
        "",
        "0.00E+00",
        "00",
        "0.",
        "0.０",
        "0 %",
        "￥0",
        "0%%",
        "#,##0.0#",
        "YYYY-MM-DD",
    ] {
        check_unevaluated_roundtrip(
            &format!(r#"= IFERROR(TEXT(109,"{pattern}"), 42)"#),
            &format!(r#"= TEXT(数量,"{pattern}")"#),
        );
    }
    check_unevaluated_roundtrip(
        r#"= IFERROR(TEXT("2026-01-05","0"), 42)"#,
        r#"= IFERROR(TEXT(数量,"yyyy/mm/dd"), 99)"#,
    );
}

#[test]
fn distinguishes_wrong_types_and_dates_and_propagates_argument_errors() {
    let mut book = model();
    for pattern in ["0", "yyyy/mm/dd"] {
        for value in [r#""123""#, r#""""#, r#""2026-1-05""#, "false", "C1"] {
            errors(
                &mut book,
                &[(&format!(r#"TEXT({value},"{pattern}")"#), "type_mismatch")],
            );
        }
        errors(
            &mut book,
            &[(
                &format!(r#"TEXT("2026-02-30","{pattern}")"#),
                "invalid_date",
            )],
        );
    }
    errors(
        &mut book,
        &[
            ("TEXT(1,0)", "type_mismatch"),
            ("TEXT(1,true)", "type_mismatch"),
            ("TEXT(1,C1)", "type_mismatch"),
            ("TEXT()", "invalid_formula"),
            ("TEXT(1)", "invalid_formula"),
            ("TEXT(1,)", "invalid_formula"),
            (r#"TEXT(1,"0",3)"#, "invalid_formula"),
            (r#"TEXT(1/0,"0")"#, "div_by_zero"),
            ("TEXT(1,1/0)", "div_by_zero"),
            ("TEXT(1,不存在.A1)", "unresolved_reference"),
            (r#"TEXT("1900-02-29","yyyy-mm-dd")"#, "invalid_date"),
        ],
    );
}

use super::*;
use serde_json::json;

fn table(expr: &str, helper: &str) -> TableSheet {
    let id = |n: u32| format!("{n:026}");
    serde_json::from_value(json!({
        "id":id(1), "kind":"table", "name":"明細",
        "columns":[
            {"id":id(2),"name":"額","type":"number"},
            {"id":id(3),"name":"結果","type":"number","formula":expr},
            {"id":id(4),"name":"補助","type":"number","formula":helper}
        ],
        "rows":[
            {"id":id(5),"cells":{(id(2)):2}},
            {"id":id(6),"cells":{(id(2)):6}}
        ]
    }))
    .unwrap()
}

#[test]
fn cache_separates_tables_columns_and_functions_and_reuses_computed_totals() {
    let first = table(
        "= SUM(額)+AVERAGE(額)+MIN(額)+MAX(額)+COUNTA(額)+SUM(明細.補助)",
        "= 額*2",
    );
    let mut second = first.clone();
    second.id = "00000000000000000000000007".parse().unwrap();
    second.rows.truncate(1);
    let mut shared = Evaluator::with_book(None);
    for (t, expected, size) in [(&first, 38, 6), (&second, 13, 12)] {
        for r in &t.rows {
            let value = shared.table_cell(t, r, &t.columns[1]).unwrap();
            assert_eq!(value, expected);
            assert_eq!(
                value,
                Evaluator::with_book(None)
                    .table_cell(t, r, &t.columns[1])
                    .unwrap()
            );
            assert_eq!(shared.column_totals.len(), size);
            // Force another root evaluation without the per-cell cache. A hit
            // for SUM(補助) must not evaluate those computed cells again.
            shared.cache.clear();
            assert_eq!(shared.table_cell(t, r, &t.columns[1]).unwrap(), expected);
            assert_eq!(shared.cache.len(), 1);
        }
    }
    assert!(Evaluator::with_book(None).column_totals.is_empty());
}

#[test]
fn an_iferror_cycle_inside_a_column_cannot_poison_another_root() {
    let mut t = table("= IFERROR(SUM(補助),10)", "= IFERROR(結果,20)");
    t.rows.truncate(1);
    for order in [[1, 2], [2, 1]] {
        let mut shared = Evaluator::with_book(None);
        for i in order {
            let cell = &t.columns[i];
            let alone = Evaluator::with_book(None)
                .table_cell(&t, &t.rows[0], cell)
                .unwrap();
            assert_eq!(alone, if i == 1 { 20 } else { 10 });
            assert_eq!(shared.table_cell(&t, &t.rows[0], cell).unwrap(), alone);
            assert!(shared.column_totals.is_empty());
        }
    }
}

#[test]
fn failed_aggregates_count_and_layout_ranges_are_not_cached() {
    for (formula, helper, kind) in [
        ("= SUM(補助)", "= 1/0", "div_by_zero"),
        ("= SUM(結果)", "= 1", "circular_reference"),
        ("= AVERAGE(額)", "= 1", "div_by_zero"),
    ] {
        let mut t = table(formula, helper);
        for row in &mut t.rows {
            row.cells.clear();
        }
        let mut eval = Evaluator::with_book(None);
        for row in &t.rows {
            assert_eq!(
                eval.table_cell(&t, row, &t.columns[1]).unwrap_err().kind,
                Some(kind)
            );
            assert!(eval.column_totals.is_empty());
        }
    }
    let t = table("= COUNT(額)", "= 1");
    let layout: LayoutSheet = serde_json::from_value(json!({
        "id":"00000000000000000000000008","kind":"layout","name":"配置",
        "grid":{"columns":1,"rows":2},
        "cells":[{"ref":"A1","value":7},{"ref":"A2","value":"= SUM(A1:A1)"}]
    }))
    .unwrap();
    let mut eval = Evaluator::with_book(None);
    assert_eq!(eval.table_cell(&t, &t.rows[0], &t.columns[1]).unwrap(), 2);
    assert_eq!(eval.layout_cell(&layout, &layout.cells[1]).unwrap(), 7);
    assert!(eval.column_totals.is_empty());
}

#[test]
fn date_dependent_totals_follow_the_current_evaluation_date() {
    let t = table("= SUM(補助)", r#"= IF(TODAY()="2000-02-29",1,2)"#);
    let mut eval = Evaluator::with_book(None);
    eval.local_date = || NaiveDate::from_ymd_opt(2000, 2, 29).unwrap();
    assert_eq!(eval.table_cell(&t, &t.rows[0], &t.columns[1]).unwrap(), 2);
    eval.local_date = || NaiveDate::from_ymd_opt(2000, 3, 1).unwrap();
    assert_eq!(eval.table_cell(&t, &t.rows[1], &t.columns[1]).unwrap(), 4);
    assert!(eval.column_totals.is_empty());
}

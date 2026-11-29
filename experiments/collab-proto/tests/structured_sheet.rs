use collab_proto::{Id, block_id, integration::SheetTrial};
use office_core::{
    Column, Document, SaveMode, Sheet, SheetFile, TableSheet, load, operations::Evaluator, save,
    snapshot::digest, validate,
};
use serde_json::{Value, json};

const INVOICE: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/fixtures/invoice.jsheet"
));
fn book(bytes: &[u8]) -> SheetFile {
    let Document::Sheet(b) = load(bytes).unwrap() else {
        unreachable!()
    };
    b
}
fn table(b: &SheetFile) -> &TableSheet {
    let Sheet::Table(t) = &b.sheets[0] else {
        unreachable!()
    };
    t
}
fn layout(b: &SheetFile) -> &office_core::LayoutSheet {
    let Sheet::Layout(l) = &b.sheets[1] else {
        unreachable!()
    };
    l
}
fn peers(src: &[u8]) -> [SheetTrial; 3] {
    let state = SheetTrial::import(src, table(&book(src)).id).unwrap();
    [1, 25, 50].map(|a| SheetTrial::join(a, &state).unwrap())
}
fn col(id: Id, name: &str) -> Column {
    serde_json::from_value(json!({"id":id,"name":name,"type":"number","x-fixture":{"unit":"点"}}))
        .unwrap()
}
fn exchange(p: &mut [SheetTrial; 3], frames: &[Vec<u8>]) {
    for (n, s) in p.iter_mut().enumerate() {
        for i in 0..frames.len() {
            let f = &frames[(i + n) % frames.len()];
            s.receive(f).unwrap();
            s.receive(f).unwrap();
        }
    }
}
fn agree(p: &[SheetTrial; 3]) -> Vec<u8> {
    let b = p[0].snapshot().unwrap();
    for s in p {
        assert_eq!(s.snapshot().unwrap(), b);
    }
    let d = load(&b).unwrap();
    assert!(validate(&d).is_empty(), "{:?}", validate(&d));
    assert_eq!(save(&d, SaveMode::SingleText).unwrap(), b);
    b
}
fn results(b: &SheetFile) -> Vec<Value> {
    let t = table(b);
    let c = t.columns.iter().find(|c| c.name == "金額").unwrap();
    let l = layout(b);
    let mut e = Evaluator::new(b);
    let mut out: Vec<_> = t
        .rows
        .iter()
        .map(|r| e.table_cell(t, r, c).unwrap())
        .collect();
    out.push(
        e.layout_cell(l, l.cells.iter().find(|c| c.reference == "A3").unwrap())
            .unwrap(),
    );
    out
}

#[test]
fn adding_moving_and_deleting_columns_preserves_other_sheets_and_extension_data() {
    let mut src: Value = serde_json::from_slice(INVOICE).unwrap();
    src["meta"]["x-attributes"] = json!({"unit":["円",null]});
    src["sheets"][0]["rows"][0]["x-origin"] = json!("検証");
    let src = serde_json::to_vec(&src).unwrap();
    let original = book(&src);
    let t = table(&original);
    let (new, second) = (block_id(1, 123), block_id(25, 123));
    let mut p = peers(&src);
    assert_eq!(
        agree(&p),
        save(&Document::Sheet(original.clone()), SaveMode::SingleText).unwrap()
    );
    let a = p[0]
        .add_column(col(new, "余白"), Some(t.columns[1].id))
        .unwrap();
    let b = p[1].add_column(col(second, "追加"), None).unwrap();
    let c = p[2].set(t.rows[0].id, t.columns[1].id, json!(4)).unwrap();
    exchange(&mut p, &[a, b, c]);
    let d = book(&agree(&p));
    assert_eq!(
        table(&d)
            .columns
            .iter()
            .map(|c| c.name.as_str())
            .collect::<Vec<_>>(),
        ["追加", "品目", "数量", "余白", "単価", "税率区分", "金額"]
    );
    assert!(
        table(&d)
            .rows
            .iter()
            .all(|r| r.cells[&new.to_string()].is_null())
    );
    let frames = vec![
        p[0].move_column(new, None).unwrap(),
        p[1].delete_column(second).unwrap(),
        p[2].set(t.rows[1].id, new, json!(27)).unwrap(),
    ];
    exchange(&mut p, &frames);
    let bytes = agree(&p);
    let result = book(&bytes);
    let changed = table(&result);
    assert_eq!(changed.columns[0], col(new, "余白"));
    assert!(
        changed
            .rows
            .iter()
            .all(|r| !r.cells.contains_key(&second.to_string()))
    );
    assert_eq!(changed.rows[1].cells[&new.to_string()], 27);
    assert_eq!(changed.rows[0].extra, t.rows[0].extra);
    assert_eq!(result.sheets[1..], original.sheets[1..]);
    assert_eq!(result.named_ranges, original.named_ranges);
    assert_eq!(result.meta, original.meta);
    assert_eq!(
        results(&result),
        vec![json!(480000), json!(18400), json!(498400)]
    );
    let before = p[0].state_vector();
    assert!(p[0].add_column(col(second, "再使用"), None).is_err());
    assert!(
        p[0].add_column(col(layout(&original).id, "レイアウトと重複"), None)
            .is_err()
    );
    assert_eq!(before, p[0].state_vector());
    println!("columns snapshot={} sha={}", bytes.len(), digest(&bytes));
}

#[test]
fn column_delete_vs_value_retains_typed_cells_until_a_causal_redelete() {
    let b = book(INVOICE);
    let t = table(&b);
    let (col, row) = (t.columns[0].id, t.rows[0].id);
    let mut p = peers(INVOICE);
    let deleted = p[0].delete_column(col).unwrap();
    let value = p[2].set(row, col, json!("再計測")).unwrap();
    let unrelated = p[1].set(t.rows[1].id, t.columns[1].id, json!(5)).unwrap();
    exchange(&mut p, &[value.clone(), deleted, unrelated]);
    let saved = book(&agree(&p));
    assert_eq!(table(&saved).rows[0].cells[&col.to_string()], "再計測");
    assert_eq!(p[0].cell(row, col).unwrap().history.len(), 2);
    assert!(
        p[0].notifications()
            .iter()
            .any(|n| n.block == col && n.recipient == 1)
    );
    let again = p[1].delete_column(col).unwrap();
    exchange(&mut p, &[again, value]);
    let saved = book(&agree(&p));
    assert!(table(&saved).columns.iter().all(|c| c.id != col));
    assert!(
        table(&saved)
            .rows
            .iter()
            .all(|r| !r.cells.contains_key(&col.to_string()))
    );
    assert_eq!(table(&saved).rows[1].cells[&t.columns[1].id.to_string()], 5);
}

#[test]
fn table_and_layout_formula_versions_survive_reload_and_recalculate_from_inputs() {
    let b = book(INVOICE);
    let t = table(&b);
    let (id, qty, row) = (t.columns[4].id, t.columns[1].id, t.rows[0].id);
    let l = layout(&b).id;
    let mut p = peers(INVOICE);
    let a = p[0].set_formula(id, "= 単価 * 数量 + 1").unwrap();
    let b = p[1].set_formula(id, "= 数量 * 単価 + 100").unwrap();
    let c = p[2].set(row, qty, json!(5)).unwrap();
    let d = p[2]
        .set_layout_formula(l, "a3", "= SUM(明細.金額) + 7")
        .unwrap();
    let frames = vec![a, b, c, d];
    let issued: usize = frames.iter().map(Vec::len).sum();
    exchange(&mut p, &frames);
    let bytes = agree(&p);
    let current = book(&bytes);
    let table = table(&current);
    assert_eq!(
        table.columns[4].formula.as_deref(),
        Some("= 数量 * 単価 + 100")
    );
    assert!(
        table
            .rows
            .iter()
            .all(|r| r.cells[&id.to_string()].is_null())
    );
    assert_eq!(layout(&current).cells[1].value, "= SUM(明細.金額) + 7");
    assert_eq!(
        results(&current),
        vec![json!(600100), json!(18500), json!(618607)]
    );
    let mut restored = SheetTrial::join(1, &p[0].state()).unwrap();
    assert_eq!(restored.formula_history(id).unwrap().history.len(), 3);
    assert_eq!(
        restored
            .layout_formula_history(l, "A3")
            .unwrap()
            .history
            .len(),
        2
    );
    let before = restored.state_vector();
    assert!(restored.set(row, id, json!(3)).is_err());
    assert!(restored.set_formula(id, "123").is_err());
    assert!(restored.set_layout_formula(l, "A3", "123").is_err());
    assert!(restored.set(row, qty, json!("五")).is_err());
    assert_eq!(before, restored.state_vector());
    assert_eq!(bytes, restored.snapshot().unwrap());
    println!(
        "formulas snapshot={} frames={} sha={}",
        bytes.len(),
        issued,
        digest(&bytes)
    );
}

#[test]
fn a_new_formula_dependency_survives_simultaneous_input_column_deletion() {
    let b = book(INVOICE);
    let t = table(&b);
    let id = block_id(25, 4);
    let amount = t.columns[4].id;
    let mut p = peers(INVOICE);
    let frames = [
        p[1].add_column(col(id, "加算"), None).unwrap(),
        p[1].set(t.rows[0].id, id, json!(10)).unwrap(),
        p[1].set(t.rows[1].id, id, json!(20)).unwrap(),
    ];
    exchange(&mut p, &frames);
    let a = p[0].delete_column(id).unwrap();
    let f = p[2].set_formula(amount, "= 数量 * 単価 + 加算").unwrap();
    exchange(&mut p, &[a, f]);
    let saved = book(&agree(&p));
    assert_eq!(
        results(&saved),
        vec![json!(360010), json!(18420), json!(378430)]
    );
    assert!(p[0].delete_column(id).is_err());
    assert!(p[0].delete_column(amount).is_err());
    let new = p[1].set_formula(amount, "= 数量 * 単価").unwrap();
    exchange(&mut p, &[new]);
    let change = p[0].delete_column(id).unwrap();
    exchange(&mut p, &[change]);
    assert!(p[0].set_formula(amount, "= 加算 + 1").is_err());
    assert_eq!(
        results(&book(&agree(&p))),
        vec![json!(360000), json!(18400), json!(378400)]
    );
}

#[test]
fn layout_formula_dependency_and_lower_actor_causal_overwrite() {
    let initial = book(INVOICE);
    let l = layout(&initial).id;
    let t = table(&initial);
    let id = block_id(25, 5);
    let mut p = peers(INVOICE);
    let f = p[0].add_column(col(id, "調整"), None).unwrap();
    exchange(&mut p, &[f]);
    let f = p[0].set(t.rows[1].id, id, json!(9)).unwrap();
    exchange(&mut p, &[f]);
    let del = p[1].delete_column(id).unwrap();
    let f = p[2]
        .set_layout_formula(l, "A3", "= SUM(明細.調整)")
        .unwrap();
    exchange(&mut p, &[del, f.clone()]);
    assert_eq!(results(&book(&agree(&p)))[2], 9);
    assert!(p[0].delete_column(id).is_err());
    let new = p[0]
        .set_layout_formula(l, "A3", "= SUM(明細.金額) + 2")
        .unwrap();
    exchange(&mut p, &[new, f]);
    assert_eq!(results(&book(&agree(&p)))[2], 378402);
    assert_eq!(
        p[1].layout_formula_history(l, "A3").unwrap().history.len(),
        3
    );
}

#[test]
fn a_quote_in_a_column_name_cannot_hide_a_concurrent_formula_dependency() {
    let initial = book(INVOICE);
    let t = table(&initial);
    let (id, amount) = (block_id(25, 6), t.columns[4].id);
    let mut p = peers(INVOICE);
    let frames = [
        p[0].add_column(col(id, "内\"税"), None).unwrap(),
        p[0].set(t.rows[0].id, id, json!(3)).unwrap(),
    ];
    exchange(&mut p, &frames);
    let f = p[1].set_formula(amount, "=内\"税 + 数量").unwrap();
    let del = p[2].delete_column(id).unwrap();
    exchange(&mut p, &[f, del]);
    let saved = book(&agree(&p));
    assert_eq!(results(&saved)[0], 6);
    let f = p[0]
        .set_formula(amount, r#"= IF(数量=3, "品目", "別")"#)
        .unwrap();
    exchange(&mut p, &[f]);
    let del = p[2].delete_column(t.columns[0].id).unwrap();
    exchange(&mut p, &[del]);
    let saved = book(&agree(&p));
    let t = table(&saved);
    let c = t.columns.iter().find(|c| c.id == amount).unwrap();
    assert_eq!(
        Evaluator::new(&saved).table_cell(t, &t.rows[0], c).unwrap(),
        "品目"
    );
}

#[test]
fn concurrent_same_name_columns_block_saving_until_one_is_removed() {
    let mut p = peers(INVOICE);
    let a = block_id(1, 3);
    let b = block_id(50, 3);
    let fa = p[0].add_column(col(a, "新列"), None).unwrap();
    let fb = p[2].add_column(col(b, "新列"), None).unwrap();
    exchange(&mut p, &[fa, fb]);
    for peer in &p {
        assert!(
            peer.snapshot()
                .unwrap_err()
                .to_string()
                .contains("same name")
        );
    }
    let remove = p[1].delete_column(a).unwrap();
    exchange(&mut p, &[remove]);
    let saved = book(&agree(&p));
    assert_eq!(
        table(&saved)
            .columns
            .iter()
            .filter(|c| c.name == "新列")
            .count(),
        1
    );
    assert_eq!(table(&saved).columns[0].id, b);
}

#[test]
fn formulas_keep_their_exact_column_id_when_two_columns_share_a_name() {
    let original = book(INVOICE);
    let layout = layout(&original).id;
    let mut p = peers(INVOICE);
    let a = block_id(1, 3);
    let b = block_id(50, 3);
    let fa = p[0].add_column(col(a, "追加"), None).unwrap();
    let fb = p[2].add_column(col(b, "追加"), None).unwrap();
    let set = p[0].set(table(&original).rows[0].id, a, json!(8)).unwrap();
    let formula = p[0]
        .set_layout_formula(layout, "A3", &format!("=SUM(明細.{a})"))
        .unwrap();
    exchange(&mut p, &[fa, fb, set, formula]);
    assert!(p[0].delete_column(a).is_err());
    let remove = p[1].delete_column(b).unwrap();
    exchange(&mut p, &[remove]);
    assert_eq!(results(&book(&agree(&p)))[2], 8);
    let before = p[0].state_vector();
    assert!(
        p[0].set_layout_formula(layout, "A3", &format!("= SUM(明細.{b})"))
            .is_err()
    );
    assert_eq!(before, p[0].state_vector());
}

#[test]
fn ambiguous_import_keys_are_rejected_and_table_only_checkpoints_can_rejoin() {
    let full = book(INVOICE);
    let base = table(&full);
    let mut broken: Value = serde_json::from_slice(INVOICE).unwrap();
    broken["sheets"][0]["columns"][0]["id"] = json!(base.rows[0].id);
    assert!(SheetTrial::import(&serde_json::to_vec(&broken).unwrap(), base.id).is_err());
    let mut broken: Value = serde_json::from_slice(INVOICE).unwrap();
    broken["sheets"][1]["cells"][0]["ref"] = json!("a3");
    assert!(SheetTrial::import(&serde_json::to_vec(&broken).unwrap(), base.id).is_err());
    let mut peer = SheetTrial::peers(base, &[1]).unwrap().pop().unwrap();
    peer.set(base.rows[0].id, base.columns[1].id, json!(17))
        .unwrap();
    let reopened = SheetTrial::join(25, &peer.state()).unwrap();
    assert_eq!(reopened.table(), peer.table());
    assert!(reopened.snapshot().is_err());
}

#[test]
fn temporarily_cyclic_formulas_remain_strings_and_recalculate_after_repair() {
    let mut p = peers(INVOICE);
    let (f, g) = (block_id(1, 9), block_id(2, 9));
    let computed = |id, name| Column {
        formula: Some("= 1".into()),
        ..col(id, name)
    };
    let fs = [
        p[0].add_column(computed(f, "係数甲"), None).unwrap(),
        p[0].add_column(computed(g, "係数乙"), Some(f)).unwrap(),
    ];
    exchange(&mut p, &fs);
    let a = p[0].set_formula(f, "= 係数乙 + 1").unwrap();
    let b = p[2].set_formula(g, "= 係数甲 + 2").unwrap();
    exchange(&mut p, &[b, a]);
    let saved = book(&agree(&p));
    let t = table(&saved);
    let c = t.columns.iter().find(|c| c.id == f).unwrap();
    let err = Evaluator::new(&saved)
        .table_cell(t, &t.rows[0], c)
        .unwrap_err();
    assert_eq!(err.kind, Some("circular_reference"));
    assert!(t.rows[0].cells[&f.to_string()].is_null());
    let repair = p[1].set_formula(g, "= 5").unwrap();
    exchange(&mut p, &[repair]);
    let saved = book(&agree(&p));
    let t = table(&saved);
    assert_eq!(
        Evaluator::new(&saved)
            .table_cell(t, &t.rows[0], t.columns.iter().find(|c| c.id == f).unwrap())
            .unwrap(),
        6
    );
}

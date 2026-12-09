use crate::{
    registry::{MAX_PAGE, PAGE, TEXT_LIMIT, TOOLS, VERSION},
    workspace::{Workspace, read},
};
use office_core::{
    Block, Document, Inline, InlineKind, InlineValue, Sheet, markdown_body,
    operations::{self as ops, BlockRange, Problem, Result},
    snapshot::{Snapshot, digest},
};
use serde_json::{Value, json};
use std::cmp::Ordering;

pub fn capabilities() -> Value {
    json!({"ok":true,"formats":["jmd","jsheet","jslide"],"tool_version":VERSION,
        "tools":TOOLS.keys().collect::<Vec<_>>(),"transport":"stdio",
        "limits":{"default_limit":PAGE,"max_limit":MAX_PAGE,"max_batch":ops::MAX_BATCH,"max_doc_bytes":TEXT_LIMIT,"confirmation_seconds":office_core::snapshot::CONFIRMATION_SECONDS},
        "signing_levels":crate::signing::LEVELS,"workflow_graphs":["approval","finalize","signing","approval_to_signing"],
        "features":{"workflow":TOOLS.contains_key("workflow_start"),"signing":TOOLS.contains_key("signing_sign"),"forms":true,"sheet_evaluation":false,"table_row_arithmetic":true,"layout_computed_values":true}})
}
pub(super) fn page<T>(mut items: Vec<T>, args: &Value, context: &str) -> Result<(Vec<T>, Value)> {
    let mut query = args.clone();
    query.as_object_mut().unwrap().remove("cursor");
    query.as_object_mut().unwrap().remove("limit");
    let binding = digest(json!([context, query]).to_string().as_bytes());
    let offset = if let Some(token) = args["cursor"].as_str() {
        token
            .split_once(':')
            .filter(|(_, b)| *b == binding)
            .and_then(|(n, _)| n.parse::<usize>().ok())
            .filter(|&v| v <= items.len())
            .ok_or_else(|| {
                Problem::invalid(
                    "/cursor",
                    "カーソルの検索条件またはスナップショットが変わりました。",
                )
            })?
    } else {
        0
    };
    let end = (offset + args["limit"].as_u64().unwrap_or(PAGE as u64) as usize).min(items.len());
    let next = (end < items.len()).then(|| format!("{end}:{binding}"));
    Ok((items.drain(offset..end).collect(), json!(next)))
}
pub fn files(ws: &Workspace, args: &Value) -> Result<Value> {
    let dir = ws.path(args["path"].as_str().unwrap_or("."))?;
    let mut entries = vec![];
    for path in ws.files(&dir)? {
        if let Some(doc) = read(&path) {
            entries.push(json!({"document_id":doc.id(),"name":path.file_name().unwrap().to_string_lossy(),
                "path":path.strip_prefix(&ws.root).unwrap(),"format":doc.format().name(),"updated_at":doc.meta().updated_at}));
        }
    }
    let stamp = digest(json!(entries).to_string().as_bytes());
    let (entries, cursor) = page(entries, args, &format!("file_list:{stamp}"))?;
    Ok(json!({"ok":true,"entries":entries,"next_cursor":cursor}))
}

fn outline(blocks: &[Block], args: &Value, ctx: &str) -> Result<Value> {
    let mut all = vec![];
    let mut parents: Vec<(u64, Value)> = vec![];
    ops::walk_blocks(blocks, &mut |b| {
        if let Some(level) = ops::heading_level(b) {
            while parents.last().is_some_and(|(l, _)| *l >= level) {
                parents.pop();
            }
            let id = json!(b.id());
            all.push(json!({"id":id,"level":level,"title":ops::block_text(b),"parent_id":parents.last().map(|p|&p.1),"children":[]}));
            parents.push((level, id));
        }
    });
    let (heads, cursor) = page(all, args, ctx)?;
    // Assemble the page bottom-up so a heading has its actual nested children.
    let mut children = std::collections::HashMap::<String, Vec<Value>>::new();
    let ids: std::collections::HashSet<_> = heads
        .iter()
        .map(|h| h["id"].as_str().unwrap().to_owned())
        .collect();
    let mut roots = vec![];
    for mut h in heads.into_iter().rev() {
        let mut kids = children
            .remove(h["id"].as_str().unwrap())
            .unwrap_or_default();
        kids.reverse();
        h["children"] = Value::Array(kids);
        if let Some(p) = h["parent_id"].as_str().filter(|p| ids.contains(*p)) {
            children.entry(p.into()).or_default().push(h);
        } else {
            roots.push(h);
        }
    }
    roots.reverse();
    Ok(json!({"outline":roots,"next_cursor":cursor}))
}
fn get_doc(blocks: &[Block], args: &Value) -> Result<Value> {
    let range: BlockRange =
        serde_json::from_value(args.get("range").cloned().unwrap_or_else(|| json!({})))
            .map_err(|e| Problem::invalid("/range", e))?;
    let selected = ops::select_blocks(blocks, &range)?;
    let out = if args["format"] == "text" {
        json!({"text":markdown_body(selected)?})
    } else {
        json!({"blocks":selected})
    };
    if out.to_string().len() > TEXT_LIMIT {
        return Err(Problem::invalid(
            "/range",
            format!(
                "全文取得は {TEXT_LIMIT} バイトまでです。doc_get_outline で見出し ID を取得し、range で範囲を指定してください。"
            ),
        ));
    }
    Ok(out)
}
fn decimal(n: &serde_json::Number) -> (i8, num_bigint::BigInt, String) {
    let s = n.to_string();
    let raw = s.trim_start_matches('-');
    let (mantissa, exp) = raw.split_once(['e', 'E']).unwrap_or((raw, "0"));
    let (int, frac) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let digits = format!("{int}{frac}");
    let trimmed = digits.trim_start_matches('0');
    if trimmed.is_empty() {
        return (0, 0.into(), String::new());
    }
    let magnitude = exp.parse::<num_bigint::BigInt>().unwrap()
        + num_bigint::BigInt::from(trimmed.len())
        - num_bigint::BigInt::from(frac.len());
    (
        if s.starts_with('-') { -1 } else { 1 },
        magnitude,
        trimmed.trim_end_matches('0').into(),
    )
}
fn compare(a: &Value, b: &Value) -> Ordering {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => {
            let a = decimal(a);
            let b = decimal(b);
            let cmp = a.cmp(&b);
            if a.0 == -1 && b.0 == -1 {
                cmp.reverse()
            } else {
                cmp
            }
        }
        (Value::String(a), Value::String(b)) => a.cmp(b),
        (Value::Bool(a), Value::Bool(b)) => a.cmp(b),
        (Value::Null, Value::Null) => Ordering::Equal,
        (Value::Null, _) => Ordering::Less,
        (_, Value::Null) => Ordering::Greater,
        _ => a.to_string().cmp(&b.to_string()),
    }
}
fn table<'a>(
    book: &'a office_core::SheetFile,
    t: &'a office_core::TableSheet,
    args: &Value,
    ctx: &str,
) -> Result<Value> {
    let computed = (args["values"] == "computed")
        .then(|| ops::Evaluator::new(book).rows(t))
        .transpose()?;
    let mut rows = computed
        .as_deref()
        .unwrap_or(&t.rows)
        .iter()
        .collect::<Vec<_>>();
    if let Some(filter) = args["filter"].as_object() {
        let mut apply = |col: &str, expected: &Value| -> Result<()> {
            let key = ops::column(t, col)?.id.to_string();
            rows.retain(|r| {
                compare(r.cells.get(&key).unwrap_or(&Value::Null), expected) == Ordering::Equal
            });
            Ok(())
        };
        if let Some(col) = filter.get("column").and_then(Value::as_str)
            && filter.contains_key("equals")
        {
            if filter.len() != 2 {
                return Err(Problem::invalid(
                    "/filter",
                    "column と equals を指定してください。",
                ));
            }
            apply(col, &filter["equals"])?;
        } else {
            for (col, expected) in filter {
                apply(col, expected)?;
            }
        }
    }
    let mut keys = vec![];
    for sort in args["sort"].as_array().into_iter().flatten() {
        let key = sort["column"]
            .as_str()
            .ok_or_else(|| Problem::invalid("/sort", "column を指定してください。"))?;
        let desc = match sort
            .get("direction")
            .and_then(Value::as_str)
            .unwrap_or("asc")
        {
            "asc" => false,
            "desc" => true,
            _ => {
                return Err(Problem::invalid(
                    "/sort/direction",
                    "asc または desc を指定してください。",
                ));
            }
        };
        keys.push((ops::column(t, key)?.id.to_string(), desc));
    }
    if !keys.is_empty() {
        rows.sort_by(|a, b| {
            for (key, desc) in &keys {
                let cmp = compare(
                    a.cells.get(key).unwrap_or(&Value::Null),
                    b.cells.get(key).unwrap_or(&Value::Null),
                );
                if cmp != Ordering::Equal {
                    return if *desc { cmp.reverse() } else { cmp };
                }
            }
            Ordering::Equal
        });
    }
    let (rows, cursor) = page(rows, args, ctx)?;
    let mode = args["values"].as_str().unwrap_or("stored");
    Ok(json!({"columns":t.columns,"rows":rows,"next_cursor":cursor,"values":mode}))
}
fn range<'a>(
    book: &'a office_core::SheetFile,
    s: &'a office_core::LayoutSheet,
    args: &Value,
    ctx: &str,
) -> Result<Value> {
    let input = args["range"].as_str().unwrap();
    let (first, last) = input.split_once(':').unwrap_or((input, input));
    let (x, y) = ops::cell_address(first)?;
    let (xx, yy) = ops::cell_address(last)?;
    if x > xx
        || y > yy
        || xx > s.grid.columns
        || yy > s.grid.rows
        || u64::from(xx - x + 1) * u64::from(yy - y + 1) > ops::MAX_BATCH as u64
    {
        return Err(Problem::invalid(
            "/range",
            "グリッド内で1000セル以内の範囲を指定してください。",
        ));
    }
    let cells = s
        .cells
        .iter()
        .filter(|c| {
            ops::cell_address(&c.reference)
                .is_ok_and(|(a, b)| (x..=xx).contains(&a) && (y..=yy).contains(&b))
        })
        .collect();
    let (cells, cursor) = page(cells, args, ctx)?;
    let mode = args["values"].as_str().unwrap_or("stored");
    let mut eval = ops::Evaluator::new(book);
    let cells = cells
        .into_iter()
        .map(|cell| {
            let mut view = cell.clone();
            if mode == "computed" {
                view.value = eval.layout_cell(s, cell)?;
            }
            Ok(view)
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(json!({"range":input,"cells":cells,"values":mode,"next_cursor":cursor}))
}
fn has_reading(items: &[Inline], query: &str) -> bool {
    items.iter().any(|i| match &i.kind {
        InlineKind::Known(InlineValue::Ruby { ruby, .. }) => ruby.contains(query),
        InlineKind::Known(InlineValue::Link { content, .. }) => has_reading(content, query),
        _ => false,
    })
}
fn block_hits(
    blocks: &[Block],
    query: &str,
    slide: Option<office_core::Id>,
    hits: &mut Vec<Value>,
) {
    ops::walk_blocks(blocks, &mut |b| {
        if ops::block_text(b).contains(query)
            || matches!(b,Block::Known(k) if has_reading(&k.content,query))
        {
            hits.push(json!({"block_id":b.id(),"slide_id":slide}));
        }
    });
}
fn search(doc: &Document, args: &Value, ctx: &str) -> Result<Value> {
    let q = args["query"].as_str().unwrap();
    let mut hits = vec![];
    match doc {
        Document::Doc(d) => block_hits(&d.blocks, q, None, &mut hits),
        Document::Sheet(book) => {
            for sheet in &book.sheets {
                match sheet {
                    Sheet::Table(s) => {
                        for row in &s.rows {
                            for (col, val) in &row.cells {
                                if val
                                    .as_str()
                                    .map_or_else(|| val.to_string().contains(q), |s| s.contains(q))
                                {
                                    hits.push(
                                        json!({"sheet_id":s.id,"row_id":row.id,"column_id":col}),
                                    );
                                }
                            }
                        }
                    }
                    Sheet::Layout(s) => {
                        for cell in &s.cells {
                            if cell.value.as_str().map_or_else(
                                || cell.value.to_string().contains(q),
                                |s| s.contains(q),
                            ) {
                                hits.push(json!({"sheet_id":s.id,"ref":cell.reference}));
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        Document::Slides(d) => {
            for s in &d.slides {
                for (field, text) in [
                    ("title", s.title.as_deref().unwrap_or("")),
                    ("notes", &s.notes),
                ] {
                    if text.contains(q) {
                        hits.push(json!({"slide_id":s.id,"field":field}));
                    }
                }
                for group in &s.blocks {
                    block_hits(&group.items, q, Some(s.id), &mut hits);
                }
                block_hits(&s.notes_blocks, q, Some(s.id), &mut hits);
            }
        }
    }
    let (hits, cursor) = page(hits, args, ctx)?;
    Ok(json!({"hits":hits,"next_cursor":cursor}))
}
pub fn document(name: &str, s: &Snapshot, args: &Value) -> Result<Value> {
    let doc = &s.document;
    let ctx = format!("{name}:{}:{}:{}", doc.id(), s.revision, s.raw_hash);
    match (name, doc) {
        ("validate_form", _) if args["rule_set"] == "pack" => {
            let form = s
                .pack_form()
                .map_err(|e| Problem::invalid("/form", e))?
                .ok_or_else(|| {
                    Problem::missing("/form", "この文書に登録様式の入力情報がありません。")
                })?;
            let resolved = office_core::pack::validate_saved(doc, form["contract"].clone())
                .map_err(|e| Problem::invalid(&e.path, e.reason))?;
            Ok(json!({"fields":resolved.fields,"issues":[],"warnings":resolved.warnings}))
        }
        ("validate_form", _) => Ok(json!(office_core::forms::validate_form(
            doc,
            args["rule_set"].as_str().unwrap()
        )?)),
        ("file_read_meta", _) => Ok(
            json!({"meta":doc.meta(),"format":doc.format().name(),"format_version":doc.version().as_str()}),
        ),
        ("doc_get_outline", Document::Doc(d)) => outline(&d.blocks, args, &ctx),
        ("doc_get", Document::Doc(d)) => get_doc(&d.blocks, args),
        ("sheet_list_sheets", Document::Sheet(b)) => {
            let items = b
                .sheets
                .iter()
                .map(|s| {
                    let (id, name, kind) = ops::sheet_info(s);
                    json!({"id":id,"name":name,"kind":kind})
                })
                .collect();
            let (items, cursor) = page(items, args, &ctx)?;
            Ok(json!({"sheets":items,"next_cursor":cursor}))
        }
        ("sheet_get_table" | "sheet_get_range", Document::Sheet(b)) => {
            match (name, ops::find_sheet(b, args["sheet"].as_str().unwrap())?) {
                ("sheet_get_table", Sheet::Table(t)) => table(b, t, args, &ctx),
                ("sheet_get_range", Sheet::Layout(l)) => range(b, l, args, &ctx),
                _ => Err(Problem::unsupported("シートの種類が異なります。")),
            }
        }
        ("slides_get", Document::Slides(d)) => {
            let mut items = d.slides.iter().collect::<Vec<_>>();
            if let Some(ids) = args["slide_ids"].as_array() {
                let ids = ids
                    .iter()
                    .map(|v| {
                        v.as_str()
                            .unwrap()
                            .parse::<office_core::Id>()
                            .map_err(|e| Problem::invalid("/slide_ids", e))
                    })
                    .collect::<Result<std::collections::HashSet<_>>>()?;
                items.retain(|s| ids.contains(&s.id));
                if items.len() != ids.len() {
                    return Err(Problem::missing(
                        "/slide_ids",
                        "指定スライドが見つかりません。",
                    ));
                }
            }
            let (items, cursor) = page(items, args, &ctx)?;
            Ok(json!({"slides":items,"size":d.size,"next_cursor":cursor}))
        }
        ("search_in_document", _) => search(doc, args, &ctx),
        _ => Err(Problem::unsupported(
            "対象文書の形式にはこの読み取りを適用できません。",
        )),
    }
}

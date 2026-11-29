use crate::{
    Result,
    layout::{Flow, Paper, Row},
    native::Pdf,
    text::{Face, Fonts, Rich, Style},
};
use office_core::operations::{Evaluator, Problem};
use office_core::{
    Block, BlockKind, Document, Inline, KnownBlock, Sheet, SheetFile, SlidesFile, TableSheet,
    WritingMode,
};
use serde_json::Value;

pub(crate) fn render(pdf: &Pdf, fonts: &Fonts, document: &Document) -> Result<usize> {
    match document {
        Document::Doc(doc) => {
            let mut flow = Flow::new(
                pdf,
                fonts,
                Paper::from_page(doc.header.page.as_ref())?,
                false,
            );
            flow.paragraph(
                &Rich::plain(&doc.header.meta.title),
                Style::gothic(23.0, true),
                0,
                0.0,
                9.0,
            )?;
            flow.rule(0)?;
            if doc.header.writing_mode == Some(WritingMode::Vertical) {
                flow.paragraph(
                    &Rich::plain("縦書き指定の文書を横書きで出力しています。"),
                    Style::gothic(9.0, false),
                    0,
                    4.0,
                    4.0,
                )?;
            }
            for block in &doc.blocks {
                draw_block(&mut flow, block, Style::BODY, 0, "")?;
            }
            flow.finish()
        }
        Document::Sheet(book) => sheets(pdf, fonts, book),
        Document::Slides(deck) => slides(pdf, fonts, deck),
    }
}

fn section(flow: &mut Flow<'_>, label: &str, title: &str, size: f64) -> Result<()> {
    flow.paragraph(&Rich::plain(label), Style::gothic(11.0, false), 0, 0.0, 4.0)?;
    flow.rule(0)?;
    flow.paragraph(&Rich::plain(title), Style::gothic(size, true), 0, 8.0, 12.0)
}

fn attr<'a>(b: &'a KnownBlock, key: &str) -> Option<&'a str> {
    b.attrs.get(key).and_then(Value::as_str)
}

fn styled(b: &KnownBlock, mut style: Style) -> Style {
    let names = ["font", "font_family", "style"]
        .into_iter()
        .filter_map(|key| attr(b, key));
    let classes = b
        .attrs
        .get("classes")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str);
    if let Some(face) = names.chain(classes).find_map(|name| match name {
        "gothic" => Some(Face::Gothic),
        "mincho" => Some(Face::Mincho),
        _ => None,
    }) {
        style.face = face;
    }
    style
}

fn caption(block: &KnownBlock) -> Option<&str> {
    match block.kind {
        BlockKind::Embed => Some(attr(block, "caption").unwrap_or("埋め込み")),
        BlockKind::Image => Some(
            attr(block, "alt")
                .or_else(|| attr(block, "caption"))
                .unwrap_or("画像"),
        ),
        _ => None,
    }
}

fn cell_text(block: &Block) -> Rich {
    let Block::Known(b) = block else {
        return Rich::plain("〔未対応ブロック〕");
    };
    let mut text = Rich::inlines(&b.content);
    if let Some(label) = caption(b) {
        text.append(Rich::plain(label));
    }
    for child in &b.children {
        if !text.is_empty() {
            text.append(Rich::plain("\n"));
        }
        text.append(cell_text(child));
    }
    text
}

fn block_table(flow: &mut Flow<'_>, block: &KnownBlock, depth: usize) -> Result<()> {
    let rows: Vec<_> = block
        .children
        .iter()
        .filter_map(|child| {
            let Block::Known(row) = child else {
                return None;
            };
            (row.kind == BlockKind::TableRow).then(|| Row {
                cells: row.children.iter().map(cell_text).collect(),
                header: row.attrs.get("header").and_then(Value::as_bool) == Some(true),
            })
        })
        .collect();
    let right: Vec<_> = block
        .attrs
        .get("alignment")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|v| v.as_str() == Some("right"))
        .collect();
    flow.table(&rows, &right, depth)
}

fn draw_block(
    flow: &mut Flow<'_>,
    block: &Block,
    body: Style,
    depth: usize,
    prefix: &str,
) -> Result<()> {
    let Block::Known(b) = block else {
        return flow.paragraph(
            &Rich::plain(format!("{prefix}〔未対応ブロック〕")),
            body,
            depth,
            0.0,
            4.0,
        );
    };
    if b.kind == BlockKind::Table {
        return block_table(flow, b, depth);
    }
    if b.kind == BlockKind::Divider {
        return flow.rule(depth);
    }
    if b.kind == BlockKind::List {
        let ordered = b.attrs.get("ordered").and_then(Value::as_bool) == Some(true);
        let start = b.attrs.get("start").and_then(Value::as_u64).unwrap_or(1);
        for (i, item) in b.children.iter().enumerate() {
            let label = if ordered {
                format!("{}. ", start.saturating_add(i as u64))
            } else {
                "• ".into()
            };
            draw_block(flow, item, body, depth + 1, &label)?;
        }
        return Ok(());
    }

    let (style, before, after) = match b.kind {
        BlockKind::Heading => {
            let level = b.attrs.get("level").and_then(Value::as_u64).unwrap_or(1);
            let size: f64 = match level {
                0 | 1 => 17.0,
                2 => 14.0,
                _ => 12.0,
            };
            (Style::gothic(size.max(body.size), true), 8.0, 4.0)
        }
        BlockKind::Code => (Style::gothic(body.size, false), 3.0, 3.0),
        _ => (body, 1.0, 4.0),
    };
    let style = styled(b, style);
    let label = match b.kind {
        BlockKind::Footnote => format!("{prefix}〔注 {}〕 ", attr(b, "name").unwrap_or("")),
        BlockKind::Quote => format!("{prefix}〉"),
        _ => prefix.into(),
    };
    let mut text = Rich::inlines(&b.content);
    if let Some(label) = caption(b) {
        text.append(Rich::plain(label));
    }
    let own_line = !text.is_empty() || b.children.is_empty();
    if own_line {
        let mut line = Rich::plain(&label);
        line.append(text);
        flow.paragraph(&line, style, depth, before, after)?;
    }
    let inset = usize::from(matches!(
        b.kind,
        BlockKind::Callout | BlockKind::Quote | BlockKind::Footnote
    ));
    for (i, child) in b.children.iter().enumerate() {
        let child_prefix = if !own_line && i == 0 { &label } else { "" };
        draw_block(flow, child, body, depth + inset, child_prefix)?;
    }
    Ok(())
}

fn value_text(value: &Value) -> Rich {
    match value {
        Value::Null => Rich::default(),
        Value::String(s) => Rich::plain(s),
        Value::Number(n) => Rich::plain(n.to_string()),
        Value::Bool(b) => Rich::plain(b.to_string()),
        Value::Array(_) => {
            if let Ok(inlines) = serde_json::from_value::<Vec<Inline>>(value.clone()) {
                return Rich::inlines(&inlines);
            }
            if let Ok(blocks) = serde_json::from_value::<Vec<Block>>(value.clone()) {
                let mut rich = Rich::default();
                for block in &blocks {
                    if !rich.is_empty() {
                        rich.append(Rich::plain("\n"));
                    }
                    rich.append(cell_text(block));
                }
                return rich;
            }
            Rich::plain("〔構造化セル〕")
        }
        Value::Object(_) => Rich::plain("〔構造化セル〕"),
    }
}

fn calculated(value: std::result::Result<Value, Problem>, formula: Option<&str>) -> Rich {
    match value {
        Ok(v) => value_text(&v),
        Err(p) if p.code == "unsupported" => {
            Rich::plain(format!("未評価 {}", formula.unwrap_or("")))
        }
        Err(p) => Rich::plain(format!("計算エラー {}", p.message)),
    }
}
fn table_sheet<'a>(
    flow: &mut Flow<'_>,
    sheet: &'a TableSheet,
    eval: &mut Evaluator<'a>,
) -> Result<()> {
    let mut rows = vec![Row {
        header: true,
        cells: sheet
            .columns
            .iter()
            .map(|col| {
                let mut label = col.name.clone();
                if let Some(currency) = &col.currency {
                    label.push_str(&format!(" ({currency})"));
                }
                if let Some(formula) = &col.formula {
                    label.push('\n');
                    label.push_str(formula);
                }
                Rich::plain(label)
            })
            .collect(),
    }];
    for row in &sheet.rows {
        let cells = sheet
            .columns
            .iter()
            .map(|col| calculated(eval.table_cell(sheet, row, col), col.formula.as_deref()))
            .collect();
        rows.push(Row {
            header: false,
            cells,
        });
    }
    let right: Vec<_> = sheet
        .columns
        .iter()
        .map(|col| matches!(col.column_type.as_str(), "number" | "currency"))
        .collect();
    flow.table(&rows, &right, 0)
}

fn sheets(pdf: &Pdf, fonts: &Fonts, book: &SheetFile) -> Result<usize> {
    if book.sheets.is_empty() {
        return Err("出力するシートがありません。".into());
    }
    let mut count = 0;
    let mut eval = Evaluator::new(book);
    for sheet in &book.sheets {
        let (name, page) = match sheet {
            Sheet::Table(s) => (s.name.as_str(), None),
            Sheet::Layout(s) => (s.name.as_str(), s.grid.page.as_ref()),
            Sheet::Unknown { raw } => (
                raw.get("name").and_then(Value::as_str).unwrap_or("シート"),
                None,
            ),
        };
        let mut flow = Flow::new(pdf, fonts, Paper::from_page(page)?, false);
        section(&mut flow, &book.meta.title, name, 22.0)?;
        match sheet {
            Sheet::Table(s) => table_sheet(&mut flow, s, &mut eval)?,
            Sheet::Layout(s) => {
                let mut rows = vec![Row {
                    header: true,
                    cells: vec![Rich::plain("セル"), Rich::plain("内容")],
                }];
                rows.extend(s.cells.iter().map(|c| Row {
                    header: false,
                    cells: vec![
                        Rich::plain(&c.reference),
                        calculated(eval.layout_cell(s, c), c.value.as_str()),
                    ],
                }));
                flow.table(&rows, &[], 0)?;
            }
            Sheet::Unknown { .. } => flow.paragraph(
                &Rich::plain("〔未対応のシート形式〕"),
                Style::BODY,
                0,
                0.0,
                0.0,
            )?,
        }
        count += flow.finish()?;
    }
    Ok(count)
}

fn slides(pdf: &Pdf, fonts: &Fonts, deck: &SlidesFile) -> Result<usize> {
    if deck.slides.is_empty() {
        return Err("出力するスライドがありません。".into());
    }
    let paper = Paper::slide(deck.size.width, deck.size.height)?;
    let body = Style::gothic(17.0, false);
    let mut count = 0;
    for (i, slide) in deck.slides.iter().enumerate() {
        let mut flow = Flow::new(pdf, fonts, paper, true);
        let hidden = if slide.hidden == Some(true) {
            "（非表示）"
        } else {
            ""
        };
        let label = format!(
            "{}     {} / {}{hidden}",
            deck.meta.title,
            i + 1,
            deck.slides.len()
        );
        section(
            &mut flow,
            &label,
            slide.title.as_deref().unwrap_or(""),
            29.0,
        )?;
        for group in &slide.blocks {
            for block in &group.items {
                draw_block(&mut flow, block, body, 0, "")?;
            }
        }
        count += flow.finish()?;
    }
    Ok(count)
}

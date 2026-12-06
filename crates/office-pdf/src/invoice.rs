//! The two-page A4 invoice layout introduced in batch 60.
use crate::{Result, typography::Typeface};
use krilla::{
    geom::{PathBuilder, Point, Rect},
    page::PageSettings,
    paint::Stroke,
    surface::Surface,
    text::TextDirection,
};
use office_core::{Document, Sheet, operations::Evaluator};
use serde_json::Value;

const WIDTH: f32 = 210.0 * 72.0 / 25.4;
const HEIGHT: f32 = 297.0 * 72.0 / 25.4;
const MARGIN: f32 = 48.0;
const TABLE_WIDTH: f32 = WIDTH - 2.0 * MARGIN;

struct Row {
    cells: Vec<String>,
    height: f32,
}

struct SheetPage<'a> {
    name: &'a str,
    rows: Vec<Row>,
}

pub(super) struct Invoice<'a> {
    title: &'a str,
    sheets: Vec<SheetPage<'a>>,
}

fn cell_text(value: Value) -> Option<String> {
    match value {
        Value::Null => Some(String::new()),
        Value::String(s) => Some(s),
        Value::Bool(b) => Some(b.to_string()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

// Select this layout only if both sheets fit. All other books use the paginated
// sheet layout, which handles structured values, formula diagnostics and wrapping.
pub(super) fn plan<'a>(document: &'a Document, face: &Typeface<'_>) -> Result<Option<Invoice<'a>>> {
    let Document::Sheet(book) = document else {
        return Ok(None);
    };
    let layout = match book.sheets.as_slice() {
        [Sheet::Table(_), Sheet::Layout(l)] | [Sheet::Layout(l), Sheet::Table(_)] => l,
        _ => return Ok(None),
    };
    if layout.name != "請求書"
        && !book
            .named_ranges
            .iter()
            .any(|r| matches!(r.name.as_str(), "登録番号" | "請求合計"))
    {
        return Ok(None);
    }
    if let Some(p) = &layout.grid.page
        && (p
            .size
            .as_ref()
            .is_some_and(|s| !s.eq_ignore_ascii_case("A4"))
            || p.orientation.as_deref().is_some_and(|s| s != "portrait")
            || p.extra.contains_key("margin_mm"))
    {
        return Ok(None);
    }
    let fits = |s: &str, size, width| -> Result<bool> {
        Ok(!s.chars().any(char::is_control) && face.covers(s) && face.width(s, size)? <= width)
    };
    if !fits(&book.meta.title, 11., TABLE_WIDTH)? {
        return Ok(None);
    }
    let mut sheets = Vec::new();
    let mut eval = Evaluator::new(book);
    for sheet in &book.sheets {
        let mut rows = Vec::new();
        let mut y = 117.0;
        let mut add = |cells: Vec<String>| -> Result<bool> {
            let width = TABLE_WIDTH / cells.len().max(1) as f32;
            let lines = cells
                .iter()
                .map(|c| c.lines().count())
                .max()
                .unwrap_or(0)
                .max(1);
            let height = 12.0 * lines as f32 + 10.0;
            y += height;
            if cells.is_empty() || y > HEIGHT - MARGIN || width <= 8. {
                return Ok(false);
            }
            for cell in &cells {
                for line in cell.lines() {
                    if !fits(line, 10., width - 8.)? {
                        return Ok(false);
                    }
                }
            }
            rows.push(Row { cells, height });
            Ok(true)
        };
        let name = match sheet {
            Sheet::Table(t) => {
                if !add(t.columns.iter().map(crate::column_heading).collect())? {
                    return Ok(None);
                }
                for row in &t.rows {
                    let cells = t
                        .columns
                        .iter()
                        .map(|c| cell_text(eval.table_cell(t, row, c).ok()?))
                        .collect();
                    let Some(cells) = cells else {
                        return Ok(None);
                    };
                    if !add(cells)? {
                        return Ok(None);
                    }
                }
                &t.name
            }
            Sheet::Layout(l) => {
                if !add(vec!["セル".into(), "内容".into()])? {
                    return Ok(None);
                }
                for cell in &l.cells {
                    let Some(text) = eval.layout_cell(l, cell).ok().and_then(cell_text) else {
                        return Ok(None);
                    };
                    if !add(vec![cell.reference.clone(), text])? {
                        return Ok(None);
                    }
                }
                &l.name
            }
            Sheet::Unknown { .. } => unreachable!("the two invoice sheets were matched above"),
        };
        if !fits(name, 22., TABLE_WIDTH)? {
            return Ok(None);
        }
        sheets.push(SheetPage { name, rows });
    }
    Ok(Some(Invoice {
        title: &book.meta.title,
        sheets,
    }))
}

impl Invoice<'_> {
    pub fn draw(self, pdf: &mut krilla::Document, face: &Typeface<'_>) -> usize {
        let count = self.sheets.len();
        let label = |surface: &mut Surface<'_>, x, y, size, line: &str| {
            if !line.is_empty() {
                surface.draw_text(
                    Point::from_xy(x, y),
                    face.font.clone(),
                    size,
                    line,
                    false,
                    TextDirection::LeftToRight,
                );
            }
        };
        for sheet in self.sheets {
            let mut page = pdf.start_page_with(PageSettings::from_wh(WIDTH, HEIGHT).unwrap());
            let mut surface = page.surface();
            label(&mut surface, MARGIN, 65., 11., self.title);
            label(&mut surface, MARGIN, 99., 22., sheet.name);
            let mut y = 117.;
            for row in sheet.rows {
                let width = TABLE_WIDTH / row.cells.len() as f32;
                for (col, cell) in row.cells.iter().enumerate() {
                    let x = MARGIN + width * col as f32;
                    let mut border = PathBuilder::new();
                    border.push_rect(Rect::from_ltrb(x, y, x + width, y + row.height).unwrap());
                    surface.set_fill(None);
                    surface.set_stroke(Some(Stroke {
                        width: 0.5,
                        ..Stroke::default()
                    }));
                    surface.draw_path(&border.finish().unwrap());
                    surface.set_stroke(None);
                    surface.set_fill(Some(Default::default()));
                    for (n, line) in cell.lines().enumerate() {
                        label(&mut surface, x + 4., y + 14. + 12. * n as f32, 10., line);
                    }
                }
                y += row.height;
            }
            surface.finish();
            page.finish();
        }
        count
    }
}

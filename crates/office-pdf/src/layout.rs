use crate::{
    Result,
    native::Pdf,
    text::{Fonts, Rich, Shaped, Style},
};
use office_core::Page;
use std::rc::Rc;

const MM: f64 = 72.0 / 25.4;
const INK: [f64; 3] = [0.12, 0.16, 0.17];
const TINT: [f64; 3] = [0.90, 0.94, 0.92];
const RULE: [f64; 3] = [0.63, 0.70, 0.67];

#[derive(Clone, Copy)]
pub(crate) struct Paper {
    width: f64,
    height: f64,
    left: f64,
    right: f64,
    top: f64,
    bottom: f64,
}
impl Paper {
    pub fn from_page(page: Option<&Page>) -> Result<Self> {
        let name = page.and_then(|p| p.size.as_deref()).unwrap_or("A4");
        let (mut w, mut h) = match name.to_ascii_uppercase().as_str() {
            "A0" => (841., 1189.),
            "A1" => (594., 841.),
            "A2" => (420., 594.),
            "A3" => (297., 420.),
            "A4" => (210., 297.),
            "A5" => (148., 210.),
            "A6" => (105., 148.),
            "B4" => (257., 364.),
            "B5" => (182., 257.),
            "B6" => (128., 182.),
            "LETTER" => (215.9, 279.4),
            "LEGAL" => (215.9, 355.6),
            _ => return Err(format!("未対応の用紙サイズです: {name}").into()),
        };
        match page
            .and_then(|p| p.orientation.as_deref())
            .unwrap_or("portrait")
        {
            "portrait" => {}
            "landscape" => std::mem::swap(&mut w, &mut h),
            other => return Err(format!("未対応の用紙の向きです: {other}").into()),
        }
        let margin = page.and_then(|p| p.extra.get("margin_mm"));
        let side = |key: &str| -> Result<f64> {
            let value = match margin {
                Some(v) if v.is_object() => v.get(key),
                other => other,
            };
            let mm = match value {
                Some(v) => v
                    .as_f64()
                    .filter(|n| n.is_finite() && *n >= 0.0)
                    .ok_or("margin_mm には非負のミリメートル値を指定してください。")?,
                None => 16.0,
            };
            Ok(mm * MM)
        };
        let p = Self {
            width: w * MM,
            height: h * MM,
            left: side("left")?,
            right: side("right")?,
            top: side("top")?,
            bottom: side("bottom")?,
        };
        if p.inner_width() < 60.0 || p.inner_height() < 60.0 {
            return Err("余白を除いた用紙の描画領域が狭すぎます。".into());
        }
        Ok(p)
    }
    pub fn slide(width: u32, height: u32) -> Result<Self> {
        if width == 0 || height == 0 {
            return Err("スライドの寸法が不正です。".into());
        }
        let unit = 297.0 * MM / f64::from(width.max(height));
        let (w, h) = (f64::from(width) * unit, f64::from(height) * unit);
        let margin = 0.075 * w.min(h);
        let paper = Self {
            width: w,
            height: h,
            left: margin,
            right: margin,
            top: margin,
            bottom: margin,
        };
        if paper.inner_width() < 32.0 || paper.inner_height() < 32.0 {
            return Err("スライドの縦横比では文字を配置できません。".into());
        }
        Ok(paper)
    }
    fn inner_width(self) -> f64 {
        self.width - self.left - self.right
    }
    fn inner_height(self) -> f64 {
        self.height - self.top - self.bottom
    }
}

enum Op {
    Line {
        text: Rc<Shaped>,
        i: usize,
        x: f64,
        y: f64,
    },
    Rect {
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        color: [f64; 3],
    },
}

pub(crate) struct Row {
    pub cells: Vec<Rich>,
    pub header: bool,
}
struct ShapedRow {
    cells: Vec<Rc<Shaped>>,
    heights: Vec<f64>,
    header: bool,
}
const PAD: f64 = 4.0;
impl ShapedRow {
    fn height(&self) -> f64 {
        2.0 * PAD + self.heights.iter().sum::<f64>()
    }
}

pub(crate) struct Flow<'a> {
    pdf: &'a Pdf,
    fonts: &'a Fonts,
    paper: Paper,
    slide: bool,
    ops: Vec<Op>,
    y: f64,
    pages: usize,
}
impl<'a> Flow<'a> {
    pub fn new(pdf: &'a Pdf, fonts: &'a Fonts, paper: Paper, slide: bool) -> Self {
        Self {
            pdf,
            fonts,
            paper,
            slide,
            ops: vec![],
            y: 0.0,
            pages: 0,
        }
    }
    fn flush(&mut self) -> Result<()> {
        let scale = if self.slide && self.y > self.paper.inner_height() {
            self.paper.inner_height() / self.y
        } else {
            1.0
        };
        let left = self.paper.left + (1.0 - scale) * self.paper.inner_width() / 2.0;
        self.pdf.page(
            self.paper.width,
            self.paper.height,
            left,
            self.paper.top,
            scale,
        );
        for op in self.ops.drain(..) {
            match op {
                Op::Line { text, i, x, y } => {
                    self.pdf.color(INK);
                    text.draw(self.pdf, i, x, y);
                }
                Op::Rect { x, y, w, h, color } => {
                    self.pdf.color(color);
                    self.pdf.rect(x, y, w, h);
                }
            }
        }
        self.pdf.end_page()?;
        self.y = 0.0;
        self.pages += 1;
        Ok(())
    }
    pub fn finish(mut self) -> Result<usize> {
        if !self.ops.is_empty() || self.pages == 0 {
            self.flush()?;
        }
        Ok(self.pages)
    }
    fn available(&self) -> f64 {
        if self.slide {
            f64::INFINITY
        } else {
            self.paper.inner_height() - self.y
        }
    }
    fn indent(&self, depth: usize) -> f64 {
        (depth as f64 * 13.0).min(self.paper.inner_width() / 3.0)
    }
    pub fn paragraph(
        &mut self,
        text: &Rich,
        style: Style,
        depth: usize,
        before: f64,
        after: f64,
    ) -> Result<()> {
        let x = self.indent(depth);
        let shaped = self
            .fonts
            .shape(self.pdf, text, style, self.paper.inner_width() - x)?;
        for i in 0..shaped.count() {
            let gap = if i == 0 && !self.ops.is_empty() {
                before
            } else {
                0.0
            };
            let h = shaped.height(i);
            if !self.slide && h > self.paper.inner_height() {
                return Err("この行が用紙の高さを超えています。".into());
            }
            if gap + h > self.available() && !self.ops.is_empty() {
                self.flush()?;
            } else {
                self.y += gap;
            }
            self.ops.push(Op::Line {
                text: Rc::clone(&shaped),
                i,
                x,
                y: self.y,
            });
            self.y += h;
        }
        self.y += after;
        Ok(())
    }
    pub fn rule(&mut self, depth: usize) -> Result<()> {
        if self.available() < 5.0 && !self.ops.is_empty() {
            self.flush()?;
        }
        let x = self.indent(depth);
        self.ops.push(Op::Rect {
            x,
            y: self.y,
            w: self.paper.inner_width() - x,
            h: 0.8,
            color: RULE,
        });
        self.y += 5.0;
        Ok(())
    }

    fn shape_row(&self, row: &Row, columns: &[usize], width: f64) -> Result<ShapedRow> {
        let blank = Rich::default();
        let size = if self.slide { 14.0 } else { 9.5 };
        let mut cells = Vec::new();
        let mut heights: Vec<f64> = vec![];
        for &index in columns {
            let cell = self.fonts.shape(
                self.pdf,
                row.cells.get(index).unwrap_or(&blank),
                Style::gothic(size, row.header),
                width - 2.0 * PAD,
            )?;
            heights.resize(heights.len().max(cell.count()), 0.0);
            for (i, h) in heights.iter_mut().take(cell.count()).enumerate() {
                *h = h.max(cell.height(i));
            }
            cells.push(cell);
        }
        Ok(ShapedRow {
            cells,
            heights,
            header: row.header,
        })
    }
    fn draw_row(
        &mut self,
        row: &ShapedRow,
        lines: std::ops::Range<usize>,
        x: f64,
        col_width: f64,
        right: &[bool],
    ) {
        let h = 2.0 * PAD + row.heights[lines.clone()].iter().sum::<f64>();
        let w = col_width * row.cells.len() as f64;
        if row.header {
            self.ops.push(Op::Rect {
                x,
                y: self.y,
                w,
                h,
                color: TINT,
            });
        }
        self.ops.push(Op::Rect {
            x,
            y: self.y,
            w,
            h: 0.5,
            color: RULE,
        });
        for (j, cell) in row.cells.iter().enumerate() {
            let left = x + j as f64 * col_width;
            self.ops.push(Op::Rect {
                x: left,
                y: self.y,
                w: 0.5,
                h,
                color: RULE,
            });
            let mut y = self.y + PAD;
            for i in lines.clone().take_while(|&i| i < cell.count()) {
                let start = if right[j] && !row.header {
                    left + col_width - PAD - cell.width(i)
                } else {
                    left + PAD
                };
                self.ops.push(Op::Line {
                    text: Rc::clone(cell),
                    i,
                    x: start,
                    y,
                });
                y += row.heights[i];
            }
        }
        self.ops.push(Op::Rect {
            x: x + w - 0.5,
            y: self.y,
            w: 0.5,
            h,
            color: RULE,
        });
        self.y += h;
        self.ops.push(Op::Rect {
            x,
            y: self.y - 0.5,
            w,
            h: 0.5,
            color: RULE,
        });
    }
    fn band(&mut self, rows: &[Row], columns: &[usize], align: &[bool], indent: f64) -> Result<()> {
        let width = (self.paper.inner_width() - indent) / columns.len() as f64;
        let right: Vec<_> = columns
            .iter()
            .map(|&i| align.get(i).copied().unwrap_or(false))
            .collect();
        let mut header: Option<ShapedRow> = None;
        for (index, source) in rows.iter().enumerate() {
            let row = self.shape_row(source, columns, width)?;
            let mut first = 0;
            while first < row.heights.len() {
                // Keep an ordinary row intact; split a row taller than a page by lines.
                let repeated = header.as_ref().map_or(0.0, ShapedRow::height);
                let keep = first == 0 && row.height() <= self.paper.inner_height() - repeated;
                let need = if keep {
                    row.height()
                } else {
                    2.0 * PAD + row.heights[first]
                };
                if need > self.available() && !self.ops.is_empty() {
                    self.flush()?;
                    if let Some(head) = &header
                        && head.height() + 2.0 * PAD + row.heights[first] <= self.available()
                    {
                        self.draw_row(head, 0..head.heights.len(), indent, width, &right);
                    }
                }
                let mut end = first;
                let mut h = 2.0 * PAD;
                while end < row.heights.len() && h + row.heights[end] <= self.available() {
                    h += row.heights[end];
                    end += 1;
                }
                if end == first {
                    return Err("表の一行が用紙の描画領域を超えています。".into());
                }
                self.draw_row(&row, first..end, indent, width, &right);
                first = end;
            }
            if index == 0 && row.header {
                header = Some(row);
            }
        }
        self.y += 6.0;
        Ok(())
    }
    pub fn table(&mut self, rows: &[Row], align: &[bool], depth: usize) -> Result<()> {
        let count = rows.iter().map(|r| r.cells.len()).max().unwrap_or(0);
        if count == 0 {
            return Ok(());
        }
        let x = self.indent(depth);
        let capacity = (((self.paper.inner_width() - x) / 65.0).floor() as usize).max(2);
        let mut start = 0;
        while start < count {
            let mut band = vec![];
            // Repeat the row label across column bands.
            if start > 0 {
                band.push(0);
            }
            let end = count.min(start + capacity - band.len());
            band.extend(start..end);
            self.band(rows, &band, align, x)?;
            start = end;
        }
        Ok(())
    }
}

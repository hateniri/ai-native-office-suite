use crate::{
    Result,
    typography::{Fonts, Rich, Shaped, Style},
};
use krilla::{
    color::rgb,
    geom::{PathBuilder, Rect, Transform},
    page::PageSettings,
    paint::Fill,
    surface::Surface,
};
use office_core::Page;
use std::rc::Rc;

const MM: f32 = 72.0 / 25.4;
const INK: [u8; 3] = [31, 41, 43];
const TINT: [u8; 3] = [242, 242, 242];
const RULE: [u8; 3] = [179, 179, 179];

#[derive(Clone, Copy)]
pub(crate) struct Paper {
    width: f32,
    height: f32,
    margin: f32,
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
        // margin_mm is an extension used by existing documents. Only interpret
        // the numeric representation; other representations remain opaque.
        let margin_mm = page
            .and_then(|p| p.extra.get("margin_mm"))
            .and_then(|value| value.as_f64())
            .filter(|mm| mm.is_finite() && *mm >= 0.0)
            .unwrap_or(16.0);
        let p = Self {
            width: w * MM,
            height: h * MM,
            margin: margin_mm as f32 * MM,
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
        let unit = 297.0 * MM / width.max(height) as f32;
        let (w, h) = (width as f32 * unit, height as f32 * unit);
        let margin = 0.075 * w.min(h);
        let paper = Self {
            width: w,
            height: h,
            margin,
        };
        if paper.inner_width() < 32.0 || paper.inner_height() < 32.0 {
            return Err("スライドの縦横比では文字を配置できません。".into());
        }
        Ok(paper)
    }
    fn inner_width(self) -> f32 {
        self.width - 2.0 * self.margin
    }
    fn inner_height(self) -> f32 {
        self.height - 2.0 * self.margin
    }
}

pub(crate) fn rectangle(surface: &mut Surface<'_>, x: f32, y: f32, w: f32, h: f32) {
    if let Some(rect) = Rect::from_xywh(x, y, w, h) {
        let mut path = PathBuilder::new();
        path.push_rect(rect);
        surface.draw_path(&path.finish().unwrap());
    }
}

fn fill(surface: &mut Surface<'_>, [r, g, b]: [u8; 3]) {
    surface.set_fill(Some(Fill {
        paint: rgb::Color::new(r, g, b).into(),
        ..Default::default()
    }));
}

enum Op {
    Image {
        image: krilla::image::Image,
        y: f32,
        size: krilla::geom::Size,
    },
    Line {
        text: Rc<Shaped>,
        i: usize,
        x: f32,
        y: f32,
    },
    Rect {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        color: [u8; 3],
    },
}

impl Op {
    fn draw(&self, surface: &mut Surface<'_>) {
        match *self {
            Op::Image { ref image, y, size } => {
                surface.push_transform(&Transform::from_translate(0., y));
                surface.draw_image(image.clone(), size);
                surface.pop();
            }
            Op::Line { ref text, i, x, y } => {
                fill(surface, INK);
                text.draw(surface, i, x, y);
            }
            Op::Rect { x, y, w, h, color } => {
                fill(surface, color);
                rectangle(surface, x, y, w, h);
            }
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct SlotBox {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

pub(crate) struct SlideSlot {
    bounds: SlotBox,
    ops: Vec<Op>,
    offset: f32,
    pub overflow: bool,
}

impl Paper {
    pub fn paint_slide(
        self,
        pdf: &mut krilla::Document,
        width: u32,
        slots: &[SlideSlot],
    ) -> Result<()> {
        let settings =
            PageSettings::from_wh(self.width, self.height).ok_or("スライドの寸法が不正です。")?;
        let mut page = pdf.start_page_with(settings);
        let mut surface = page.surface();
        let scale = self.width / width as f32;
        surface.push_transform(&Transform::from_scale(scale, scale));
        for slot in slots {
            let b = slot.bounds;
            surface.push_transform(&Transform::from_translate(b.x, b.y + slot.offset));
            for op in &slot.ops {
                op.draw(&mut surface);
            }
            surface.pop();
        }
        surface.pop();
        surface.finish();
        page.finish();
        Ok(())
    }
}

pub(crate) struct Row {
    pub cells: Vec<Rich>,
    pub header: bool,
}
struct ShapedRow {
    cells: Vec<Rc<Shaped>>,
    heights: Vec<f32>,
    header: bool,
    inset_x: f32,
    inset_y: f32,
}
const PAD: f32 = 4.0;
impl ShapedRow {
    fn height(&self) -> f32 {
        2.0 * self.inset_y + self.heights.iter().sum::<f32>()
    }
}

pub(crate) struct Flow<'a> {
    pdf: &'a mut krilla::Document,
    fonts: &'a Fonts<'a>,
    paper: Paper,
    slide: bool,
    ops: Vec<Op>,
    y: f32,
    pages: usize,
    items: Vec<(usize, f32)>,
}
impl<'a> Flow<'a> {
    pub fn new(
        pdf: &'a mut krilla::Document,
        fonts: &'a Fonts<'a>,
        paper: Paper,
        slide: bool,
    ) -> Self {
        Self {
            pdf,
            fonts,
            paper,
            slide,
            ops: vec![],
            y: 0.0,
            pages: 0,
            items: vec![],
        }
    }
    pub fn slot(pdf: &'a mut krilla::Document, fonts: &'a Fonts<'a>, bounds: SlotBox) -> Self {
        Self::new(
            pdf,
            fonts,
            Paper {
                width: bounds.w,
                height: bounds.h,
                margin: 0.,
            },
            true,
        )
    }

    pub fn into_slot(mut self, bounds: SlotBox, bottom: bool) -> SlideSlot {
        let bottoms: Vec<_> = self.items.iter().map(|&(_, y)| y).collect();
        let fit = office_core::fitting_slide_items(&bottoms, bounds.h);
        let overflow = fit != self.items.len();
        let end = fit.checked_sub(1).map_or(0, |last| self.items[last].0);
        self.ops.truncate(end);
        let offset = if bottom {
            (bounds.h - self.y).max(0.)
        } else {
            0.
        };
        SlideSlot {
            bounds,
            ops: self.ops,
            offset,
            overflow,
        }
    }

    fn end_item(&mut self) {
        if self.slide {
            let start = self.items.last().map_or(0, |&(end, _)| end);
            let too_wide = self.ops[start..].iter().any(|op| match op {
                Op::Line { text, i, x, .. } => {
                    *x < -0.01 || *x + text.width(*i) > self.paper.inner_width() + 0.01
                }
                _ => false,
            });
            let end = if too_wide || self.items.last().is_some_and(|&(_, y)| !y.is_finite()) {
                f32::INFINITY
            } else {
                self.y
            };
            self.items.push((self.ops.len(), end));
        }
    }

    pub fn image(&mut self, media: &str, bytes: &[u8]) -> Result<()> {
        use krilla::{geom::Size, image::Image};
        let data: krilla::Data = bytes.to_vec().into();
        let image = match media {
            "image/png" => Image::from_png(data, true),
            "image/jpeg" => Image::from_jpeg(data, true),
            "image/gif" => Image::from_gif(data, true),
            "image/webp" => Image::from_webp(data, true),
            _ => return Err("スライドの画像形式を読み取れません。".into()),
        }?;
        let (w, h) = image.size();
        let width = self.paper.inner_width().min(w as f32);
        let height = width * h as f32 / w as f32;
        let size = Size::from_wh(width, height).ok_or("画像の寸法が不正です。")?;
        self.ops.push(Op::Image {
            image,
            y: self.y,
            size,
        });
        self.y += height;
        self.end_item();
        Ok(())
    }

    fn flush(&mut self) -> Result<()> {
        let settings = PageSettings::from_wh(self.paper.width, self.paper.height)
            .ok_or("用紙の寸法が不正です。")?;
        let mut page = self.pdf.start_page_with(settings);
        let mut surface = page.surface();
        surface.push_transform(&Transform::from_translate(
            self.paper.margin,
            self.paper.margin,
        ));
        for op in self.ops.drain(..) {
            op.draw(&mut surface);
        }
        surface.pop();
        surface.finish();
        page.finish();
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
    fn available(&self) -> f32 {
        if self.slide {
            f32::INFINITY
        } else {
            self.paper.inner_height() - self.y
        }
    }
    fn indent(&self, depth: usize) -> f32 {
        (depth as f32
            * if self.slide {
                office_core::SLIDE_TYPE.list_indent * office_core::SLIDE_TYPE.body
            } else {
                13.0
            })
        .min(self.paper.inner_width() / 3.0)
    }
    pub fn paragraph(
        &mut self,
        text: &Rich,
        style: Style,
        depth: usize,
        before: f32,
        after: f32,
    ) -> Result<()> {
        let x = self.indent(depth);
        let shaped = self
            .fonts
            .shape(text, style, self.paper.inner_width() - x)?;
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
            self.end_item();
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
        self.end_item();
        Ok(())
    }

    fn shape_row(&self, row: &Row, columns: &[usize], width: f32) -> Result<ShapedRow> {
        let blank = Rich::default();
        let size = if self.slide {
            office_core::SLIDE_TYPE.body * office_core::SLIDE_TYPE.table_size
        } else {
            9.5
        };
        let metrics = office_core::SLIDE_TYPE;
        let (inset_x, inset_y) = if self.slide {
            (size * metrics.cell_inline, size * metrics.cell_block)
        } else {
            (PAD, PAD)
        };
        let style = if self.slide {
            Style::slide(size, row.header, metrics.body_leading)
        } else {
            Style::gothic(size, row.header)
        };
        let mut cells = Vec::new();
        let mut heights: Vec<f32> = vec![];
        for &index in columns {
            let cell = self.fonts.shape(
                row.cells.get(index).unwrap_or(&blank),
                style,
                width - 2.0 * inset_x,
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
            inset_x,
            inset_y,
        })
    }
    fn draw_row(
        &mut self,
        row: &ShapedRow,
        lines: std::ops::Range<usize>,
        x: f32,
        col_width: f32,
        right: &[bool],
    ) {
        let h = 2.0 * row.inset_y + row.heights[lines.clone()].iter().sum::<f32>();
        let w = col_width * row.cells.len() as f32;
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
            let left = x + j as f32 * col_width;
            self.ops.push(Op::Rect {
                x: left,
                y: self.y,
                w: 0.5,
                h,
                color: RULE,
            });
            let mut y = self.y + row.inset_y;
            for i in lines.clone().take_while(|&i| i < cell.count()) {
                let start = if right[j] && !row.header {
                    left + col_width - row.inset_x - cell.width(i)
                } else {
                    left + row.inset_x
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
        self.end_item();
    }
    fn band(&mut self, rows: &[Row], columns: &[usize], align: &[bool], indent: f32) -> Result<()> {
        let width = (self.paper.inner_width() - indent) / columns.len() as f32;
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
                    2.0 * row.inset_y + row.heights[first]
                };
                if need > self.available() && !self.ops.is_empty() {
                    self.flush()?;
                    if let Some(head) = &header
                        && head.height() + 2.0 * row.inset_y + row.heights[first]
                            <= self.available()
                    {
                        self.draw_row(head, 0..head.heights.len(), indent, width, &right);
                    }
                }
                let mut end = first;
                let mut h = 2.0 * row.inset_y;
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
        self.y += if self.slide {
            office_core::SLIDE_TYPE.body * office_core::SLIDE_TYPE.table_gap
        } else {
            6.0
        };
        Ok(())
    }
    pub fn table(&mut self, rows: &[Row], align: &[bool], depth: usize) -> Result<()> {
        let count = rows.iter().map(|r| r.cells.len()).max().unwrap_or(0);
        if count == 0 {
            return Ok(());
        }
        let x = self.indent(depth);
        let capacity = if self.slide {
            count.max(2)
        } else {
            (((self.paper.inner_width() - x) / 65.0).floor() as usize).max(2)
        };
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

use crate::{Result, flow::rectangle};
use krilla::{
    Data,
    geom::{Point, Transform},
    surface::Surface,
    text::{Font, GlyphId, KrillaGlyph},
};
use office_core::{Inline, InlineKind, InlineValue, fonts::FontFile};
use std::{ops::Range, rc::Rc, sync::OnceLock};
use unicode_linebreak::linebreaks;

#[derive(Clone, Copy)]
pub(crate) enum Face {
    Gothic,
    Mincho,
}
#[derive(Clone, Copy)]
pub(crate) struct Style {
    pub face: Face,
    pub size: f32,
    pub bold: bool,
    pub leading: Option<f32>,
}
impl Style {
    pub const fn gothic(size: f32, bold: bool) -> Self {
        Self {
            face: Face::Gothic,
            size,
            bold,
            leading: None,
        }
    }
    pub fn slide(size: f32, bold: bool, leading: f32) -> Self {
        Self {
            leading: Some(leading),
            ..Self::gothic(size, bold)
        }
    }
    pub const BODY: Self = Self {
        face: Face::Mincho,
        size: 11.0,
        bold: false,
        leading: None,
    };
}

#[derive(Default)]
pub(crate) struct Rich(Vec<Run>);
struct Run {
    text: String,
    reading: Option<String>,
    marks: Vec<String>,
}
impl Rich {
    pub fn has_text(&self) -> bool {
        self.0.iter().any(|r| !r.text.trim().is_empty())
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub fn plain(text: impl Into<String>) -> Self {
        Self(vec![Run {
            text: text.into(),
            reading: None,
            marks: Vec::new(),
        }])
    }
    pub fn append(&mut self, mut other: Self) {
        self.0.append(&mut other.0);
    }
    pub fn inlines(items: &[Inline]) -> Self {
        let mut result = Self::default();
        for item in items {
            match &item.kind {
                InlineKind::Known(InlineValue::Text { text, marks }) => result.0.push(Run {
                    text: text.clone(),
                    reading: None,
                    marks: marks.clone(),
                }),
                InlineKind::Known(InlineValue::Ruby { base, ruby }) => result.0.push(Run {
                    text: base.clone(),
                    reading: Some(ruby.clone()),
                    marks: vec![],
                }),
                InlineKind::Known(InlineValue::Link { content, .. }) => {
                    result.append(Self::inlines(content))
                }
                InlineKind::Known(InlineValue::Image { alt, .. }) => {
                    result.append(Self::plain(alt))
                }
                InlineKind::Known(InlineValue::Ref { target, .. }) => {
                    result.append(Self::plain(target))
                }
                InlineKind::Known(InlineValue::Break) => result.append(Self::plain("\n")),
                InlineKind::Known(InlineValue::Field { name }) => {
                    result.append(Self::plain(format!("〔{name}〕")))
                }
                InlineKind::Known(InlineValue::Footnote { name }) => {
                    result.append(Self::plain(format!("〔注 {name}〕")))
                }
                InlineKind::Unknown { name } => result.append(Self::plain(format!("〔{name}〕"))),
            }
        }
        result
    }
}

pub(crate) struct Typeface<'a> {
    pub font: Font,
    face: rustybuzz::Face<'a>,
}

impl<'a> Typeface<'a> {
    pub fn new(data: &'a Data) -> Result<Self> {
        Self::from_bytes(data.as_ref(), data.clone())
    }

    fn from_bytes(bytes: &'a [u8], data: Data) -> Result<Self> {
        let invalid = "PDF の字体を読み取れません。";
        Ok(Self {
            face: rustybuzz::Face::from_slice(bytes, 0).ok_or(invalid)?,
            font: Font::new(data, 0).ok_or(invalid)?,
        })
    }

    pub fn covers(&self, text: &str) -> bool {
        text.chars()
            .all(|c| c.is_control() || self.face.glyph_index(c).is_some())
    }

    fn buffer(&self, text: &str) -> Result<rustybuzz::GlyphBuffer> {
        if text.chars().any(char::is_control) {
            return Err("PDF の行に未対応の制御文字があります。".into());
        }
        let mut buffer = rustybuzz::UnicodeBuffer::new();
        buffer.push_str(text);
        buffer.guess_segment_properties();
        buffer.set_direction(rustybuzz::Direction::LeftToRight);
        let shaped = rustybuzz::shape(&self.face, &[], buffer);
        if shaped.glyph_infos().iter().any(|g| g.glyph_id == 0) {
            return Err("PDF で使用する字体に必要な字形がありません。".into());
        }
        Ok(shaped)
    }

    pub fn width(&self, text: &str, size: f32) -> Result<f32> {
        let shaped = self.buffer(text)?;
        let advance: f32 = shaped
            .glyph_positions()
            .iter()
            .map(|p| p.x_advance as f32)
            .sum();
        Ok(advance * size / self.face.units_per_em() as f32)
    }

    fn run(&self, text: &str, size: f32, marks: Decoration) -> Result<Rc<GlyphRun>> {
        let shaped = self.buffer(text)?;
        let infos = shaped.glyph_infos();
        let positions = shaped.glyph_positions();
        let em = self.face.units_per_em() as f32;
        let mut glyphs = Vec::with_capacity(infos.len());
        let mut i = 0;
        // A combining sequence or ligature must keep its complete source range
        // for both line breaking and the PDF's Unicode mapping.
        while i < infos.len() {
            let start = infos[i].cluster;
            let end = i + infos[i..].iter().take_while(|g| g.cluster == start).count();
            let next = infos.get(end).map_or(text.len(), |g| g.cluster as usize);
            for (g, p) in infos[i..end].iter().zip(&positions[i..end]) {
                glyphs.push(KrillaGlyph::new(
                    GlyphId::new(g.glyph_id),
                    p.x_advance as f32 / em,
                    p.x_offset as f32 / em,
                    p.y_offset as f32 / em,
                    p.y_advance as f32 / em,
                    start as usize..next,
                    None,
                ));
            }
            i = end;
        }
        Ok(Rc::new(GlyphRun {
            text: text.into(),
            glyphs,
            font: self.font.clone(),
            size,
            marks,
        }))
    }
}

// Cache parsed faces, borrowing the shared immutable OTF originals.
fn bundled_face(file: FontFile) -> Result<&'static Typeface<'static>> {
    static FACES: [OnceLock<Typeface<'static>>; 4] = [const { OnceLock::new() }; 4];
    let cell = &FACES[file as usize];
    if let Some(face) = cell.get() {
        return Ok(face);
    }
    let data = file.bytes()?;
    let face = Typeface::from_bytes(data, data.into())?;
    Ok(cell.get_or_init(|| face))
}

pub(crate) struct Fonts<'a> {
    sans: Typeface<'a>,
    slide: bool,
}

impl<'a> Fonts<'a> {
    pub fn new(sans: Typeface<'a>, slide: bool) -> Self {
        Self { sans, slide }
    }

    fn face(&self, style: Style, text: &str) -> Result<&Typeface<'_>> {
        match (style.face, style.bold) {
            (Face::Gothic, false) if !self.slide && self.sans.covers(text) => Ok(&self.sans),
            (Face::Gothic, false) => bundled_face(FontFile::Sans),
            (Face::Gothic, true) => bundled_face(FontFile::SansBold),
            (Face::Mincho, false) => bundled_face(FontFile::Serif),
            (Face::Mincho, true) => bundled_face(FontFile::SerifBold),
        }
    }

    pub fn shape(&self, text: &Rich, style: Style, width: f32) -> Result<Rc<Shaped>> {
        let face = &self.face(style, "")?.face;
        let unit = style.size / face.units_per_em() as f32;
        let face_height = face.height() as f32 * unit;
        let leading = style.leading.map(|factor| factor * style.size);
        let mut shaped = Shaped {
            lines: vec![Line::default()],
            slide: self.slide,
            ascent: face.ascender() as f32 * unit
                + leading.map_or(0., |height| (height - face_height) / 2.),
            line_height: leading.unwrap_or(face_height + 1.5),
        };
        let mut paragraphs = vec![Vec::new()];
        for span in &text.0 {
            let bold = style.bold || span.marks.iter().any(|m| m == "bold");
            let face = self.face(Style { bold, ..style }, &span.text)?;
            let marks = Decoration::from_marks(&span.marks);
            let base = normalize_breaks(&span.text);
            if let Some(reading) = span.reading.as_deref().filter(|r| !r.is_empty()) {
                let small = self.face(
                    Style {
                        bold: false,
                        ..style
                    },
                    reading,
                )?;
                let reading = normalize_breaks(reading);
                if !base.is_empty() && !base.contains('\n') && !reading.contains('\n') {
                    let ruby = small.run(&reading, style.size * 0.47, Decoration::default())?;
                    let parent = face.run(&base, style.size, marks)?;
                    let parent_width = parent.advance(0..parent.glyphs.len());
                    let ruby_width = ruby.advance(0..ruby.glyphs.len());
                    if parent_width <= width && ruby_width <= parent_width {
                        paragraphs.last_mut().unwrap().push(Span {
                            run: parent,
                            ruby: Some(ruby),
                        });
                        continue;
                    }
                }
                add_text(&mut paragraphs, face, &base, style.size, marks)?;
                add_text(
                    &mut paragraphs,
                    small,
                    &format!("（{reading}）"),
                    style.size * 0.83,
                    Decoration::default(),
                )?;
            } else {
                add_text(&mut paragraphs, face, &base, style.size, marks)?;
            }
        }
        for (i, spans) in paragraphs.iter().enumerate() {
            if i > 0 {
                shaped.lines.push(Line::default());
            }
            shaped.wrap(spans, width)?;
        }
        Ok(Rc::new(shaped))
    }
}

fn normalize_breaks(text: &str) -> String {
    text.replace("\r\n", "\n")
        .replace(['\r', '\u{2028}', '\u{2029}'], "\n")
        .replace('\t', "    ")
}

#[derive(Clone, Copy, Default)]
struct Decoration {
    italic: bool,
    underline: bool,
    strike: bool,
}

impl Decoration {
    fn from_marks(marks: &[String]) -> Self {
        let mut result = Self::default();
        for mark in marks {
            match mark.as_str() {
                "italic" => result.italic = true,
                "underline" | "emphasis" => result.underline = true,
                "strike" => result.strike = true,
                _ => {}
            }
        }
        result
    }
}

struct GlyphRun {
    text: String,
    glyphs: Vec<KrillaGlyph>,
    font: Font,
    size: f32,
    marks: Decoration,
}

impl GlyphRun {
    fn advance(&self, range: Range<usize>) -> f32 {
        self.glyphs[range]
            .iter()
            .map(|g| g.x_advance * self.size)
            .sum()
    }

    fn draw(
        &self,
        surface: &mut Surface<'_>,
        range: Range<usize>,
        x: f32,
        baseline: f32,
        width: f32,
    ) {
        if self.marks.italic {
            surface.push_transform(&Transform::from_row(1., 0., -0.2, 1., baseline * 0.2, 0.));
        }
        surface.draw_glyphs(
            Point::from_xy(x, baseline),
            &self.glyphs[range],
            self.font.clone(),
            &self.text,
            self.size,
            false,
        );
        if self.marks.italic {
            surface.pop();
        }
        if self.marks.underline {
            rectangle(
                surface,
                x,
                baseline + self.size * 0.10,
                width,
                self.size * 0.05,
            );
        }
        if self.marks.strike {
            rectangle(
                surface,
                x,
                baseline - self.size * 0.32,
                width,
                self.size * 0.05,
            );
        }
    }
}

struct Span {
    run: Rc<GlyphRun>,
    ruby: Option<Rc<GlyphRun>>,
}

fn add_text(
    paragraphs: &mut Vec<Vec<Span>>,
    face: &Typeface<'_>,
    text: &str,
    size: f32,
    marks: Decoration,
) -> Result<()> {
    for (index, part) in text.split('\n').enumerate() {
        if index > 0 {
            paragraphs.push(Vec::new());
        }
        if !part.is_empty() {
            paragraphs.last_mut().unwrap().push(Span {
                run: face.run(part, size, marks)?,
                ruby: None,
            });
        }
    }
    Ok(())
}

struct Piece {
    run: Rc<GlyphRun>,
    range: Range<usize>,
    width: f32,
    ruby: Option<Rc<GlyphRun>>,
}

#[derive(Default)]
struct Line {
    pieces: Vec<Piece>,
    above: f32,
    width: f32,
}

impl Line {
    fn push(&mut self, piece: Piece, ruby_height: f32) {
        self.width += piece.width;
        if piece.ruby.is_some() {
            self.above = ruby_height;
        }
        if let Some(last) = self.pieces.last_mut()
            && Rc::ptr_eq(&last.run, &piece.run)
            && last.range.end == piece.range.start
        {
            last.range.end = piece.range.end;
            last.width += piece.width;
        } else {
            self.pieces.push(piece);
        }
    }
}

pub(crate) struct Shaped {
    lines: Vec<Line>,
    line_height: f32,
    ascent: f32,
    slide: bool,
}

impl Shaped {
    pub fn count(&self) -> usize {
        self.lines.len()
    }
    pub fn width(&self, i: usize) -> f32 {
        self.lines[i].width
    }
    pub fn height(&self, i: usize) -> f32 {
        self.line_height + self.lines[i].above
    }

    fn fit(&mut self, add: f32, width: f32) -> &mut Line {
        let line = self.lines.last().unwrap();
        if !line.pieces.is_empty() && line.width + add > width {
            self.lines.push(Line::default());
        }
        self.lines.last_mut().unwrap()
    }

    fn place_word(&mut self, word: &mut Vec<Piece>, width: f32) -> Result<()> {
        let advance = word.iter().map(|p| p.width).sum::<f32>();
        let ruby_height = self.line_height * 0.47;
        if advance <= width {
            let line = self.fit(advance, width);
            for piece in word.drain(..) {
                line.push(piece, ruby_height);
            }
        } else {
            // A long ID or formula may have no Unicode line break. Keep each
            // glyph cluster (including combining marks) or ruby base intact.
            for piece in word.drain(..) {
                if piece.width > width && !self.slide {
                    return Err("一文字が用紙の描画幅を超えています。".into());
                }
                self.fit(piece.width, width).push(piece, ruby_height);
            }
        }
        Ok(())
    }

    fn wrap(&mut self, spans: &[Span], width: f32) -> Result<()> {
        // Break opportunities belong to the complete paragraph. A mark or a
        // link boundary on its own must not put closing punctuation on a new line.
        let text: String = spans.iter().map(|s| s.run.text.as_str()).collect();
        let mut breaks = linebreaks(&text).map(|(end, _)| end).peekable();
        let mut offset = 0;
        let mut word = Vec::new();
        for span in spans {
            let run = &span.run;
            let mut i = 0;
            while i < run.glyphs.len() {
                let end = if span.ruby.is_some() {
                    run.glyphs.len()
                } else {
                    let cluster = &run.glyphs[i].text_range;
                    i + run.glyphs[i..]
                        .iter()
                        .take_while(|g| g.text_range == *cluster)
                        .count()
                };
                let byte = offset + run.glyphs[end - 1].text_range.end;
                word.push(Piece {
                    run: run.clone(),
                    range: i..end,
                    width: run.advance(i..end),
                    ruby: span.ruby.clone(),
                });
                while let Some(at) = breaks.next_if(|&at| at <= byte) {
                    if at == byte {
                        self.place_word(&mut word, width)?;
                    }
                }
                i = end;
            }
            offset += run.text.len();
        }
        if !word.is_empty() {
            self.place_word(&mut word, width)?;
        }
        Ok(())
    }

    pub fn draw(&self, surface: &mut Surface<'_>, i: usize, left: f32, top: f32) {
        let line = &self.lines[i];
        let mut x = left;
        for piece in &line.pieces {
            piece.run.draw(
                surface,
                piece.range.clone(),
                x,
                top + line.above + self.ascent,
                piece.width,
            );
            x += piece.width;
        }
        let mut x = left;
        for piece in &line.pieces {
            if let Some(ruby) = &piece.ruby {
                let range = 0..ruby.glyphs.len();
                let width = ruby.advance(range.clone());
                ruby.draw(
                    surface,
                    range,
                    x + (piece.width - width) / 2.,
                    top + self.ascent * 0.47,
                    width,
                );
            }
            x += piece.width;
        }
    }
}

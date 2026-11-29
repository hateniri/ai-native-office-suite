use crate::{
    Result,
    native::{Layout, Metrics, Pdf},
};
use office_core::{Inline, InlineKind, InlineValue};
use std::{fmt::Write as _, rc::Rc};

#[derive(Clone, Copy)]
pub(crate) enum Face {
    Gothic,
    Mincho,
}
#[derive(Clone, Copy)]
pub(crate) struct Style {
    pub face: Face,
    pub size: f64,
    pub bold: bool,
}
impl Style {
    pub const fn gothic(size: f64, bold: bool) -> Self {
        Self {
            face: Face::Gothic,
            size,
            bold,
        }
    }
    pub const BODY: Self = Self {
        face: Face::Mincho,
        size: 11.0,
        bold: false,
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

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

pub(crate) struct Fonts {
    sans: &'static str,
    serif: &'static str,
}
impl Fonts {
    pub fn resolve(pdf: &Pdf) -> Result<Self> {
        let available = pdf.font_families()?;
        let choose = |names: [&'static str; 2]| {
            names.into_iter().find(|name| available.iter().any(|s| s == name)).ok_or_else(|| {
                format!("{} が見つかりません。Noto の日本語ゴシック・明朝（Linux は fonts-noto-cjk）を導入してください。", names[0])
            })
        };
        Ok(Self {
            sans: choose(["Noto Sans CJK JP", "Noto Sans JP"])?,
            serif: choose(["Noto Serif CJK JP", "Noto Serif JP"])?,
        })
    }
    fn markup(&self, content: &str, style: Style) -> String {
        let family = match style.face {
            Face::Gothic => self.sans,
            Face::Mincho => self.serif,
        };
        let size = (style.size * 1024.0).round() as u32;
        let weight = if style.bold { "bold" } else { "normal" };
        format!(
            r#"<span font_family="{family}" size="{size}" weight="{weight}" lang="ja" fallback="false" insert_hyphens="false">{content}</span>"#
        )
    }

    pub fn shape(&self, pdf: &Pdf, text: &Rich, style: Style, width: f64) -> Result<Rc<Shaped>> {
        let mut markup = String::new();
        let mut byte = 0;
        let mut readings = Vec::new();
        for run in &text.0 {
            let mut display = escape(&run.text);
            let start = byte;
            byte += run.text.len();
            if let Some(reading) = &run.reading
                && !reading.is_empty()
            {
                let small = Style {
                    size: style.size * 0.47,
                    bold: false,
                    ..style
                };
                let annotation = pdf.layout(&self.markup(&escape(reading), small), None)?;
                let base = pdf.layout(&self.markup(&display, style), None)?;
                let base_width = base.metrics(0).width;
                if base.count() == 1
                    && annotation.count() == 1
                    && base_width <= width
                    && annotation.metrics(0).width <= base_width
                    && !run.text.is_empty()
                {
                    display = format!("<span allow_breaks=\"false\">{display}</span>");
                    readings.push((i32::try_from(start)?, i32::try_from(byte)?, annotation));
                } else {
                    let note = format!("（{reading}）");
                    byte += note.len();
                    write!(display, "<small>{}</small>", escape(&note))?;
                }
            }
            for mark in &run.marks {
                let tag = match mark.as_str() {
                    "bold" => "b",
                    "italic" => "i",
                    "strike" => "s",
                    "underline" | "emphasis" => "u",
                    _ => continue,
                };
                display = format!("<{tag}>{display}</{tag}>");
            }
            markup.push_str(&display);
        }
        if markup.is_empty() {
            markup.push(' ');
        }
        let raw = pdf.layout(&self.markup(&markup, style), Some(width))?;
        let mut lines: Vec<_> = (0..raw.count())
            .map(|i| Line {
                metrics: raw.metrics(i),
                rubies: Vec::new(),
                above: 0.0,
            })
            .collect();
        for (start, end, ruby) in readings {
            let i = lines.partition_point(|line| line.metrics.end <= start);
            let line = lines
                .get_mut(i)
                .ok_or("ルビの親文字の位置を決定できません。")?;
            if start < line.metrics.start || end > line.metrics.end {
                return Err("ルビの親文字を1行に配置できません。".into());
            }
            let size = ruby.metrics(0);
            let x = (raw.x(i, start) + raw.x(i, end) - size.width) / 2.0;
            line.above = line.above.max(size.height);
            line.rubies.push((x, ruby));
        }
        Ok(Rc::new(Shaped { raw, lines }))
    }
}

struct Line {
    metrics: Metrics,
    rubies: Vec<(f64, Layout)>,
    above: f64,
}
pub(crate) struct Shaped {
    raw: Layout,
    lines: Vec<Line>,
}
impl Shaped {
    pub fn count(&self) -> usize {
        self.lines.len()
    }
    pub fn width(&self, i: usize) -> f64 {
        self.lines[i].metrics.width
    }
    pub fn height(&self, i: usize) -> f64 {
        let line = &self.lines[i];
        line.above + line.metrics.height + 1.5
    }
    pub fn draw(&self, pdf: &Pdf, i: usize, x: f64, top: f64) {
        let line = &self.lines[i];
        pdf.line(&self.raw, i, x, top + line.above + line.metrics.ascent);
        for (offset, ruby) in &line.rubies {
            pdf.line(ruby, 0, x + offset, top + ruby.metrics(0).ascent);
        }
    }
}

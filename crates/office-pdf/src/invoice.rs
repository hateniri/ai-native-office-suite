//! A4 invoice rendering with caller-supplied font and color profile.
use crate::{PdfOutput, Result};
use chrono::{Datelike, Timelike};
use krilla::{
    Data, SerializeSettings,
    configure::{Archival, ConfigurationBuilder, PdfVersion},
    geom::{PathBuilder, Point, Rect},
    metadata::{DateTime, Metadata},
    page::PageSettings,
    paint::Stroke,
    surface::Surface,
    text::{Font, TextDirection},
};
use office_core::{
    Document, Sheet,
    operations::{Evaluator, Problem},
};
use serde_json::Value;

const WIDTH: f32 = 210.0 * 72.0 / 25.4;
const HEIGHT: f32 = 297.0 * 72.0 / 25.4;
const MARGIN: f32 = 48.0;
const TABLE_WIDTH: f32 = WIDTH - 2.0 * MARGIN;
const SRGB_V4: &[u8] = include_bytes!("../assets/sRGB-v4.icc");

pub struct InvoiceAssets {
    pub japanese_font: Data,
    pub srgb_profile: Data,
}

impl InvoiceAssets {
    pub fn bundled() -> Self {
        Self {
            japanese_font: include_bytes!("../assets/NotoSansJP-Regular.otf")
                .as_slice()
                .into(),
            srgb_profile: SRGB_V4.into(),
        }
    }
}

fn metadata(document: &Document, output: PdfOutput<'_>) -> Result<Metadata> {
    let meta = document.meta();
    let mut info = Metadata::new()
        .title(meta.title.clone())
        .creator("office-pdf".into());
    let (subject, at) = match output {
        PdfOutput::Standard => return Ok(info.description(document.format().name().into())),
        PdfOutput::Archive => {
            let canonical = office_core::save(document, office_core::SaveMode::SingleText)?;
            let subject = format!(
                "document_id={} content_hash=sha256:{} source_created_at={} source_updated_at={}",
                document.id(),
                office_core::snapshot::digest(&canonical),
                meta.created_at.to_rfc3339(),
                meta.updated_at.to_rfc3339()
            );
            (subject, meta.updated_at.to_utc())
        }
        PdfOutput::Finalized(source) => (
            source.subject(document),
            chrono::DateTime::parse_from_rfc3339(source.finalized_at)?.to_utc(),
        ),
    };
    if !(0..=9999).contains(&at.year()) {
        return Err("保存用 PDF の日時が表現範囲を超えています。".into());
    }
    let date = DateTime::new(at.year() as u16)
        .month(at.month() as u8)
        .day(at.day() as u8)
        .hour(at.hour() as u8)
        .minute(at.minute() as u8)
        .second(at.second() as u8)
        .utc_offset_hour(0);
    if let Some(author) = &meta.created_by {
        info = info.authors(vec![author.clone()]);
    }
    Ok(info
        .description(subject)
        .language(meta.language.clone())
        .creation_date(date))
}

fn cell_text(value: std::result::Result<Value, Problem>) -> Result<String> {
    match value.map_err(|p| format!("krilla 請求書のセル {}: {}", p.location, p.message))? {
        Value::Null => Ok(String::new()),
        Value::String(s) => Ok(s),
        Value::Bool(b) => Ok(b.to_string()),
        Value::Number(n) => Ok(n.to_string()),
        _ => Err("krilla 請求書は構造化セルに対応していません。".into()),
    }
}

struct Typeface<'a> {
    font: Font,
    face: rustybuzz::Face<'a>,
}

impl Typeface<'_> {
    fn label(
        &self,
        surface: &mut Surface<'_>,
        start: Point,
        width: f32,
        size: f32,
        line: &str,
    ) -> Result<()> {
        if line.is_empty() {
            return Ok(());
        }
        if line.chars().any(char::is_control) {
            return Err("krilla 請求書の行に未対応の制御文字があります。".into());
        }
        let mut buffer = rustybuzz::UnicodeBuffer::new();
        buffer.push_str(line);
        buffer.guess_segment_properties();
        buffer.set_direction(rustybuzz::Direction::LeftToRight);
        let shaped = rustybuzz::shape(&self.face, &[], buffer);
        if shaped.glyph_infos().iter().any(|g| g.glyph_id == 0) {
            return Err("krilla 請求書で使用する字体に必要な字形がありません。".into());
        }
        let advance: f32 = shaped
            .glyph_positions()
            .iter()
            .map(|p| p.x_advance as f32)
            .sum();
        if advance * size / self.face.units_per_em() as f32 > width {
            return Err("krilla 請求書の文字列が描画幅を超えています。".into());
        }
        surface.draw_text(
            start,
            self.font.clone(),
            size,
            line,
            false,
            TextDirection::LeftToRight,
        );
        Ok(())
    }
}

struct InvoicePage<'a, 'font> {
    surface: Surface<'a>,
    typeface: &'a Typeface<'font>,
    y: f32,
}

impl InvoicePage<'_, '_> {
    fn row(&mut self, cells: &[String]) -> Result<()> {
        if cells.is_empty() {
            return Err("krilla 請求書の明細に列がありません。".into());
        }
        let width = TABLE_WIDTH / cells.len() as f32;
        let lines = cells
            .iter()
            .map(|c| c.lines().count())
            .max()
            .unwrap_or(1)
            .max(1);
        let height = 12.0 * lines as f32 + 10.0;
        if self.y + height > HEIGHT - MARGIN || width <= 8.0 {
            return Err("krilla 請求書が A4 縦 1 シート 1 ページの範囲を超えています。".into());
        }
        for (col, cell) in cells.iter().enumerate() {
            let x = MARGIN + width * col as f32;
            let mut border = PathBuilder::new();
            border.push_rect(Rect::from_ltrb(x, self.y, x + width, self.y + height).unwrap());
            self.surface.set_fill(None);
            self.surface.set_stroke(Some(Stroke {
                width: 0.5,
                ..Stroke::default()
            }));
            self.surface.draw_path(&border.finish().unwrap());
            self.surface.set_stroke(None);
            self.surface.set_fill(Some(Default::default()));
            for (n, line) in cell.lines().enumerate() {
                let start = Point::from_xy(x + 4.0, self.y + 14.0 + 12.0 * n as f32);
                self.typeface
                    .label(&mut self.surface, start, width - 8.0, 10.0, line)?;
            }
        }
        self.y += height;
        Ok(())
    }
}

fn invoice_book(document: &Document) -> Result<&office_core::SheetFile> {
    let Document::Sheet(book) = document else {
        return Err("krilla 経路は JSHEET の請求書専用です。".into());
    };
    let layout = match book.sheets.as_slice() {
        [Sheet::Table(_), Sheet::Layout(l)] | [Sheet::Layout(l), Sheet::Table(_)] => l,
        _ => return Err("krilla 請求書には明細表と帳票を各 1 シート指定してください。".into()),
    };
    if layout.name != "請求書"
        && !book
            .named_ranges
            .iter()
            .any(|r| matches!(r.name.as_str(), "登録番号" | "請求合計"))
    {
        return Err("krilla 経路は請求書の帳票専用です。".into());
    }
    if let Some(p) = &layout.grid.page
        && (p
            .size
            .as_ref()
            .is_some_and(|s| !s.eq_ignore_ascii_case("A4"))
            || p.orientation.as_deref().is_some_and(|s| s != "portrait")
            || p.extra.contains_key("margin_mm"))
    {
        return Err("krilla 請求書の用紙は A4 縦・既定余白に対応しています。".into());
    }
    Ok(book)
}

pub(super) fn render(
    document: &Document,
    assets: &InvoiceAssets,
    output: PdfOutput<'_>,
) -> Result<(Vec<u8>, usize)> {
    let book = invoice_book(document)?;
    // krilla 0.8.2 selects the RGB output intent by PDF version. Accept only
    // the exact v4 profile that its PDF 1.7 writer embeds.
    if assets.srgb_profile.as_ref() != SRGB_V4 {
        return Err(
            "krilla 請求書には同梱版の sRGB v4 ICC プロファイルを指定してください。".into(),
        );
    }
    let invalid_font = "krilla 請求書の字体を読み取れません。";
    let typeface = Typeface {
        face: rustybuzz::Face::from_slice(assets.japanese_font.as_ref(), 0).ok_or(invalid_font)?,
        font: Font::new(assets.japanese_font.clone(), 0).ok_or(invalid_font)?,
    };
    let archived = !matches!(output, PdfOutput::Standard);
    let mut config = ConfigurationBuilder::new().with_version(PdfVersion::Pdf17);
    if archived {
        config = config.with_archival_validator(Archival::A2_B);
    }
    let mut pdf = krilla::Document::new_with(SerializeSettings {
        configuration: config
            .finish()
            .map_err(|e| format!("krilla PDF の設定が不正です: {e:?}"))?,
        xmp_metadata: archived,
        enable_tagging: false,
        ..Default::default()
    });
    pdf.set_metadata(metadata(document, output)?);
    let mut eval = Evaluator::new(book);
    for sheet in &book.sheets {
        draw_sheet(&mut pdf, &typeface, &book.meta.title, sheet, &mut eval)?;
    }
    let bytes = pdf
        .finish()
        .map_err(|e| format!("krilla PDF の生成に失敗しました: {e:?}"))?;
    Ok((bytes, book.sheets.len()))
}

fn draw_sheet<'a>(
    pdf: &mut krilla::Document,
    typeface: &Typeface<'_>,
    title: &str,
    sheet: &'a Sheet,
    eval: &mut Evaluator<'a>,
) -> Result<()> {
    let mut page = pdf.start_page_with(PageSettings::from_wh(WIDTH, HEIGHT).unwrap());
    let mut grid = InvoicePage {
        surface: page.surface(),
        typeface,
        y: 117.0,
    };
    let name = match sheet {
        Sheet::Table(t) => &t.name,
        Sheet::Layout(l) => &l.name,
        Sheet::Unknown { .. } => unreachable!("invoice sheets validated above"),
    };
    typeface.label(
        &mut grid.surface,
        Point::from_xy(MARGIN, 65.0),
        TABLE_WIDTH,
        11.0,
        title,
    )?;
    typeface.label(
        &mut grid.surface,
        Point::from_xy(MARGIN, 99.0),
        TABLE_WIDTH,
        22.0,
        name,
    )?;
    match sheet {
        Sheet::Table(t) => {
            let headers = t
                .columns
                .iter()
                .map(crate::column_heading)
                .collect::<Vec<_>>();
            grid.row(&headers)?;
            for row in &t.rows {
                let cells = t
                    .columns
                    .iter()
                    .map(|c| cell_text(eval.table_cell(t, row, c)))
                    .collect::<Result<Vec<_>>>()?;
                grid.row(&cells)?;
            }
        }
        Sheet::Layout(l) => {
            grid.row(&["セル".into(), "内容".into()])?;
            for c in &l.cells {
                grid.row(&[c.reference.clone(), cell_text(eval.layout_cell(l, c))?])?;
            }
        }
        Sheet::Unknown { .. } => unreachable!("invoice sheets validated above"),
    }
    drop(grid);
    page.finish();
    Ok(())
}

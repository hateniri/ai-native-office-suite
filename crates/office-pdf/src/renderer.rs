//! PDF serialization and public metadata shared by all document formats.
use crate::{
    PdfOutput, Result, document, invoice,
    typography::{Fonts, Typeface},
};
use chrono::{Datelike, Timelike};
use krilla::{
    Data, SerializeSettings,
    configure::{Archival, ConfigurationBuilder, PdfVersion},
    metadata::{DateTime, Metadata},
};
use office_core::Document;

const SRGB_V4: &[u8] = include_bytes!("../assets/sRGB-v4.icc");

#[derive(Clone)]
pub struct PdfAssets {
    pub japanese_font: Data,
    pub srgb_profile: Data,
}

impl PdfAssets {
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

pub(super) fn render(
    document: &Document,
    assets: &PdfAssets,
    output: PdfOutput<'_>,
) -> Result<(Vec<u8>, usize)> {
    // krilla 0.8.2 selects the RGB output intent by PDF version. Accept only
    // the exact v4 profile that its PDF 1.7 writer embeds.
    if assets.srgb_profile.as_ref() != SRGB_V4 {
        return Err(
            "保存用の色設定には同梱版の sRGB v4 ICC プロファイルを指定してください。".into(),
        );
    }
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
    let regular = Typeface::new(&assets.japanese_font)?;
    let pages = if let Some(invoice) = invoice::plan(document, &regular)? {
        invoice.draw(&mut pdf, &regular)
    } else {
        let fonts = Fonts::new(regular);
        document::render(&mut pdf, &fonts, document)?
    };
    let bytes = pdf
        .finish()
        .map_err(|e| format!("krilla PDF の生成に失敗しました: {e:?}"))?;
    Ok((bytes, pages))
}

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
use std::{
    fs::File,
    io::{self, Read},
    path::Path,
};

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

    /// Check a configured file against the output intent embedded by krilla.
    pub fn validate_srgb_file(path: &Path) -> io::Result<()> {
        require_regular_file(&path.metadata()?)?;
        let mut options = File::options();
        options.read(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            // The path can be replaced with a FIFO between metadata and open.
            options.custom_flags(rustix::fs::OFlags::NONBLOCK.bits() as i32);
        }
        let file = options.open(path)?;
        let metadata = file.metadata()?;
        require_regular_file(&metadata)?;
        if metadata.len() > SRGB_V4.len() as u64 {
            return Err(profile_mismatch());
        }
        // Bound the read even if this regular file grows after the size check.
        let mut bytes = Vec::new();
        file.take(SRGB_V4.len() as u64 + 1)
            .read_to_end(&mut bytes)?;
        validate_srgb_profile(&bytes)
    }
}

fn require_regular_file(metadata: &std::fs::Metadata) -> io::Result<()> {
    if !metadata.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "通常の ICC ファイルを指定してください。",
        ));
    }
    Ok(())
}

fn profile_mismatch() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "保存用の色設定には同梱版の sRGB v4 ICC プロファイルを指定してください。",
    )
}

// krilla 0.8.2 selects the RGB output intent by PDF version. Accept only
// the exact v4 profile that its PDF 1.7 writer embeds.
fn validate_srgb_profile(bytes: &[u8]) -> io::Result<()> {
    if bytes != SRGB_V4 {
        return Err(profile_mismatch());
    }
    Ok(())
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
    validate_srgb_profile(assets.srgb_profile.as_ref())?;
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

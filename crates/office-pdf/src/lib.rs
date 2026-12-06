//! Searchable PDF export from the read-only office-core model.
#[cfg(feature = "legacy")]
mod archive;
#[cfg(feature = "legacy")]
mod content;
mod invoice;
#[cfg(feature = "legacy")]
mod layout;
#[cfg(feature = "legacy")]
mod native;
#[cfg(feature = "legacy")]
mod text;

use office_core::{Document, Format, Id};
use std::{fs, io::Write, path::Path, str::FromStr};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
pub use invoice::InvoiceAssets;

fn column_heading(column: &office_core::Column) -> String {
    let mut label = column.name.clone();
    if let Some(currency) = &column.currency {
        label.push_str(&format!(" ({currency})"));
    }
    if let Some(formula) = &column.formula {
        label.push('\n');
        label.push_str(formula);
    }
    label
}

pub struct ArchiveSource<'a> {
    pub revision: u64,
    pub content_hash: &'a str,
    pub finalized_id: Id,
    pub finalized_at: &'a str,
}

impl ArchiveSource<'_> {
    fn subject(&self, document: &Document) -> String {
        format!(
            "document_id={} revision={} content_hash={} finalized_id={} finalized_at={} source_created_at={} source_updated_at={}",
            document.id(),
            self.revision,
            self.content_hash,
            self.finalized_id,
            self.finalized_at,
            document.meta().created_at.to_rfc3339(),
            document.meta().updated_at.to_rfc3339()
        )
    }
}

#[derive(Clone, Copy)]
pub enum PdfOutput<'a> {
    Standard,
    /// Standalone PDF/A export. Only an approved workflow supplies a finalization identity.
    Archive,
    Finalized(&'a ArchiveSource<'a>),
}

#[cfg_attr(feature = "legacy", derive(Default))]
pub enum Backend {
    #[cfg(feature = "legacy")]
    #[default]
    Legacy,
    Krilla(InvoiceAssets),
}

#[cfg(not(feature = "legacy"))]
impl Default for Backend {
    fn default() -> Self {
        Self::Krilla(InvoiceAssets::bundled())
    }
}

impl FromStr for Backend {
    type Err = &'static str;
    fn from_str(name: &str) -> std::result::Result<Self, Self::Err> {
        match name {
            "krilla" => Ok(Self::Krilla(InvoiceAssets::bundled())),
            #[cfg(feature = "legacy")]
            "legacy" => Ok(Self::Legacy),
            #[cfg(not(feature = "legacy"))]
            "legacy" => Err("このビルドに legacy PDF 経路は含まれていません。"),
            _ => Err("PDF 経路には legacy または krilla を指定してください。"),
        }
    }
}

impl Backend {
    pub fn render(&self, document: &Document, output: PdfOutput<'_>) -> Result<(Vec<u8>, usize)> {
        match self {
            Self::Krilla(assets) => invoice::render(document, assets, output),
            #[cfg(feature = "legacy")]
            Self::Legacy => match output {
                PdfOutput::Standard => render_pdf(document, document.format().name(), None),
                PdfOutput::Finalized(source) => archive::render_archive(document, source),
                PdfOutput::Archive => {
                    Err("単独の保存用出力には krilla 経路を指定してください。".into())
                }
            },
        }
    }
}

/// Write an ordinary PDF to memory, returning the bytes and the number of pages.
pub fn render(document: &Document) -> Result<(Vec<u8>, usize)> {
    Backend::default().render(document, PdfOutput::Standard)
}

pub fn render_archive(document: &Document, source: &ArchiveSource<'_>) -> Result<(Vec<u8>, usize)> {
    Backend::default().render(document, PdfOutput::Finalized(source))
}

#[cfg(feature = "legacy")]
fn render_pdf(
    document: &Document,
    subject: &str,
    archived_at: Option<&str>,
) -> Result<(Vec<u8>, usize)> {
    let pdf = native::Pdf::new(&document.meta().title, subject)?;
    if let Some(at) = archived_at {
        pdf.set_archive_metadata(document.meta().created_by.as_deref(), at)?;
    }
    let fonts = text::Fonts::resolve(&pdf)?;
    let pages = content::render(&pdf, &fonts, document)?;
    Ok((pdf.finish()?, pages))
}

fn extension(path: &Path) -> &str {
    path.extension().and_then(|e| e.to_str()).unwrap_or("")
}

fn check_destination(input: &Path, output: &Path) -> Result<()> {
    let existing = match fs::metadata(output) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error.into()),
    };
    if !existing.is_file() {
        return Err("出力先には通常の PDF ファイルを指定してください。".into());
    }
    #[cfg(unix)]
    let same = {
        use std::os::unix::fs::MetadataExt;
        let source = fs::metadata(input)?;
        source.dev() == existing.dev() && source.ino() == existing.ino()
    };
    #[cfg(not(unix))]
    let same = fs::canonicalize(input)? == fs::canonicalize(output)?;
    if same {
        return Err("入力ファイルと出力先が同じファイルを指しています。".into());
    }
    Ok(())
}

/// Load and check the input, finish rendering, then atomically publish the output.
pub fn export(input: &Path, output: &Path) -> Result<usize> {
    export_with(input, output, &Backend::default(), PdfOutput::Standard)
}

pub fn export_with(
    input: &Path,
    output: &Path,
    backend: &Backend,
    kind: PdfOutput<'_>,
) -> Result<usize> {
    let expected = Format::from_extension(extension(input))
        .ok_or("入力に対応する拡張子は .jmd、.jsheet、.jslide です。")?;
    if !extension(output).eq_ignore_ascii_case("pdf") {
        return Err("出力には .pdf のファイル名を指定してください。".into());
    }
    check_destination(input, output)?;
    let bytes = fs::read(input).map_err(|e| format!("{}: {e}", input.display()))?;
    let document = office_core::load(&bytes)?;
    if document.format() != expected {
        return Err(format!(
            "拡張子 .{} と内容の形式 {} が一致しません。",
            expected.name(),
            document.format().name()
        )
        .into());
    }
    let (pdf, pages) = backend.render(&document, kind)?;
    let directory = output
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut temp = tempfile::NamedTempFile::new_in(directory)?;
    temp.write_all(&pdf)?;
    temp.as_file().sync_all()?;
    temp.persist(output)?;
    Ok(pages)
}

//! Searchable PDF export from the read-only office-core model.
mod archive;
mod content;
mod layout;
mod native;
mod text;

use office_core::{Document, Format};
use std::{fs, io::Write, path::Path};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
pub use archive::{ArchiveSource, render_archive};

/// Write an ordinary PDF to memory, returning the bytes and the number of pages.
pub fn render(document: &Document) -> Result<(Vec<u8>, usize)> {
    render_pdf(document, document.format().name(), None)
}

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
    let (pdf, pages) = render(&document)?;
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

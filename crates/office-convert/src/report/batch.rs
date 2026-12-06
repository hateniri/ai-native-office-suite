use super::{Artifacts, BatchReport, FileReport, ReportSheet, Structure, html};
use crate::{Error, Result, convert, semantic};
use office_core::{Document, SaveMode, Sheet};
use serde::Serialize;
use std::{
    fs::{self, File},
    io::{self, BufWriter, Read, Write},
    path::{Path, PathBuf},
};

const STAGING_PREFIX: &str = ".xlsx2report-";

fn is_report(directory: &Path) -> bool {
    let page = directory.join("report.html");
    let mut prefix = [0; html::SIGNATURE.len()];
    directory.join("report.json").is_file()
        && page.is_file()
        && File::open(page)
            .and_then(|mut f| f.read_exact(&mut prefix))
            .is_ok()
        && prefix == html::SIGNATURE.as_bytes()
}

fn collect(directory: &Path, relative: &Path, files: &mut Vec<PathBuf>) -> io::Result<()> {
    for entry in fs::read_dir(directory.join(relative))? {
        let entry = entry?;
        let path = relative.join(entry.file_name());
        let kind = entry.file_type()?;
        if kind.is_dir() {
            // A previous or concurrent run can have its output inside the inputs.
            if !entry
                .file_name()
                .as_encoded_bytes()
                .starts_with(STAGING_PREFIX.as_bytes())
                && !is_report(&entry.path())
            {
                collect(directory, &path, files)?;
            }
        } else if kind.is_file() || (kind.is_symlink() && entry.path().is_file()) {
            files.push(path);
        }
    }
    Ok(())
}

struct Prepared {
    jsheet: Vec<u8>,
    schema_bytes: Vec<u8>,
    check: convert::Report,
    structure: Structure,
    sheets: Vec<ReportSheet>,
}

fn prepare(path: &Path) -> Result<Prepared> {
    let file = File::open(path)?;
    if file.metadata()?.len() == 0 {
        return Err(Error::new("入力ファイルが空です。"));
    }
    let (book, digest) = convert::read_with_digest(file)?;
    let converted = convert::to_jsheet(&book, digest).map_err(|mut error| {
        error.warnings.extend_from_slice(&book.warnings);
        error
    })?;
    let schema = semantic::extract_schema(&book).map_err(|mut error| {
        error.warnings.extend_from_slice(&converted.report.warnings);
        error
    })?;
    let schema_bytes = schema.to_bytes()?;
    let structure = Structure::from_book(&book);
    drop(book);
    let sheets = converted
        .sheet_file
        .sheets
        .iter()
        .zip(schema.sheets)
        .map(|(sheet, schema)| {
            let Sheet::Layout(layout) = sheet else {
                unreachable!("the converter produces layout sheets")
            };
            ReportSheet {
                name: layout.name.clone(),
                schema,
            }
        })
        .collect();
    let jsheet = office_core::save(&Document::Sheet(converted.sheet_file), SaveMode::SingleText)
        .map_err(|error| Error {
            message: error.to_string(),
            warnings: converted.report.warnings.clone(),
        })?;
    Ok(Prepared {
        jsheet,
        schema_bytes,
        check: converted.report,
        structure,
        sheets,
    })
}

fn write_json(path: &Path, value: &impl Serialize) -> io::Result<()> {
    let mut output = BufWriter::new(File::create(path)?);
    serde_json::to_writer_pretty(&mut output, value)?;
    writeln!(output)?;
    output.flush()
}

fn process(root: &Path, relative: &Path, staging: &Path, ordinal: usize) -> io::Result<FileReport> {
    let input = relative
        .to_string_lossy()
        .replace(std::path::MAIN_SEPARATOR, "/");
    if !relative
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("xlsx"))
    {
        return Ok(FileReport::failed(
            input,
            "unsupported_format",
            Error::new("対応する入力形式は .xlsx です。"),
        ));
    }
    let prepared = match prepare(&root.join(relative)) {
        Ok(prepared) => prepared,
        Err(error) => return Ok(FileReport::failed(input, "conversion_failed", error)),
    };
    // Relative artifact IDs are independent of absolute paths and cannot collide
    // when cached and original inputs have the same basename.
    let directory = format!("files/{ordinal:04}");
    fs::create_dir_all(staging.join(&directory))?;
    let artifacts = Artifacts {
        jsheet: format!("{directory}/workbook.jsheet"),
        schema: format!("{directory}/schema.json"),
        checks: format!("{directory}/checks.json"),
    };
    fs::write(staging.join(&artifacts.jsheet), prepared.jsheet)?;
    fs::write(staging.join(&artifacts.schema), prepared.schema_bytes)?;
    write_json(&staging.join(&artifacts.checks), &prepared.check)?;
    Ok(FileReport::success(
        input,
        artifacts,
        prepared.structure,
        prepared.sheets,
        prepared.check,
    ))
}

/// Write the complete batch into a new or empty output directory. A bad input
/// becomes a file result. A destination I/O failure prevents publication.
pub fn generate(input: &Path, output: &Path) -> io::Result<()> {
    let metadata = fs::metadata(input)?;
    let mut files = Vec::new();
    let root = if metadata.is_dir() {
        collect(input, Path::new(""), &mut files)?;
        files.sort();
        input
    } else if metadata.is_file() {
        files.push(PathBuf::from(
            input
                .file_name()
                .ok_or_else(|| io::Error::other("入力ファイル名が必要です。"))?,
        ));
        input.parent().unwrap_or(Path::new(""))
    } else {
        return Err(io::Error::other(
            "入力にはファイルまたはフォルダを指定してください。",
        ));
    };
    if output.try_exists()?
        && (!output.is_dir()
            || fs::read_dir(output)?.next().is_some()
            || output.canonicalize()? == input.canonicalize()?)
    {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            format!(
                "新規または空の出力フォルダを指定してください: {}",
                output.display()
            ),
        ));
    }
    let parent = output
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(parent)?;
    // Snapshot the inputs before staging, including when output is inside input.
    // Publish the entire bundle together, so artifact paths always resolve.
    let staging = tempfile::Builder::new()
        .prefix(STAGING_PREFIX)
        .tempdir_in(parent)?;
    let mut reports = Vec::with_capacity(files.len());
    for (index, relative) in files.iter().enumerate() {
        reports.push(process(root, relative, staging.path(), index + 1)?);
    }
    let report = BatchReport::new(reports);
    write_json(&staging.path().join("report.json"), &report)?;
    fs::write(staging.path().join("report.html"), html::render(&report))?;
    fs::rename(staging.path(), output)
}

use crate::{Result, render_pdf};
use office_core::{Document, Id};
use std::{
    env, fs, io,
    path::PathBuf,
    process::{Command, Stdio},
};

pub struct ArchiveSource<'a> {
    pub revision: u64,
    pub content_hash: &'a str,
    pub finalized_id: Id,
    pub finalized_at: &'a str,
}

// The interpreter reads only our rendered PDF, fixed PostScript and local sRGB profile.
// Source identity goes through Cairo's PDF string encoder, never through PostScript.
const OUTPUT_INTENT: &str = r#"[/_objdef {OfficeICC} /type /stream /OBJ pdfmark
[{OfficeICC} << /N 3 >> /PUT pdfmark
[{OfficeICC} (srgb.icc) (r) file /PUT pdfmark
[/_objdef {OfficeIntent} /type /dict /OBJ pdfmark
[{OfficeIntent} << /Type /OutputIntent /S /GTS_PDFA1
 /OutputConditionIdentifier (sRGB) /DestOutputProfile {OfficeICC} >> /PUT pdfmark
[{Catalog} << /OutputIntents [{OfficeIntent}] >> /PUT pdfmark
"#;

pub fn render_archive(document: &Document, source: &ArchiveSource<'_>) -> Result<(Vec<u8>, usize)> {
    let subject = format!(
        "document_id={} revision={} content_hash={} finalized_id={} finalized_at={} source_created_at={} source_updated_at={}",
        document.id(),
        source.revision,
        source.content_hash,
        source.finalized_id,
        source.finalized_at,
        document.meta().created_at.to_rfc3339(),
        document.meta().updated_at.to_rfc3339()
    );
    let (input, pages) = render_pdf(document, &subject, Some(source.finalized_at))?;
    let dir = tempfile::tempdir()?;
    fs::write(dir.path().join("input.pdf"), input)?;
    fs::write(dir.path().join("intent.ps"), OUTPUT_INTENT)?;
    let profile = env::var_os("OFFICE_PDFA_SRGB_ICC")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/usr/share/color/icc/ghostscript/srgb.icc"));
    let icc = fs::read(&profile)
        .map_err(|e| format!("sRGB ICC プロファイル {}: {e}", profile.display()))?;
    if icc.get(16..20) != Some(b"RGB ") || icc.get(36..40) != Some(b"acsp") {
        return Err("RGB の ICC プロファイルを読み取れません。".into());
    }
    fs::write(dir.path().join("srgb.icc"), icc)?;
    let args = [
        "-q",
        "-dSAFER",
        "-dBATCH",
        "-dNOPAUSE",
        "-sDEVICE=pdfwrite",
        "-dPDFA=2",
        "-dPDFACompatibilityPolicy=2",
        "-sColorConversionStrategy=RGB",
        "-dWriteObjStms=false",
        "-dEmbedAllFonts=true",
        "-dSubsetFonts=true",
        "--permit-file-read=srgb.icc",
        "-sOutputFile=archive.pdf",
        "-f",
        "intent.ps",
        "input.pdf",
    ];
    let run = |cmd: &mut Command| {
        cmd.current_dir(dir.path())
            .args(args)
            .stdin(Stdio::null())
            .output()
    };
    let output = match run(&mut Command::new("gs")) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            run(Command::new("python3").args(["-I", "-c", include_str!("ghostscript.py")]))?
        }
        other => other?,
    };
    if !output.status.success() {
        return Err(format!(
            "PDF/A 変換に失敗しました ({}): {} {}",
            output.status,
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        )
        .into());
    }
    let bytes = fs::read(dir.path().join("archive.pdf"))?;
    if !bytes.starts_with(b"%PDF-") {
        return Err("変換結果の PDF を読み取れません。".into());
    }
    Ok((bytes, pages))
}

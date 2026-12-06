use lopdf::{Dictionary, Document as Pdf, Object, decode_text_string};
use office_pdf::{Backend, InvoiceAssets, PdfOutput};
use serde_json::{Value, json};
use std::{fs, path::Path, process::Command};

const INVOICE: &[u8] = include_bytes!("../../../tests/fixtures/invoice.jsheet");
const EXPECTED: [&str; 2] = [
    "十一月分 点検業務請求書 明細 品目 数量 単価 (JPY) 税率区分 金額 (JPY) = 数量 * 単価 現場点検 3 120000 10% 360000 交通費 1 18400 10% 18400",
    "十一月分 点検業務請求書 請求書 セル 内容 A1 御請求書 A3 378400",
];

fn render(source: &[u8], kind: PdfOutput<'_>) -> Vec<u8> {
    let doc = office_core::load(source).unwrap();
    let backend = Backend::Krilla(InvoiceAssets::bundled());
    let (bytes, pages) = backend.render(&doc, kind).unwrap();
    assert_eq!(pages, 2);
    bytes
}

fn text(bytes: &[u8]) -> Vec<String> {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("read.pdf");
    fs::write(&path, bytes).unwrap();
    let result = Command::new("python3")
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/read_pdf.py"))
        .arg(path)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let pages: Vec<String> = serde_json::from_slice(&result.stdout).unwrap();
    pages
        .iter()
        .map(|s| s.split_whitespace().collect::<Vec<_>>().join(" "))
        .collect()
}

#[test]
fn both_invoice_outputs_reproduce_the_two_reference_pages_byte_for_byte_on_repeat() {
    for kind in [PdfOutput::Standard, PdfOutput::Archive] {
        let bytes = render(INVOICE, kind);
        assert!(bytes == render(INVOICE, kind));
        assert_eq!(text(&bytes), EXPECTED);
        let pdf = Pdf::load_mem(&bytes).unwrap();
        let pages = pdf.get_pages();
        assert_eq!(pages.len(), 2);
        for id in pages.values() {
            let rect = pdf
                .get_dictionary(*id)
                .unwrap()
                .get(b"MediaBox")
                .unwrap()
                .as_array()
                .unwrap();
            let dims: Vec<_> = rect.iter().map(|v| v.as_float().unwrap()).collect();
            assert_eq!(&dims[..2], &[0., 0.]);
            assert!((dims[2] - 210. * 72. / 25.4).abs() < 0.01);
            assert!((dims[3] - 297. * 72. / 25.4).abs() < 0.01);
        }
    }
}

fn info(pdf: &Pdf) -> &Dictionary {
    pdf.trailer
        .get_deref(b"Info", pdf)
        .unwrap()
        .as_dict()
        .unwrap()
}

#[test]
fn ordinary_metadata_exposes_only_public_input() {
    let bytes = render(INVOICE, PdfOutput::Standard);
    let doc = Pdf::load_mem(&bytes).unwrap();
    let info = info(&doc);
    assert_eq!(
        decode_text_string(info.get(b"Title").unwrap()).unwrap(),
        "十一月分 点検業務請求書"
    );
    assert_eq!(
        decode_text_string(info.get(b"Subject").unwrap()).unwrap(),
        "jsheet"
    );
    assert_eq!(
        decode_text_string(info.get(b"Creator").unwrap()).unwrap(),
        "office-pdf"
    );
    for key in ["Author", "CreationDate", "ModDate", "Keywords"] {
        assert!(!info.has(key.as_bytes()));
    }
    let mut book: Value = serde_json::from_slice(INVOICE).unwrap();
    book["meta"]["created_by"] = json!("非公開の個人名");
    book["meta"]["ai_notes"] = json!("内部用のメモ");
    book["meta"]["source"] = json!({"path":"/private"});
    book["meta"]["updated_at"] = json!("2026-12-03T00:00:00Z");
    assert!(bytes == render(&serde_json::to_vec(&book).unwrap(), PdfOutput::Standard));
}

fn stream(pdf: &Pdf, dict: &Dictionary, key: &[u8]) -> Vec<u8> {
    dict.get_deref(key, pdf)
        .unwrap()
        .as_stream()
        .unwrap()
        .get_plain_content()
        .unwrap()
}

fn first_dict<'a>(pdf: &'a Pdf, dict: &'a Dictionary, key: &[u8]) -> &'a Dictionary {
    let values = dict.get_deref(key, pdf).unwrap().as_array().unwrap();
    assert_eq!(values.len(), 1);
    pdf.dereference(&values[0]).unwrap().1.as_dict().unwrap()
}

#[test]
fn archive_embeds_the_selected_profile_fonts_cmaps_and_pdfa_xmp() {
    let bytes = render(INVOICE, PdfOutput::Archive);
    let pdf = Pdf::load_mem(&bytes).unwrap();
    let catalog = pdf.catalog().unwrap();
    let xmp = String::from_utf8(stream(&pdf, catalog, b"Metadata")).unwrap();
    assert!(xmp.contains("<pdfaid:part>2</pdfaid:part>"));
    assert!(xmp.contains("<pdfaid:conformance>B</pdfaid:conformance>"));
    let intent = first_dict(&pdf, catalog, b"OutputIntents");
    assert_eq!(
        intent.get(b"S").and_then(Object::as_name).unwrap(),
        b"GTS_PDFA1"
    );
    assert_eq!(
        stream(&pdf, intent, b"DestOutputProfile"),
        InvoiceAssets::bundled().srgb_profile.as_ref()
    );
    for id in pdf.get_pages().values() {
        let fonts = pdf.get_page_fonts(*id).unwrap();
        assert!(!fonts.is_empty());
        for font in fonts.values() {
            let cmap = String::from_utf8(stream(&pdf, font, b"ToUnicode")).unwrap();
            assert!(cmap.contains("beginbfchar") || cmap.contains("beginbfrange"));
            let cid = first_dict(&pdf, font, b"DescendantFonts");
            let descriptor = cid
                .get_deref(b"FontDescriptor", &pdf)
                .unwrap()
                .as_dict()
                .unwrap();
            assert!(!stream(&pdf, descriptor, b"FontFile3").is_empty());
        }
    }
}

#[test]
fn archive_identity_and_changed_evaluator_results_follow_the_supplied_document() {
    let mut book: Value = serde_json::from_slice(INVOICE).unwrap();
    let qty = book["sheets"][0]["columns"][1]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    book["sheets"][0]["rows"][0]["cells"][qty] = json!(4);
    let source = serde_json::to_vec(&book).unwrap();
    let doc = office_core::load(&source).unwrap();
    let canonical = office_core::save(&doc, office_core::SaveMode::SingleText).unwrap();
    let hash = format!("sha256:{}", office_core::snapshot::digest(&canonical));
    let finalized = office_pdf::ArchiveSource {
        revision: 7,
        content_hash: &hash,
        finalized_id: office_core::Id::generate().unwrap(),
        finalized_at: "2026-12-03T01:02:03Z",
    };
    let kind = PdfOutput::Finalized(&finalized);
    let bytes = render(&source, kind);
    assert!(bytes == render(&source, kind));
    let pdf = Pdf::load_mem(&bytes).unwrap();
    let subject = decode_text_string(info(&pdf).get(b"Subject").unwrap()).unwrap();
    assert_eq!(
        subject,
        format!(
            "document_id={} revision=7 content_hash={} finalized_id={} finalized_at={} source_created_at={} source_updated_at={}",
            doc.id(),
            hash,
            finalized.finalized_id,
            finalized.finalized_at,
            doc.meta().created_at.to_rfc3339(),
            doc.meta().updated_at.to_rfc3339()
        )
    );
    let pages = text(&bytes);
    assert!(pages[0].contains("現場点検 4 120000 10% 480000"));
    assert!(pages[1].ends_with("A3 498400"));
}

#[test]
fn unsupported_inputs_and_invalid_assets_fail_without_publishing_an_output() {
    let dir = tempfile::tempdir().unwrap();
    let output = dir.path().join("existing.pdf");
    fs::write(&output, b"previous").unwrap();
    let cli = env!("CARGO_BIN_EXE_office-pdf");
    let weekly =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/weekly-report.jmd");
    let err = Command::new(cli)
        .args(["--backend", "legacy"])
        .arg(weekly)
        .arg(&output)
        .output()
        .unwrap();
    assert!(!err.status.success());
    assert!(String::from_utf8_lossy(&err.stderr).contains("legacy PDF 経路は廃止"));
    assert_eq!(fs::read(&output).unwrap(), b"previous");
    let missing_glyph = dir.path().join("missing-glyph.jsheet");
    let book = std::str::from_utf8(INVOICE)
        .unwrap()
        .replace("現場点検", "字形の検査🧪");
    fs::write(&missing_glyph, book).unwrap();
    let err = Command::new(cli)
        .args(["--backend", "krilla"])
        .arg(missing_glyph)
        .arg(&output)
        .output()
        .unwrap();
    assert!(!err.status.success());
    assert!(String::from_utf8_lossy(&err.stderr).contains("字形"));
    assert_eq!(fs::read(&output).unwrap(), b"previous");
    let doc = office_core::load(INVOICE).unwrap();
    for (assets, reason) in [
        (
            InvoiceAssets {
                japanese_font: vec![0].into(),
                ..InvoiceAssets::bundled()
            },
            "字体",
        ),
        (
            InvoiceAssets {
                srgb_profile: vec![0].into(),
                ..InvoiceAssets::bundled()
            },
            "ICC",
        ),
    ] {
        assert!(
            Backend::Krilla(assets)
                .render(&doc, PdfOutput::Archive)
                .unwrap_err()
                .to_string()
                .contains(reason)
        );
    }
    let mut book: Value = serde_json::from_slice(INVOICE).unwrap();
    book["sheets"][0]["columns"][4]["formula"] = json!("= UNKNOWN(1)");
    let doc = office_core::load(&serde_json::to_vec(&book).unwrap()).unwrap();
    let (bytes, pages) = Backend::default()
        .render(&doc, PdfOutput::Standard)
        .unwrap();
    assert!(pages >= 2);
    assert!(text(&bytes).join("").contains("未評価"));
}

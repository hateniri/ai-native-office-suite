use super::{
    DOC, SHEET, SLIDES,
    measure::{Sample, memory},
};
use office_core::{
    CellEdit, CellTarget, CellValue, Document, FileEdit, Sheet, SlideField, SlideTextEdit,
    TextEdit, TextPart, load, snapshot::digest,
};
use office_web::{Editor, SaveRequest};
use serde_json::json;
use std::fs;

fn edit(doc: &Document, text: String) -> FileEdit {
    match doc {
        Document::Doc(d) => FileEdit::Block(TextEdit {
            block_id: d.blocks[0].id().unwrap(),
            inline_path: vec![0],
            part: TextPart::Text,
            text,
        }),
        Document::Sheet(s) => {
            let Sheet::Layout(table) = &s.sheets[0] else {
                panic!("expected layout")
            };
            FileEdit::Cell(CellEdit {
                sheet_id: table.id,
                target: CellTarget::Layout {
                    reference: "A1".into(),
                },
                value: CellValue::Text(text),
            })
        }
        Document::Slides(d) => FileEdit::Slide(SlideTextEdit {
            slide_id: d.slides[0].id,
            field: SlideField::Title,
            text,
        }),
    }
}

fn cycle(extension: &str, seed: &[u8]) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(format!("sample.{extension}"));
    fs::write(&path, seed).unwrap();
    let id = load(seed).unwrap().id();
    let mut previous = seed.to_vec();
    let mut baseline = (0, 0);
    let mut midpoint = 0;
    for n in 1..=100 {
        let sample = Sample::begin(extension, "repeat", 0);
        let next = format!("確認{n:03}");
        let (editor, view) = Editor::open_with_view(&path).unwrap();
        assert_eq!(view.revision, digest(&previous));
        let doc = load(&previous).unwrap();
        let request = SaveRequest {
            base_revision: view.revision,
            edits: vec![edit(&doc, next.clone())],
        };
        let saved = editor.save(&request).unwrap();
        drop(editor);
        let bytes = fs::read(&path).unwrap();
        let fresh = load(&bytes).unwrap();
        assert_eq!(id, fresh.id());
        match &fresh {
            Document::Doc(d) => {
                assert_eq!(office_core::operations::block_text(&d.blocks[0]), next);
                assert_eq!(d.blocks.len(), 1);
            }
            Document::Sheet(s) => {
                let Sheet::Layout(table) = &s.sheets[0] else {
                    panic!("expected layout")
                };
                assert_eq!(table.cells[0].value, next);
                assert_eq!(table.cells[1].value, 2);
            }
            Document::Slides(s) => assert_eq!(s.slides[0].title.as_deref(), Some(next.as_str())),
        }
        let reopened = Editor::open(&path).unwrap().get().unwrap();
        assert_eq!(reopened.revision, digest(&bytes));
        assert_eq!(reopened.revision, saved.revision);
        assert_eq!(reopened.content_hash, saved.content_hash);
        let pdf_bytes = if n % 10 == 0 {
            let (pdf, pages) = office_pdf::render(&fresh).unwrap();
            assert!(
                pdf.starts_with(b"%PDF-") && pages > 0 && pdf.trim_ascii_end().ends_with(b"%%EOF")
            );
            pdf.len()
        } else {
            0
        };
        assert_eq!(fs::read(&path).unwrap(), bytes);
        let leftovers = fs::read_dir(dir.path())
            .unwrap()
            .filter(|f| f.as_ref().unwrap().path() != path)
            .count();
        let rss = memory("VmRSS:");
        let fd = fs::read_dir("/proc/self/fd").unwrap().count();
        sample.finish(bytes.len()+pdf_bytes,json!({"iteration":n,"rss_bytes":rss,"fds":fd,"pdf_bytes":pdf_bytes,"leftovers":leftovers}));
        assert_eq!(leftovers, 0);
        match n {
            10 => baseline = (rss, fd),
            50 => midpoint = rss,
            100 => {
                assert!(
                    rss * 100 <= baseline.0 * 120 && rss <= baseline.0 + 32_000_000,
                    "RSS {} -> {}",
                    baseline.0,
                    rss
                );
                assert!(rss <= midpoint + 8_000_000, "RSS {midpoint} -> {rss}");
                assert!(fd <= baseline.1 + 2);
            }
            _ => (),
        }
        previous = bytes;
    }
}

#[test]
fn jmd() {
    cycle("jmd", DOC);
}
#[test]
fn jsheet() {
    cycle("jsheet", SHEET);
}
#[test]
fn jslide() {
    cycle("jslide", SLIDES);
}

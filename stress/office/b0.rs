//! The B-0 pilot uses the existing feature-gated nextest adapter.
use super::measure::{Sample, memory};
use office_core::{
    CellEdit, CellTarget, CellValue, Document, FileEdit, Id, Sheet, SlideField, SlideTextEdit,
    TextEdit, TextPart, edit_file, load, snapshot::digest,
};
use office_web::{Editor, SaveRequest};
use serde_json::json;
use std::{env, fs, path::PathBuf, process::Command};

fn id(n: usize) -> Id {
    format!("01KBY40000{n:016}").parse().unwrap()
}

const REPLACEMENT: &str = "更新後の配送計画";

fn edits(ext: &str) -> Vec<FileEdit> {
    match ext {
        "jsheet" => (0..10)
            .map(|i| {
                FileEdit::Cell(CellEdit {
                    sheet_id: id(2),
                    target: CellTarget::Table {
                        row_id: id(1000 + i),
                        column_id: id(100),
                    },
                    value: CellValue::Number((100 + i).to_string()),
                })
            })
            .collect(),
        "jslide" => vec![FileEdit::Slide(SlideTextEdit {
            slide_id: id(100),
            field: SlideField::Title,
            text: REPLACEMENT.into(),
        })],
        "jmd" => vec![FileEdit::Block(TextEdit {
            block_id: id(100),
            inline_path: vec![0],
            part: TextPart::Text,
            text: REPLACEMENT.into(),
        })],
        _ => unreachable!(),
    }
}

// Linux clear_refs=5 resets the process high-water mark to its current RSS.
// A previous phase's transient allocations must not count as the next peak.
pub(super) fn start(name: &str, phase: &'static str) -> (Sample, u64) {
    fs::write("/proc/self/clear_refs", b"5\n").unwrap();
    let rss = memory("VmRSS:");
    (Sample::begin(name, phase, 0), rss)
}

fn check_edit(doc: &Document, scale: usize) {
    match doc {
        Document::Sheet(book) => {
            let Sheet::Table(t) = &book.sheets[0] else {
                panic!("not a table")
            };
            assert_eq!((t.columns.len(), t.rows.len()), (20, scale * 100));
            assert_eq!(t.columns.iter().filter(|c| c.is_computed()).count(), 2);
            for (i, row) in t.rows.iter().take(10).enumerate() {
                assert_eq!(row.cells[&id(100).to_string()], 100 + i);
            }
            // Spot-check both computed columns outside the timed regions.
            let mut eval = office_core::operations::Evaluator::new(book);
            let row = &t.rows[0];
            let value = |i: usize| row.cells[&id(100 + i).to_string()].as_i64().unwrap();
            let expected = (value(0) + value(1) - value(2)) * value(3);
            let total: i64 = t
                .rows
                .iter()
                .skip(1)
                .map(|r| r.cells[&id(100).to_string()].as_i64().unwrap())
                .sum();
            let math = eval.table_cell(t, row, &t.columns[18]).unwrap();
            assert_eq!(math.as_f64().unwrap() * 2., expected as f64);
            assert_eq!(
                eval.table_cell(t, row, &t.columns[19]).unwrap().as_i64(),
                Some(total)
            );
        }
        Document::Slides(d) => {
            assert_eq!(d.slides.len(), scale);
            assert_eq!(d.slides[0].title.as_deref(), Some(REPLACEMENT));
            assert_eq!(doc.package().unwrap().files.len(), scale);
            for page in &d.slides {
                let items = &page.blocks[0].items;
                assert_eq!(items.len(), 3);
                assert!(
                    matches!(&items[1], office_core::Block::Known(b) if b.kind == office_core::BlockKind::Divider)
                );
                assert!(d.image_asset(&items[2]).is_some());
            }
        }
        Document::Doc(d) => {
            assert_eq!(
                office_core::operations::block_text(&d.blocks[0]),
                REPLACEMENT
            );
            let assets = &doc.package().unwrap().files;
            assert_eq!(assets.len(), 4);
            for data in assets.values() {
                assert_eq!(&data[16..24], &[0, 0, 15, 160, 0, 0, 11, 184]);
            }
        }
    }
}

pub(super) fn measure(name: &str) {
    let (ext, scale) = name.split_once('_').unwrap();
    let scale: usize = scale.parse().unwrap();
    let input = PathBuf::from(env::var_os("B0_INPUTS").unwrap()).join(format!("{name}.{ext}"));
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(input.file_name().unwrap());
    let input_bytes = fs::copy(&input, &path).unwrap() as usize;
    let output = dir.path().join("output.pdf");

    let (sample, rss) = start(name, "open");
    let (editor, view) = Editor::open_with_view(&path).unwrap();
    sample.finish(
        input_bytes,
        json!({"start_rss_bytes":rss,"revision":view.revision}),
    );
    let bytes = fs::read(&path).unwrap();
    assert_eq!(digest(&bytes), view.revision);
    let request = SaveRequest {
        base_revision: view.revision.clone(),
        edits: edits(ext),
    };
    drop(view);

    let (sample, rss) = start(name, "edit");
    let preview = edit_file(&bytes, &request.edits)
        .unwrap()
        .expect("edit changed nothing");
    sample.finish(
        preview.len(),
        json!({"start_rss_bytes":rss, "edits":request.edits.len()}),
    );
    let expected = digest(&preview);
    assert_ne!(request.base_revision, expected);
    drop((preview, bytes));

    let (sample, rss) = start(name, "save");
    let saved = editor.save(&request).unwrap();
    let written = path.metadata().unwrap().len() as usize;
    sample.finish(
        written,
        json!({"start_rss_bytes":rss,"revision":saved.revision}),
    );
    assert_eq!(saved.revision, expected);
    let hash = saved.content_hash.clone();
    drop(saved);
    drop(editor);

    let (sample, rss) = start(name, "reload");
    let (_, reopened) = Editor::open_with_view(&path).unwrap();
    assert_eq!(reopened.revision, expected);
    assert_eq!(reopened.content_hash, hash);
    assert_eq!(path.metadata().unwrap().len() as usize, written);
    sample.finish(
        written,
        json!({"start_rss_bytes":rss,"revision":reopened.revision}),
    );
    drop(reopened);

    let (sample, rss) = start(name, "pdf");
    let doc = load(&fs::read(&path).unwrap()).unwrap();
    let (pdf, pages) = office_pdf::render(&doc).unwrap();
    fs::write(&output, &pdf).unwrap();
    sample.finish(pdf.len(), json!({"start_rss_bytes":rss,"pages":pages}));
    assert!(pdf.starts_with(b"%PDF-") && pdf.trim_ascii_end().ends_with(b"%%EOF") && pages > 0);
    check_edit(&doc, scale);
    assert_eq!(digest(&fs::read(&path).unwrap()), expected);

    // Inspect the actual file outside the five measured regions.
    let inspect = |cmd: &str, args: &[&str]| {
        let result = Command::new(cmd)
            .args(args)
            .arg(&output)
            .env("LC_ALL", "C")
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{cmd}: {}",
            String::from_utf8_lossy(&result.stderr)
        );
        String::from_utf8(result.stdout).unwrap()
    };
    let info = inspect("pdfinfo", &[]);
    let actual_pages: usize = info
        .lines()
        .find_map(|l| l.strip_prefix("Pages:"))
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    assert_eq!(actual_pages, pages);
    let images = inspect("pdfimages", &["-list"]);
    let image_pages: Vec<usize> = images
        .lines()
        .filter(|s| s.split_whitespace().nth(2) == Some("image"))
        .map(|s| s.split_whitespace().next().unwrap().parse().unwrap())
        .collect();
    let alt_labels = if ext == "jmd" {
        let result = Command::new("pdftotext")
            .arg(&output)
            .arg("-")
            .output()
            .unwrap();
        assert!(result.status.success());
        let text = String::from_utf8(result.stdout).unwrap();
        (1..=4)
            .filter(|i| text.contains(&format!("配送図{i}")))
            .count()
    } else {
        0
    };
    let assets: std::collections::BTreeMap<_, _> = doc
        .package()
        .into_iter()
        .flat_map(|p| &p.files)
        .map(|(k, v)| (k, digest(v)))
        .collect();
    assert_eq!(digest(&fs::read(input).unwrap()), request.base_revision);
    let check = json!({"assets":assets,"alt_labels":alt_labels,"case":name,"pages":actual_pages,"images":image_pages.len(),
        "image_pages":image_pages,"input_sha256":request.base_revision,"saved_sha256":expected,
        "pdf_sha256":digest(&pdf),"content_hash":hash});
    let audit = PathBuf::from(env::var_os("B0_AUDIT").unwrap());
    fs::write(audit.join(format!("{name}.json")), check.to_string()).unwrap();
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 2);
    dir.close().unwrap();
}

macro_rules! pilots {
    ($($name:ident),+) => { $(#[test] fn $name(){measure(stringify!($name));})+ };
}
pilots!(jsheet_10, jsheet_50, jslide_10, jslide_50, jmd_10, jmd_50);

use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};
use tempfile::{TempDir, tempdir};

const REPORT: &str = include_str!("../../../tests/fixtures/weekly-report.jmd");
const INVOICE: &str = include_str!("../../../tests/fixtures/invoice.jsheet");
const PROPOSAL: &str = include_str!("../../../tests/fixtures/proposal.jslide");

fn cli(input: &Path, output: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_office-pdf"))
        .arg(input)
        .arg(output)
        .output()
        .unwrap()
}

fn generate(dir: &TempDir, name: &str, content: &str) -> PathBuf {
    let source = dir.path().join(name);
    let pdf = source.with_extension("pdf");
    fs::write(&source, content).unwrap();
    let result = cli(&source, &pdf);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(fs::read(&source).unwrap(), content.as_bytes());
    assert!(fs::read(&pdf).unwrap().starts_with(b"%PDF-1.7"));
    pdf
}

fn pages(pdf: &Path) -> Vec<String> {
    let reader = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/read_pdf.py");
    let result = Command::new("python3")
        .arg(reader)
        .arg(pdf)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    serde_json::from_slice(&result.stdout).unwrap()
}

fn contains(page: &str, strings: &[&str]) {
    // Independently positioned glyphs and table columns can add whitespace.
    let compact: String = page.split_whitespace().collect();
    for s in strings {
        assert!(
            compact.contains(&s.split_whitespace().collect::<String>()),
            "missing {s:?} in {page}"
        );
    }
}

#[test]
fn report_has_searchable_title_sections_list_table_and_ruby() {
    let dir = tempdir().unwrap();
    let pdf = generate(&dir, "weekly-report.jmd", REPORT);
    let text = pages(&pdf);
    assert_eq!(text.len(), 1);
    contains(
        &text[0],
        &[
            "開発チーム週次報告",
            "点検アプリの進捗",
            "点検の入力時間を短縮しました。",
            "てんけん",
            "次週の作業",
            "端末ごとの計測値を確認する",
            "担当者へ連絡する",
            "作業",
            "担当",
            "計測",
            "田中",
            "集計",
            "佐藤",
            "点検開始 → 計測 → 保存",
            "次回の比較は同じ端末で実施します。",
        ],
    );
}

#[test]
fn invoice_has_both_sheets_cell_coordinates_and_calculated_amounts() {
    let dir = tempdir().unwrap();
    let pdf = generate(&dir, "invoice.jsheet", INVOICE);
    let text = pages(&pdf);
    assert_eq!(text.len(), 2);
    contains(
        &text[0],
        &[
            "十一月分 点検業務請求書",
            "明細",
            "数量",
            "単価",
            "金額",
            "現場点検",
            "交通費",
            "120000",
            "18400",
            "= 数量 * 単価",
            "360000",
        ],
    );
    contains(&text[1], &["請求書", "A1", "御請求書", "A3", "378400"]);
    assert!(!text[0].contains("未評価"));
}

#[test]
fn slides_have_distinct_pages_and_no_speaker_notes() {
    let dir = tempdir().unwrap();
    let pdf = generate(&dir, "proposal.jslide", PROPOSAL);
    let text = pages(&pdf);
    assert_eq!(text.len(), 2);
    contains(
        &text[0],
        &[
            "点検アプリ導入提案",
            "現場で試す",
            "初週は二つの現場で試します。",
            "点検",
            "てんけん",
        ],
    );
    contains(&text[1], &["次の判断"]);
    assert!(!text[0].contains("次の判断"));
    assert!(!text[1].contains("現場で試す"));
    for secret in ["現場責任者", "改善案"] {
        assert!(!text.join("").contains(secret));
    }
}

#[test]
fn document_info_is_public_and_output_is_reproducible() {
    let dir = tempdir().unwrap();
    for (name, source) in [
        ("report.jmd", REPORT),
        ("invoice.jsheet", INVOICE),
        ("slides.jslide", PROPOSAL),
    ] {
        let doc = office_core::load(source.as_bytes()).unwrap();
        let pdf = generate(&dir, name, source);
        let first = fs::read(&pdf).unwrap();
        let pdf = lopdf::Document::load_mem(&first).unwrap();
        let info = pdf
            .trailer
            .get_deref(b"Info", &pdf)
            .unwrap()
            .as_dict()
            .unwrap();
        for (key, expected) in [
            ("Title", doc.meta().title.as_str()),
            ("Subject", doc.format().name()),
            ("Creator", "office-pdf"),
        ] {
            assert_eq!(
                lopdf::decode_text_string(info.get(key.as_bytes()).unwrap()).unwrap(),
                expected
            );
        }
        for key in ["Author", "CreationDate", "ModDate", "Keywords", "Producer"] {
            assert!(!info.has(key.as_bytes()), "unexpected {key}");
        }
        let second = generate(&dir, name, source);
        assert!(
            first == fs::read(second).unwrap(),
            "different bytes for {name}"
        );
    }
    let mut deck: Value = serde_json::from_str(PROPOSAL).unwrap();
    deck["meta"]["ai_notes"] = json!("社内用の指示");
    deck["meta"]["created_by"] = json!("Private user");
    deck["meta"]["source"] = json!({"path":"/private/path"});
    deck["slides"][0]["notes"] = json!("新しい非公開ノート");
    deck["slides"][0]["notes_blocks"][0]["content"][0]["text"] = json!("配布前の質問");
    let changed = generate(&dir, "different.JSLIDE", &deck.to_string());
    assert!(fs::read(changed).unwrap() == fs::read(dir.path().join("slides.pdf")).unwrap());
}

fn jmd(body: &str) -> String {
    let front = REPORT.split_once("\n---\n").unwrap().0;
    format!("{front}\n---\n\n{body}\n")
}

#[test]
fn page_settings_font_roles_and_vertical_fallback() {
    let dir = tempdir().unwrap();
    let doc = jmd("本文 < 3 & 4 > 2\n{.gothic}\n\n# 章の名前\n{.mincho}\n\n{山|ながいよみかた}");
    let doc = doc.replace(
        "writing_mode: horizontal",
        "writing_mode: vertical\npage:\n  size: A5\n  orientation: landscape",
    );
    let pdf = generate(&dir, "vertical.jmd", &doc);
    let text = pages(&pdf);
    assert_eq!(text.len(), 1);
    contains(
        &text[0],
        &[
            "縦書き指定の文書を横書きで出力",
            "本文 < 3 & 4 > 2",
            "章の名前",
            "山",
            "ながいよみかた",
        ],
    );
    let bytes = fs::read(pdf).unwrap();
    let objects = String::from_utf8_lossy(&bytes);
    let media: Vec<f64> = objects
        .split_once("/MediaBox")
        .unwrap()
        .1
        .split_once('[')
        .unwrap()
        .1
        .split_once(']')
        .unwrap()
        .0
        .split_whitespace()
        .map(|s| s.parse().unwrap())
        .collect();
    assert!((media[2] - 210.0 * 72.0 / 25.4).abs() < 0.01);
    assert!((media[3] - 148.0 * 72.0 / 25.4).abs() < 0.01);
    // Only the heading requests bold Mincho.
    assert!(objects.lines().any(|line| line.contains("/BaseFont")
        && line.contains("NotoSerif")
        && line.contains("Bold")));
    let future = doc.replace("  size: A5", "  size: A5\n  margin_mm: auto");
    assert!(fs::read(generate(&dir, "future.jmd", &future)).unwrap() == bytes);
    let margin = doc.replace("  size: A5", "  size: A5\n  margin_mm: 20");
    assert!(fs::read(generate(&dir, "margin.jmd", &margin)).unwrap() != bytes);
}

#[test]
fn overflowing_rows_repeat_headers_and_preserve_the_last_text() {
    let dir = tempdir().unwrap();
    let mut book: Value = serde_json::from_str(INVOICE).unwrap();
    book["sheets"].as_array_mut().unwrap().truncate(1);
    let table = &mut book["sheets"][0];
    let template = table["rows"][0].clone();
    let key = table["columns"][0]["id"].as_str().unwrap().to_owned();
    let rows = table["rows"].as_array_mut().unwrap();
    rows.clear();
    for i in 0..85 {
        let mut row = template.clone();
        row["id"] = json!(office_core::Id::generate().unwrap());
        row["cells"][&key] = json!(format!("品番{i:03}"));
        rows.push(row);
    }
    rows.last_mut().unwrap()["cells"][&key] =
        json!(format!("{}長いセルの末尾", "一行\n".repeat(80)));
    let pdf = generate(&dir, "long.jsheet", &book.to_string());
    let text = pages(&pdf);
    assert!(text.len() >= 4);
    for page in &text {
        contains(page, &["品目", "数量"]);
    }
    let all = text.join("\n");
    for i in 0..84 {
        contains(&all, &[&format!("品番{i:03}")]);
    }
    contains(text.last().unwrap(), &["長いセルの末尾"]);
}

#[test]
fn wide_sheets_keep_the_row_label_and_all_columns() {
    let dir = tempdir().unwrap();
    let mut book: Value = serde_json::from_str(INVOICE).unwrap();
    book["sheets"].as_array_mut().unwrap().truncate(1);
    let table = &mut book["sheets"][0];
    table["rows"].as_array_mut().unwrap().truncate(1);
    for i in 0..9 {
        let id = office_core::Id::generate().unwrap().to_string();
        table["columns"].as_array_mut().unwrap().push(json!({
            "id": id, "name": format!("分類{i}"), "type": "text"
        }));
        table["rows"][0]["cells"][&id] = json!(format!("明細値{i}"));
    }
    let pdf = generate(&dir, "wide.jsheet", &book.to_string());
    let text = pages(&pdf).join("\n");
    assert!(text.matches("現場点検").count() > 1);
    for i in 0..9 {
        contains(&text, &[&format!("分類{i}"), &format!("明細値{i}")]);
    }
}

#[test]
fn numeric_cell_keeps_the_saved_decimal_digits() {
    let dir = tempdir().unwrap();
    let mut book: Value = serde_json::from_str(INVOICE).unwrap();
    book["sheets"].as_array_mut().unwrap().remove(0);
    let decimal = "900719925474099312345678.0000000000000007";
    book["sheets"][0]["cells"][1]["value"] = serde_json::from_str(decimal).unwrap();
    let pdf = generate(&dir, "decimal.jsheet", &book.to_string());
    contains(&pages(&pdf)[0], &["A3", decimal]);
}

#[test]
fn slide_tables_keep_direct_and_nested_cell_text_on_the_same_slide() {
    let dir = tempdir().unwrap();
    let mut deck: Value = serde_json::from_str(PROPOSAL).unwrap();
    let id = || office_core::Id::generate().unwrap();
    let heading = json!({"id": id(), "type": "heading", "attrs": {"level": 2},
        "content": [{"t": "text", "text": "結果"}]});
    let cells = json!([
        {"id": id(), "type": "table_cell", "content": [{"t": "text", "text": "項目"}]},
        {"id": id(), "type": "table_cell", "children": [heading]}
    ]);
    let row =
        json!({"id": id(), "type": "table_row", "attrs": {"header": true}, "children": cells});
    let table = json!({"id": id(), "type": "table", "children": [row]});
    let long = json!({"id": id(), "type": "paragraph", "content": [
        {"t": "text", "text": format!("{}最後の段落", "長い行\n".repeat(32))}
    ]});
    deck["slides"][1]["blocks"] = json!([{"role": "body", "items": [table, long]}]);
    let pdf = generate(&dir, "table.jslide", &deck.to_string());
    let text = pages(&pdf);
    assert_eq!(text.len(), 2);
    contains(&text[1], &["項目", "結果", "最後の段落"]);
}

#[test]
fn cli_errors_preserve_source_and_previous_output() {
    let dir = tempdir().unwrap();
    let output = dir.path().join("writing.pdf");
    fs::write(&output, b"previous output").unwrap();
    for (name, bytes, reason) in [
        ("wrong.jmd", INVOICE, "一致しません"),
        ("unknown.txt", REPORT, "拡張子"),
        ("broken.jslide", "{", "line 1, column 1"),
        (
            "size.jmd",
            &jmd("段落").replace("language: ja-JP", "language: ja-JP\npage: {size: invalid}"),
            "用紙",
        ),
    ] {
        let input = dir.path().join(name);
        fs::write(&input, bytes).unwrap();
        let result = cli(&input, &output);
        assert!(!result.status.success());
        let message = String::from_utf8_lossy(&result.stderr);
        assert!(message.contains(reason), "{message}");
        assert_eq!(fs::read(&input).unwrap(), bytes.as_bytes());
        assert_eq!(fs::read(&output).unwrap(), b"previous output");
    }
    let source = dir.path().join("source.jmd");
    fs::write(&source, REPORT).unwrap();
    assert!(!cli(&source, &source).status.success());
    assert_eq!(fs::read(&source).unwrap(), REPORT.as_bytes());
}

#[cfg(unix)]
#[test]
fn output_aliases_are_rejected_before_writing() {
    let dir = tempdir().unwrap();
    let source = dir.path().join("source.jmd");
    fs::write(&source, REPORT).unwrap();
    for (name, hard_link) in [("hard.pdf", true), ("soft.pdf", false)] {
        let alias = dir.path().join(name);
        if hard_link {
            fs::hard_link(&source, &alias).unwrap();
        } else {
            std::os::unix::fs::symlink(&source, &alias).unwrap();
        }
        let result = cli(&source, &alias);
        assert!(!result.status.success());
        assert!(String::from_utf8_lossy(&result.stderr).contains("同じファイル"));
        assert_eq!(fs::read(&source).unwrap(), REPORT.as_bytes());
        assert_eq!(fs::read(alias).unwrap(), REPORT.as_bytes());
    }
}

#[test]
fn archive_embeds_source_identity_output_intent_and_searchable_japanese() {
    let input = REPORT.replace(
        "language: ja-JP",
        "language: ja-JP\ncreated_by: user:archive-author",
    );
    let doc = office_core::load(input.as_bytes()).unwrap();
    let finalized_id = office_core::Id::generate().unwrap();
    let canonical = office_core::save(&doc, office_core::SaveMode::SingleText).unwrap();
    let hash = format!("sha256:{}", office_core::snapshot::digest(&canonical));
    let (bytes, count) = office_pdf::render_archive(
        &doc,
        &office_pdf::ArchiveSource {
            revision: 3,
            content_hash: &hash,
            finalized_id,
            finalized_at: "2026-11-29T16:00:00Z",
        },
    )
    .unwrap();
    let raw = String::from_utf8_lossy(&bytes);
    for marker in [
        "/OutputIntents",
        "/DestOutputProfile",
        "/FontFile",
        "/ToUnicode",
        "pdfaid:part",
        "pdfaid:conformance",
        &hash,
        "user:archive-author",
        "source_created_at=2026-11-23T09:00:00+09:00",
        "revision=3",
        &finalized_id.to_string(),
    ] {
        assert!(raw.contains(marker), "missing {marker}");
    }
    let dir = tempdir().unwrap();
    let artifact = dir.path().join("archive.pdf");
    fs::write(&artifact, bytes).unwrap();
    let text = pages(&artifact);
    assert_eq!(text.len(), count);
    contains(&text[0], &["開発チーム週次報告", "次週の作業"]);
}

#[test]
fn standalone_archives_keep_searchable_pages_and_source_identity_without_an_approval() {
    let dir = tempdir().unwrap();
    for (name, source) in [
        ("weekly.jmd", REPORT),
        ("invoice.jsheet", INVOICE),
        ("proposal.jslide", PROPOSAL),
    ] {
        let standard = generate(&dir, name, source);
        let input = dir.path().join(name);
        let archive = dir.path().join("standalone.pdf");
        let run = Command::new(env!("CARGO_BIN_EXE_office-pdf"))
            .arg("--archive")
            .arg(&input)
            .arg(&archive)
            .output()
            .unwrap();
        assert!(
            run.status.success(),
            "{}",
            String::from_utf8_lossy(&run.stderr)
        );
        assert_eq!(pages(&standard), pages(&archive));
        let model = office_core::load(source.as_bytes()).unwrap();
        let canonical = office_core::save(&model, office_core::SaveMode::SingleText).unwrap();
        let pdf = lopdf::Document::load(archive).unwrap();
        let info = pdf
            .trailer
            .get_deref(b"Info", &pdf)
            .unwrap()
            .as_dict()
            .unwrap();
        assert_eq!(
            lopdf::decode_text_string(info.get(b"Subject").unwrap()).unwrap(),
            format!(
                "document_id={} content_hash=sha256:{} source_created_at={} source_updated_at={}",
                model.id(),
                office_core::snapshot::digest(&canonical),
                model.meta().created_at.to_rfc3339(),
                model.meta().updated_at.to_rfc3339()
            )
        );
        assert!(pdf.catalog().unwrap().has(b"OutputIntents"));
        assert!(!info.has(b"Producer"));
    }
}

#[test]
fn full_cjk_glyphs_survive_in_prose_and_invoice_cells() {
    let dir = tempdir().unwrap();
    let source = jmd("# 東と东\n\n龘・燊・业\n\n龘・燊・业\n{.gothic}");
    let prose = generate(&dir, "names.jmd", &source);
    let text = pages(&prose);
    contains(&text[0], &["東と东", "龘・燊・业"]);
    assert_eq!(text[0].matches("龘・燊・业").count(), 2);
    let invoice = generate(
        &dir,
        "names.jsheet",
        &INVOICE.replace("現場点検", "燊の点検"),
    );
    contains(&pages(&invoice)[0], &["燊の点検", "360000"]);
}

#[test]
fn japanese_line_breaks_respect_brackets_across_formatting_boundaries() {
    let dir = tempdir().unwrap();
    let input = jmd("あいうえお甲**」**\n\nかきくけこ「**乙**").replace(
        "language: ja-JP",
        "language: ja-JP\npage: {size: A6, margin_mm: 40.5}",
    );
    let pdf = generate(&dir, "brackets.jmd", &input);
    let text = pages(&pdf).join("\n");
    let lines: Vec<_> = text
        .lines()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    for pair in [["あいうえお", "甲」"], ["かきくけこ", "「乙"]] {
        assert!(lines.windows(2).any(|w| w == pair), "{text}");
    }
}

use office_core::{Block, DocFile, Document, TextEdit, TextPart, edit_jmd_text, load};
const REPORT: &[u8] = include_bytes!("../../../tests/fixtures/weekly-report.jmd");

fn doc(input: &[u8]) -> DocFile {
    let Document::Doc(doc) = load(input).unwrap() else {
        panic!()
    };
    doc
}
fn text(block: &Block, inline_path: &[usize], value: &str) -> TextEdit {
    TextEdit {
        block_id: block.id().unwrap(),
        inline_path: inline_path.into(),
        part: TextPart::Text,
        text: value.into(),
    }
}

#[test]
fn heading_list_and_rich_paragraph_edits_keep_their_structure() {
    let original = doc(REPORT);
    let mut ruby = text(&original.blocks[1], &[0], "検査");
    ruby.part = TextPart::RubyBase;
    let item = &original.blocks[4].children()[0].children()[0];
    let output = edit_jmd_text(
        &original,
        &[
            text(&original.blocks[0], &[0], "今週の進捗"),
            text(item, &[0], "端末を再確認"),
            ruby,
        ],
    )
    .unwrap()
    .unwrap();
    let reopened = doc(&output);
    assert_eq!(reopened.blocks.len(), original.blocks.len());
    assert_eq!(reopened.blocks[1].id(), original.blocks[1].id());
    assert_eq!(
        reopened.blocks[4].children()[0].children()[0].id(),
        item.id()
    );
    let written = std::str::from_utf8(&output).unwrap();
    for word in [
        "# 今週の進捗",
        "- 端末を再確認",
        "{検査|てんけん}",
        "{{ref:table:作業分担}}",
        "audience=",
    ] {
        assert!(written.contains(word), "{word}");
    }
}

#[test]
fn plain_text_edits_can_include_literal_markdown_and_newlines() {
    let original = doc(REPORT);
    let output = edit_jmd_text(
        &original,
        &[text(
            &original.blocks[0],
            &[0],
            "進捗 *A* と [確認]\n二行目",
        )],
    )
    .unwrap()
    .unwrap();
    assert_eq!(original.blocks[0].id(), doc(&output).blocks[0].id());
}

#[test]
fn guards_reject_unsupported_edits_as_a_batch() {
    let original = doc(REPORT);
    let first = || text(&original.blocks[0], &[0], "次週");
    for invalid in [
        text(&original.blocks[1], &[0], "ルビを平坦化"),
        text(&original.blocks[4], &[0], "リスト全体"),
        text(&original.blocks[0], &[99], "不明"),
        first(),
    ] {
        assert!(edit_jmd_text(&original, &[first(), invalid]).is_err());
    }
    let mut invalid_ruby = text(&original.blocks[1], &[0], "検査}");
    invalid_ruby.part = TextPart::RubyBase;
    assert!(edit_jmd_text(&original, &[invalid_ruby]).is_err());
    assert!(
        edit_jmd_text(
            &original,
            &[text(&original.blocks[0], &[0], "点検アプリの進捗")]
        )
        .unwrap()
        .is_none()
    );
}

#[test]
fn empty_headings_and_list_items_can_be_filled_without_changing_their_ids() {
    let (front, _) = std::str::from_utf8(REPORT)
        .unwrap()
        .split_once("\n---\n")
        .unwrap();
    let original = doc(format!("{front}\n---\n\n#\n\n-\n\n{{{{ref:figure:図}}}}\n").as_bytes());
    let item = &original.blocks[1].children()[0];
    let bytes = edit_jmd_text(
        &original,
        &[
            text(&original.blocks[0], &[0], "表題"),
            text(item, &[0], "項目"),
            text(&original.blocks[2], &[1], "を参照"),
        ],
    )
    .unwrap()
    .unwrap();
    let reread = doc(&bytes);
    assert_eq!(reread.blocks[0].id(), original.blocks[0].id());
    assert_eq!(reread.blocks[1].children()[0].id(), item.id());
    let output = std::str::from_utf8(&bytes).unwrap();
    for expected in ["# 表題", "- 項目", "{{ref:figure:図}}を参照"] {
        assert!(output.contains(expected));
    }
}

#[test]
fn editing_a_link_label_preserves_its_marks_destination_title_and_nearby_raw_html() {
    use office_core::{InlineKind, InlineValue};
    let (front, _) = std::str::from_utf8(REPORT)
        .unwrap()
        .split_once("\n---\n")
        .unwrap();
    let input = format!(
        "{front}\n---\n\n[**資料**](https://example.invalid/guide \"手順書\") と <kbd>Enter</kbd>\n"
    );
    let original = doc(input.as_bytes());
    let bytes = edit_jmd_text(&original, &[text(&original.blocks[0], &[0, 0], "改訂資料")])
        .unwrap()
        .unwrap();
    let reopened = doc(&bytes);
    let Block::Known(block) = &reopened.blocks[0] else {
        panic!()
    };
    let link = &block.content[0];
    let InlineKind::Known(InlineValue::Link { href, content }) = &link.kind else {
        panic!()
    };
    assert_eq!(href, "https://example.invalid/guide");
    assert_eq!(link.extra["title"], "手順書");
    assert!(
        matches!(&content[0].kind, InlineKind::Known(InlineValue::Text{text,marks}) if text == "改訂資料" && marks == &["bold"])
    );
    assert!(
        std::str::from_utf8(&bytes)
            .unwrap()
            .contains("<kbd>Enter</kbd>")
    );
}

#[test]
fn saved_punctuation_comes_back_as_one_editable_run() {
    let source = include_bytes!("../../office-web/samples/report.jmd");
    let content = |bytes: &[u8]| match load(bytes).unwrap() {
        Document::Doc(doc) => serde_json::to_value(doc.blocks).unwrap(),
        _ => unreachable!(),
    };
    let before = content(source);
    let last = before.as_array().unwrap().last().unwrap().clone();
    let text = "会議は13:30〜14:00、資料は[A-1] *最新*版 (v2.0) です。{{ref:x}} {a|b} <c> a_b #1";
    let edits: Vec<office_core::FileEdit> = serde_json::from_value(serde_json::json!([
        {"block_id": last["id"], "inline_path": [0], "text": text}
    ]))
    .unwrap();
    let saved = office_core::edit_file(source, &edits).unwrap().unwrap();
    let after = content(&saved);
    let content = &after.as_array().unwrap().last().unwrap()["content"];
    assert_eq!(*content, serde_json::json!([{"t":"text","text":text}]));
}

use office_core::{
    Block, BlockKind, Document, Format, InlineKind, InlineValue, SaveMode, Sheet, content_hash,
    load, migrate, save, validate,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::io::{Cursor, Write};
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

const REPORT: &[u8] = include_bytes!("../../../tests/fixtures/weekly-report.jmd");
const INVOICE: &[u8] = include_bytes!("../../../tests/fixtures/invoice.jsheet");
const PROPOSAL: &[u8] = include_bytes!("../../../tests/fixtures/proposal.jslide");

fn canonical(doc: &Document) -> Vec<u8> {
    save(doc, SaveMode::SingleText).unwrap()
}
fn round_trip(input: &[u8]) -> Document {
    let doc = load(input).unwrap();
    let first = canonical(&doc);
    let reopened = load(&first).unwrap();
    let second = canonical(&reopened);
    assert_eq!(
        String::from_utf8(first.clone()).unwrap(),
        String::from_utf8(second).unwrap()
    );
    assert!(!first.ends_with(b"\n\n") && first.ends_with(b"\n"));
    assert_eq!(
        content_hash(&reopened).unwrap().as_slice(),
        Sha256::digest(first).as_slice()
    );
    assert_eq!(
        content_hash(&load(input).unwrap()).unwrap(),
        content_hash(&reopened).unwrap()
    );
    reopened
}
fn json(input: &[u8]) -> Value {
    serde_json::from_slice(input).unwrap()
}
fn bytes(value: &Value) -> Vec<u8> {
    serde_json::to_vec_pretty(value).unwrap()
}
fn jmd(body: &str) -> String {
    let (front, _) = std::str::from_utf8(REPORT)
        .unwrap()
        .split_once("\n---\n")
        .unwrap();
    format!("{front}\n---\n\n{body}\n")
}
fn doc_blocks(doc: &Document) -> &[Block] {
    let Document::Doc(doc) = doc else { panic!() };
    &doc.blocks
}
fn known(block: &Block) -> &office_core::KnownBlock {
    let Block::Known(b) = block else {
        panic!("{block:?}")
    };
    b
}

#[test]
fn report_round_trips_through_editable_blocks() {
    let doc = round_trip(REPORT);
    assert_eq!(doc.format(), Format::Jmd);
    let b = doc_blocks(&doc);
    let kinds: Vec<_> = b.iter().map(|b| known(b).kind).collect();
    assert_eq!(
        kinds,
        [
            BlockKind::Heading,
            BlockKind::Paragraph,
            BlockKind::Callout,
            BlockKind::Heading,
            BlockKind::List,
            BlockKind::Table,
            BlockKind::Quote,
            BlockKind::Code,
            BlockKind::Paragraph,
            BlockKind::Footnote
        ]
    );
    assert_eq!(known(&b[0]).attrs["anchor"], "progress");
    assert_eq!(known(&b[1]).attrs["audience"], "社内 関係者");
    assert!(known(&b[1]).content.iter().any(|i|matches!(&i.kind,InlineKind::Known(InlineValue::Ruby{base,ruby}) if base=="点検"&&ruby=="てんけん")));
    assert!(validate(&doc).is_empty());
}

#[test]
fn invoice_round_trip_keeps_definition_order_and_formula_nulls() {
    let doc = round_trip(INVOICE);
    let text = String::from_utf8(canonical(&doc)).unwrap();
    assert!(
        text.starts_with("{\n  \"format\": \"jsheet\",\n  \"format_version\": \"1.0\",\n  \"id\":")
    );
    let Document::Sheet(ref file) = doc else {
        panic!()
    };
    let Sheet::Table(ref table) = file.sheets[0] else {
        panic!()
    };
    assert_eq!(table.columns[4].formula.as_deref(), Some("= 数量 * 単価"));
    assert!(table.rows[0].cells[&table.columns[4].id.to_string()].is_null());
    assert!(validate(&doc).is_empty());
}

#[test]
fn proposal_round_trip_keeps_notes_and_roles() {
    let doc = round_trip(PROPOSAL);
    let Document::Slides(ref deck) = doc else {
        panic!()
    };
    assert_eq!(deck.slides.len(), 2);
    assert_eq!(deck.slides[0].blocks[0].role, "body");
    assert!(!deck.slides[0].notes_blocks.is_empty());
    assert_eq!(json(&canonical(&doc))["slides"][1]["notes"], "");
    assert!(validate(&doc).is_empty());
}

#[test]
fn published_block_schema_accepts_only_current_embed_shapes() {
    let schema = json(include_bytes!("../../../docs/schemas/office-file.json"));
    let validator = jsonschema::draft202012::new(&schema).unwrap();
    let mut deck = json(PROPOSAL);
    let asset = "assets/01J9Z3K7Q8M2N4P6R8T0V2X4Y6.png";
    for (kind, attrs, valid) in [
        ("embed", json!({"source": asset}), true),
        (
            "embed",
            json!({"source": asset, "caption": "計測結果"}),
            true,
        ),
        ("columns", json!({}), false),
        ("embed", json!({}), true),
        ("embed", json!({"sheet": "集計"}), false),
        (
            "embed",
            json!({"source": asset, "view": "range:A1:D8"}),
            false,
        ),
        ("embed", json!({"source": asset, "sheet": "集計"}), false),
        (
            "embed",
            json!({"source": "01J9Z3K7Q8M2N4P6R8T0V2X4Y6"}),
            false,
        ),
        ("embed", json!({"source": "../測定.png"}), false),
        ("embed", json!({"source": "assets/not-a-ulid.png"}), false),
        (
            "embed",
            json!({"source": format!("https://example.test/{asset}")}),
            false,
        ),
    ] {
        let block = &mut deck["slides"][0]["blocks"][0]["items"][0];
        block["type"] = json!(kind);
        block["attrs"] = attrs.clone();
        assert_eq!(validator.is_valid(&deck), valid, "{kind} {attrs}");
    }
    let block = &mut deck["slides"][0]["blocks"][0]["items"][0];
    block.as_object_mut().unwrap().remove("attrs");
    assert!(validator.is_valid(&deck));
}

#[test]
fn published_extensions_preserve_block_and_asset_constraints() {
    let schema = json(include_bytes!("../../../docs/schemas/office-file.json"));
    let validator = jsonschema::draft202012::new(&schema).unwrap();
    let id = "01J9Z3K7Q8M2N4P6R8T0V2X4Z8";
    let asset = "assets/01J9Z3K7Q8M2N4P6R8T0V2X4Y6.png";
    let embed = |attrs: Value| json!({"id": id, "type": "embed", "attrs": attrs});
    let extended_attrs = json!({"source": asset, "caption": "図", "x-plugin:style": [null, {}]});

    // Legacy blocks may still be readable even when they are not current output shapes.
    for (block, publishable, readable) in [
        (
            json!({"id": id, "type": "plugin.keiri.summary", "attrs": []}),
            true,
            true,
        ),
        (json!({"id": id, "type": "plugin.chart"}), true, true),
        (
            json!({"id": id, "type": "x-future", "content": {}}),
            true,
            true,
        ),
        (
            json!({"id": id, "type": "x-acme:badge", "children": null}),
            true,
            true,
        ),
        (embed(extended_attrs.clone()), true, true),
        (json!({"type": "plugin.keiri.summary"}), false, false),
        (json!({"id": "bad", "type": "x-acme:badge"}), false, false),
        (json!({"id": id, "x-name": "plugin.chart"}), false, false),
        (json!({"id": id, "type": 1, "x-name": true}), false, false),
        (
            json!({"id": id, "type": "heading", "attrs": {"level": "2", "x-level": 2}}),
            false,
            false,
        ),
        (
            json!({"id": id, "type": "embed", "attrs": extended_attrs, "content": {}}),
            false,
            false,
        ),
        (embed(json!({"x-source": asset})), false, true),
        (embed(json!({"source": 1, "x-url": asset})), false, true),
        (
            embed(json!({"source": "../figure.png", "x-tag": null})),
            false,
            true,
        ),
        (
            embed(json!({"source": asset, "caption": 1, "x-tag": null})),
            false,
            true,
        ),
        (
            embed(json!({"source": asset, "view": "range:A1:B2", "x-tag": null})),
            false,
            true,
        ),
        (json!({"id": id, "type": "chart"}), false, true),
        (json!({"id": id, "type": "keiri.summary"}), false, true),
        (json!({"id": id, "type": "plugin."}), false, false),
        (json!({"id": id, "type": "x-"}), false, false),
        (json!({"id": id, "type": "pluginXchart"}), false, true),
    ] {
        let quote =
            json!({"id": "01J9Z3K7Q8M2N4P6R8T0V2X4Z9", "type": "quote", "children": [&block]});
        for position in ["/slides/0/blocks/0/items/0", "/slides/0/notes_blocks/0"] {
            for item in [&block, &quote] {
                let mut deck = json(PROPOSAL);
                *deck.pointer_mut(position).unwrap() = item.clone();
                assert_eq!(validator.is_valid(&deck), publishable, "{position} {item}");
                assert_eq!(load(&bytes(&deck)).is_ok(), readable, "{position} {item}");
            }
        }
    }
}

const EXTENSION_TYPE_NAMES: &[(&str, bool)] = &[
    ("plugin.", false),
    ("x-", false),
    ("plugin..", false),
    ("x--", false),
    ("plugin. ", false),
    ("x-:", false),
    ("plugin.💼", false),
    ("x-_\u{0345}", false), // A combining mark with the Unicode Alphabetic property.
    ("plugin.keiri.summary", true),
    ("x-acme:badge", true),
    ("plugin.a", true),
    ("x-a", true),
    ("plugin..𠮷", true), // Supplementary-plane letter.
    ("x-:٣", true),       // Decimal number.
    ("plugin.Ⅷ", true),   // Letter number.
    ("x-²", true),        // Other number.
];

#[test]
fn schema_and_json_decode_require_a_letter_or_number_after_the_extension_prefix() {
    let schema = json(include_bytes!("../../../docs/schemas/office-file.json"));
    let validator = jsonschema::draft202012::new(&schema).unwrap();
    let mut deck = json(PROPOSAL);
    let position = "/slides/0/notes_blocks/0";
    for (name, accepted) in EXTENSION_TYPE_NAMES
        .iter()
        .copied()
        .chain([("plugin.\n日", true), ("x-:\n", false)])
    {
        let block = json!({"id": "01J9Z3K7Q8M2N4P6R8T0V2X4Z8", "type": name,
                           "children": [{"type": "x--"}]});
        *deck.pointer_mut(position).unwrap() = block.clone();
        assert_eq!(validator.is_valid(&deck), accepted, "{name:?}");
        assert_eq!(load(&bytes(&deck)).is_ok(), accepted, "{name:?}");
        assert_eq!(
            serde_json::from_value::<Block>(block).is_ok(),
            accepted,
            "{name:?}"
        );
    }
}

#[test]
fn decoded_extension_names_match_unicode_17_0_letters_and_numbers() {
    let reference = json(include_bytes!(
        "../../../tests/fixtures/unicode-17.0-letter-number.json"
    ));
    for prefix in ["plugin.", "x-"] {
        let mut decisions = Sha256::new();
        for ch in char::MIN..=char::MAX {
            let block =
                json!({"id": "01J9Z3K7Q8M2N4P6R8T0V2X4Z8", "type": format!("{prefix}{ch}")});
            let accepted = serde_json::from_value::<Block>(block).is_ok();
            decisions.update([u8::from(accepted)]);
        }
        assert_eq!(
            format!("{:x}", decisions.finalize()),
            reference["sha256"],
            "{prefix}"
        );
    }
}

#[test]
fn json_preserves_whitespace_in_extension_names_while_jmd_reads_the_first_token() {
    let schema = json(include_bytes!("../../../docs/schemas/office-file.json"));
    let validator = jsonschema::draft202012::new(&schema).unwrap();
    let mut deck = json(PROPOSAL);
    for name in ["plugin. a", "x-\u{3000}a"] {
        deck["slides"][0]["notes_blocks"][0]["type"] = json!(name);
        assert!(validator.is_valid(&deck), "{name}");
        let saved = json(&canonical(&round_trip(&bytes(&deck))));
        assert_eq!(saved["slides"][0]["notes_blocks"][0]["type"], name);

        let input = jmd(&format!("::: {name}\n原文\n:::"));
        let err = assert_source_position(&input, ":::", "/body");
        assert_eq!(
            err.message,
            "extension block type needs a name after its prefix (at least one letter or number)"
        );
    }

    let source = "::: plugin.a tag=one\n原文\n:::";
    let doc = round_trip(jmd(source).as_bytes());
    assert!(matches!(&doc_blocks(&doc)[0], Block::Unknown { raw }
        if raw["type"] == "plugin.a" && raw["markdown"] == source));
}

#[test]
fn json_extension_name_errors_locate_the_type_value_in_the_original_source() {
    let mut deck = json(PROPOSAL);
    for position in ["/slides/0/blocks/0/items/0", "/slides/0/notes_blocks/0"] {
        let quote = json!({"type": "quote", "id": "01J9Z3K7Q8M2N4P6R8T0V2X4Z9",
                           "children": [{"id": "01J9Z3K7Q8M2N4P6R8T0V2X4Z8", "type": "TYPE_HERE"}]});
        let original = deck.pointer(position).unwrap().clone();
        *deck.pointer_mut(position).unwrap() = quote;
        let template = format!("\r\n  {deck}\r\n");
        for wire_name in [
            r#""plugin.""#,
            r#""x-""#,
            r#""plugin.\u002e""#,
            r#""x--""#,
            r#""plugin. ""#,
            r#""x-:""#,
        ] {
            let input = template.replace("\"TYPE_HERE\"", wire_name);
            let err =
                assert_source_position(&input, wire_name, &format!("{position}/children/0/type"));
            assert_eq!(
                err.message,
                "extension block type needs a name after its prefix (at least one letter or number)"
            );
        }
        *deck.pointer_mut(position).unwrap() = original;
    }
}

#[test]
fn unrelated_json_block_errors_keep_their_diagnostics() {
    for (field, value, expected) in [
        ("type", json!(9), r#"9 is not of type "string""#),
        ("attrs", json!([]), r#"[] is not of type "object""#),
        (
            "id",
            json!("x--"),
            r#""x--" does not match "^[0-7][0-9A-HJKMNP-TV-Z]{25}$""#,
        ),
    ] {
        let mut deck = json(PROPOSAL);
        deck["slides"][0]["notes_blocks"][0][field] = value;
        let err = load(&bytes(&deck)).unwrap_err();
        assert_eq!(err.location, format!("/slides/0/notes_blocks/0/{field}"));
        assert_eq!(err.message, expected);
    }
}

#[test]
fn extension_blocks_and_asset_attributes_round_trip_verbatim() {
    use office_core::{FileEdit, TextEdit, TextPart, edit_file};

    let source = include_str!("../../../tests/fixtures/extensions.jslide");
    let schema = json(include_bytes!("../../../docs/schemas/office-file.json"));
    let validator = jsonschema::draft202012::new(&schema).unwrap();
    assert!(validator.is_valid(&json(source.as_bytes())));
    let doc = round_trip(source.as_bytes());
    assert_eq!(canonical(&doc), source.as_bytes());

    let Document::Slides(deck) = doc else {
        panic!()
    };
    let paragraph = &deck.slides[0].blocks[0].items[0];
    let edit = FileEdit::Block(TextEdit {
        block_id: paragraph.id().unwrap(),
        inline_path: vec![0],
        part: TextPart::Text,
        text: "改訂した段落".into(),
    });
    let edited = edit_file(source.as_bytes(), &[edit]).unwrap().unwrap();
    assert_eq!(
        edited,
        source.replace("隣の段落", "改訂した段落").as_bytes()
    );
    assert!(validator.is_valid(&json(&edited)));
    assert_eq!(canonical(&load(&edited).unwrap()), edited);
}

#[test]
fn asset_reference_with_extension_attrs_survives_an_adjacent_edit() {
    let mut deck = json(PROPOSAL);
    let note = &mut deck["slides"][0]["notes_blocks"][0];
    note["type"] = json!("embed");
    note["attrs"] = json!({"source":"assets/01J9Z3K7Q8M2N4P6R8T0V2X4Y6.png",
        "x-plugin:style":{"palette":[null,2]}});
    note["content"] = json!([]);
    let original = note.clone();
    let mut doc = round_trip(&bytes(&deck));
    doc.meta_mut().title = "修正版".into();
    let reopened = json(&canonical(&doc));
    assert_eq!(reopened["slides"][0]["notes_blocks"][0], original);
    assert_eq!(reopened["meta"]["title"], "修正版");
}

#[test]
fn asset_with_unnamespaced_style_is_rejected_for_publication_and_round_trips_opaquely() {
    let validator = jsonschema::draft202012::new(&json(include_bytes!(
        "../../../docs/schemas/office-file.json"
    )))
    .unwrap();
    let mut deck = json(PROPOSAL);
    let note = &mut deck["slides"][0]["notes_blocks"][0];
    note["type"] = json!("embed");
    note["attrs"] = json!({
        "source": "assets/01J9Z3K7Q8M2N4P6R8T0V2X4Y6.png",
        "caption": "図"
    });
    note["children"] = json!([]);
    note["content"] = json!([]);
    assert!(validator.is_valid(&deck));
    deck["slides"][0]["notes_blocks"][0]["attrs"]["style"] = json!({"palette": [null, {}, 2]});
    assert!(!validator.is_valid(&deck));

    let source = bytes(&deck);
    let doc = round_trip(&source);
    let Document::Slides(slides) = &doc else {
        panic!()
    };
    assert!(
        matches!(&slides.slides[0].notes_blocks[0], Block::Unknown { raw }
        if raw == deck["slides"][0]["notes_blocks"][0].as_object().unwrap())
    );
    assert_eq!(json(&canonical(&doc)), deck);
    let paragraph = &mut deck["slides"][0]["blocks"][0]["items"][0];
    let edit = serde_json::from_value(json!({
        "block_id": paragraph["id"], "inline_path": [0], "text": "編集した段落"
    }))
    .unwrap();
    paragraph["content"][0]["text"] = json!("編集した段落");
    let edited = office_core::edit_file(&source, &[edit]).unwrap().unwrap();
    assert_eq!(json(&edited), deck);
    assert_eq!(canonical(&load(&edited).unwrap()), edited);
}

#[test]
fn empty_paragraph_attrs_have_the_same_model_and_canonical_bytes_as_omitted_attrs() {
    let mut deck = json(PROPOSAL);
    deck["slides"][0]["blocks"][0]["items"][0]
        .as_object_mut()
        .unwrap()
        .remove("attrs");
    let absent = load(&bytes(&deck)).unwrap();
    let validator = jsonschema::draft202012::new(&json(include_bytes!(
        "../../../docs/schemas/office-file.json"
    )))
    .unwrap();
    deck["slides"][0]["blocks"][0]["items"][0]["attrs"] = json!({});
    assert!(validator.is_valid(&deck));
    let doc = load(&bytes(&deck)).unwrap();
    assert_eq!(doc, absent);
    assert!(validate(&doc).is_empty());
    assert_eq!(canonical(&doc), canonical(&absent));
    assert_eq!(load(&canonical(&doc)).unwrap(), doc);
    for attrs in [Value::Null, json!([]), json!("")] {
        deck["slides"][0]["blocks"][0]["items"][0]["attrs"] = attrs;
        assert!(!validator.is_valid(&deck));
        assert_eq!(
            load(&bytes(&deck)).unwrap_err().location,
            "/slides/0/blocks/0/items/0/attrs"
        );
    }
}

#[test]
fn empty_attrs_validate_for_every_standard_block_type() {
    let schema = json(include_bytes!("../../../docs/schemas/office-file.json"));
    let validator = jsonschema::draft202012::new(&schema).unwrap();
    let types = schema["$defs"]["block"]["if"]["properties"]["type"]["enum"]
        .as_array()
        .unwrap();
    for kind in types {
        let mut deck = json(PROPOSAL);
        let note = &mut deck["slides"][0]["notes_blocks"][0];
        assert!(note.get("attrs").is_none());
        note["type"] = kind.clone();
        assert!(validator.is_valid(&deck), "{kind} without attrs");
        let absent = load(&bytes(&deck)).unwrap();
        deck["slides"][0]["notes_blocks"][0]["attrs"] = json!({});
        assert!(validator.is_valid(&deck), "{kind} with empty attrs");
        let explicit = load(&bytes(&deck)).unwrap();
        assert!(validate(&explicit).is_empty(), "{kind}");
        assert_eq!(load(&canonical(&explicit)).unwrap(), explicit, "{kind}");

        // Source-less JSON embeds are legacy opaque blocks, including their attrs key.
        if kind == "embed" {
            assert_eq!(json(&canonical(&explicit)), deck);
        } else {
            assert_eq!(explicit, absent, "{kind}");
            assert_eq!(canonical(&explicit), canonical(&absent), "{kind}");
        }
    }
}

#[test]
fn nonempty_heading_attrs_still_require_a_valid_level() {
    let schema = json(include_bytes!("../../../docs/schemas/office-file.json"));
    let validator = jsonschema::draft202012::new(&schema).unwrap();
    let mut deck = json(PROPOSAL);
    deck["slides"][0]["notes_blocks"][0]["type"] = json!("heading");
    for (attrs, valid) in [
        (json!({"style": "body"}), false),
        (json!({"level": 0}), false),
        (json!({"level": 7}), false),
        (json!({"level": "1"}), false),
        (json!({"level": 1, "x-style": {}}), true),
        (json!({"level": 6}), true),
    ] {
        deck["slides"][0]["notes_blocks"][0]["attrs"] = attrs.clone();
        assert_eq!(validator.is_valid(&deck), valid, "{attrs}");
        assert_eq!(load(&bytes(&deck)).is_ok(), valid, "{attrs}");
    }
}

#[test]
fn legacy_slide_embeds_survive_save_and_neighboring_paragraph_edit() {
    use office_core::{FileEdit, TextEdit, TextPart, edit_file};

    let source = include_str!("../../../tests/fixtures/legacy/embeds.jslide");
    let doc = round_trip(source.as_bytes());
    assert_eq!(canonical(&doc), source.as_bytes());
    let Document::Slides(deck) = &doc else {
        panic!()
    };
    let (paragraph, embeds) = deck.slides[0].blocks[0].items.split_first().unwrap();
    assert_eq!(embeds.len(), 5);
    assert!(
        embeds
            .iter()
            .all(|block| matches!(block, Block::Unknown { raw } if raw["type"] == "embed"))
    );

    let edit = FileEdit::Block(TextEdit {
        block_id: paragraph.id().unwrap(),
        inline_path: vec![0],
        part: TextPart::Text,
        text: "編集した段落".into(),
    });
    let edited = edit_file(source.as_bytes(), &[edit]).unwrap().unwrap();
    assert_eq!(
        edited,
        source.replace("隣の段落", "編集した段落").as_bytes()
    );
    assert_eq!(canonical(&load(&edited).unwrap()), edited);
}

#[test]
fn only_asset_embeds_require_known_block_content() {
    let mut deck = json(PROPOSAL);
    let note = &mut deck["slides"][0]["notes_blocks"][0];
    note["type"] = json!("embed");
    note["content"] = json!({"plugin": [null, 2]});
    let asset = "assets/01J9Z3K7Q8M2N4P6R8T0V2X4Y6.png";
    for attrs in [
        json!({"source": "../outside.png"}),
        json!({"source": asset, "caption": 1}),
        json!(["future"]),
        Value::Null,
    ] {
        deck["slides"][0]["notes_blocks"][0]["attrs"] = attrs;
        assert_eq!(json(&canonical(&round_trip(&bytes(&deck)))), deck);
    }
    deck["slides"][0]["notes_blocks"][0]["attrs"] = json!({"source": asset});
    assert_eq!(
        load(&bytes(&deck)).unwrap_err().location,
        "/slides/0/notes_blocks/0/content"
    );

    let note = &mut deck["slides"][0]["notes_blocks"][0];
    note["attrs"] = Value::Null;
    note["id"] = json!("invalid");
    assert_eq!(
        load(&bytes(&deck)).unwrap_err().location,
        "/slides/0/notes_blocks/0/id"
    );
}

#[test]
fn published_acl_schema_requires_true_inheritance() {
    let schema = json(include_bytes!("../../../docs/schemas/document-acl.json"));
    let validator = jsonschema::draft202012::new(&schema).unwrap();
    let mut acl = json!({"document_id": "01J9Z3K7Q8M2N4P6R8T0V2X4Y6", "entries": []});
    assert!(!validator.is_valid(&acl));
    for value in [
        json!(true),
        json!(false),
        json!(1),
        json!("true"),
        Value::Null,
    ] {
        acl["inherit"] = value.clone();
        assert_eq!(validator.is_valid(&acl), value == json!(true), "{acl}");
    }
}

#[test]
fn unknown_json_elements_survive_adjacent_edits_at_every_depth() {
    let mut v = json(PROPOSAL);
    let raw = json!({"id":"01J9Z3K7Q8M2N4P6R8T0V2X4ZZ","type":"plugin.keiri.summary","content":{"not":"a known inline list"},"attrs":["opaque"],"x-tax":null});
    v["meta"]["x-plugin:hint"] = json!({"items":[null,5]});
    v["size"]["x-unit"] = json!("論理");
    v["slides"][0]["blocks"][0]["items"]
        .as_array_mut()
        .unwrap()
        .insert(0, raw.clone());
    v["slides"][0]["blocks"][0]["items"][1]["content"][0]["x-extra"] = json!([1, 2]);
    v["slides"][0]["blocks"][0]["items"][1]["attrs"]["x-style"] = json!({"weight":9});
    let mut doc = round_trip(&bytes(&v));
    doc.meta_mut().title = "修正版".into();
    let result = json(&canonical(&doc));
    v["meta"]["title"] = json!("修正版");
    assert_eq!(result, v);
}

#[test]
fn unknown_sheet_fields_stay_in_their_objects() {
    let mut v = json(INVOICE);
    v["x-root"] = json!({"nested":["記録",false]});
    v["sheets"][0]["columns"][0]["x-tag"] = json!(null);
    v["sheets"][1]["grid"]["x-spacing"] = json!(1.5);
    v["sheets"][1]["cells"][1]["x-cell"] = json!([true, 1]);
    v["sheets"].as_array_mut().unwrap().push(json!({"kind":"plugin.chart","name":"グラフ","id":"01J9Z3K7Q8M2N4P6R8T0V2X4ZZ","data":{"series":[10,20]}}));
    assert_eq!(json(&canonical(&round_trip(&bytes(&v)))), v);
}

#[test]
fn unknown_markdown_directive_and_front_matter_survive_an_edit() {
    let raw = "::: plugin.keiri.summary z=9\n  未来の {記法|そのまま}\n\n<table>独自</table>\n:::";
    let input = jmd(&format!("# 集計\n\n{raw}\n\n<!-- note: 再確認 -->\n\n完了")).replace(
        "writing_mode: horizontal",
        "writing_mode: vertical\nx-future:\n  values: [3, null, 1]",
    );
    let mut doc = round_trip(input.as_bytes());
    let Document::Doc(d) = &mut doc else { panic!() };
    let Block::Known(first) = &mut d.blocks[0] else {
        panic!()
    };
    first.content = vec![office_core::Inline::text("修正後")];
    let result = String::from_utf8(canonical(&doc)).unwrap();
    assert!(result.contains("# 修正後"));
    assert!(result.contains(raw));
    let Document::Doc(d) = load(result.as_bytes()).unwrap() else {
        panic!()
    };
    assert!(matches!(&d.blocks[1],Block::Unknown{raw:r} if r["markdown"]==raw));
    assert!(matches!(&d.blocks[2],Block::Unknown{raw:r} if r["markdown"]=="<!-- note: 再確認 -->"));
    assert_eq!(
        d.header.meta.extra["x-future"]["values"],
        json!([3, null, 1])
    );
    assert_eq!(
        d.header.writing_mode,
        Some(office_core::WritingMode::Vertical)
    );
}

#[test]
fn markdown_escapes_and_code_are_not_read_as_extensions() {
    let input = jmd(
        "~~~text\n::: callout kind=warning\n{.literal}\n~~~\n\n\\{字|じ\\} と \x60{字|じ}\x60 と {字|じ}。\n\n::: callout kind=note\n{{field:total}} と {{ref:figure:集計}}\n:::",
    );
    let doc = round_trip(input.as_bytes());
    let b = doc_blocks(&doc);
    assert_eq!(b.len(), 3);
    assert_eq!(known(&b[0]).kind, BlockKind::Code);
    assert_eq!(
        known(&b[1])
            .content
            .iter()
            .filter(|i| matches!(i.kind, InlineKind::Known(InlineValue::Ruby { .. })))
            .count(),
        1
    );
    let inside = &known(&known(&b[2]).children[0]).content;
    assert!(
        inside
            .iter()
            .any(|i| matches!(i.kind, InlineKind::Known(InlineValue::Field { .. })))
    );
    assert!(
        inside
            .iter()
            .any(|i| matches!(i.kind, InlineKind::Known(InlineValue::Ref { .. })))
    );
}

#[test]
fn explicit_and_synthesized_ids_are_persistent_after_moving_blocks() {
    let input = jmd("第一段落\n{#01J9Z3K7Q8M2N4P6R8T0V2X4YA}\n\n第二段落");
    let mut doc = round_trip(input.as_bytes());
    let Document::Doc(d) = &mut doc else { panic!() };
    let ids: Vec<_> = d.blocks.iter().map(|b| b.id().unwrap()).collect();
    assert_eq!(ids[0].to_string(), "01J9Z3K7Q8M2N4P6R8T0V2X4YA");
    d.blocks.swap(0, 1);
    let saved = load(&canonical(&doc)).unwrap();
    assert_eq!(doc_blocks(&saved)[0].id(), Some(ids[1]));
    assert_eq!(doc_blocks(&saved)[1].id(), Some(ids[0]));
}

#[test]
fn encoding_normalizes_escaped_and_literal_unicode_and_warns() {
    let text = std::str::from_utf8(INVOICE)
        .unwrap()
        .replace("十一月分 点検業務請求書", "\\u304b\\u3099の請求書")
        .replace('\n', "\r\n");
    let doc = load(text.as_bytes()).unwrap();
    assert!(validate(&doc).iter().any(|i| i.code == "non_nfc"));
    assert_eq!(doc.meta().title, "がの請求書");
    let bytes = canonical(&doc);
    assert!(!bytes.contains(&b'\r'));
    assert!(validate(&load(&bytes).unwrap()).is_empty());
    let markdown = jmd("か\u{3099}く").replace('\n', "\r\n");
    let d = load(markdown.as_bytes()).unwrap();
    assert!(String::from_utf8(canonical(&d)).unwrap().contains("がく"));
    assert!(!d.warnings().is_empty());
}

#[test]
fn invalid_utf8_bom_and_control_characters_are_located() {
    assert_eq!(load(&[b'\n', 0xff]).unwrap_err().line, 2);
    assert!(
        load("\u{feff}{}".as_bytes())
            .unwrap_err()
            .message
            .contains("BOM")
    );
    assert!(load(jmd("a\0b").as_bytes()).is_err());
    let mut book = json(INVOICE);
    book["meta"]["title"] = json!("a\u{7}b");
    assert_eq!(load(&bytes(&book)).unwrap_err().location, "/meta/title");
}

#[test]
fn malformed_json_and_wrong_format_report_positions() {
    assert_eq!(load(b"{\n  \"format\": }\n").unwrap_err().line, 2);
    for (input, path) in [
        (b"{\n \"format\":\"jmd\"\n}".as_slice(), "/format"),
        (b"{\n\"format\":\"other\"}", "/format"),
    ] {
        let e = load(input).unwrap_err();
        assert_eq!((e.line, e.location.as_str()), (2, path));
        assert!(e.column > 1);
    }
    let wrong = jmd("本文").replace("format: jmd", "format: jslide");
    assert_eq!(load(wrong.as_bytes()).unwrap_err().line, 2);
}

#[test]
fn current_previous_and_unsupported_majors() {
    for version in ["0.7", "1.42"] {
        let mut v = json(INVOICE);
        v["format_version"] = json!(version);
        let doc = load(&bytes(&v)).unwrap();
        assert_eq!(doc.version().as_str(), version);
        assert_eq!(json(&canonical(&doc))["format_version"], "1.0");
        if version == "0.7" {
            assert_eq!(migrate(doc, version).unwrap().version().as_str(), "1.0");
        } else {
            assert!(
                migrate(doc, version)
                    .unwrap_err()
                    .message
                    .contains("previous major")
            );
        }
    }
    for version in ["-1.0", "2.0", "v1", "1.0.0"] {
        let input = format!("{{\n \"format\":\"jsheet\",\n \"format_version\":\"{version}\"\n}}");
        let e = load(input.as_bytes()).unwrap_err();
        assert_eq!((e.line, e.location.as_str()), (3, "/format_version"));
    }
}

#[test]
fn structure_rejects_bad_nested_id_and_absent_notes() {
    let mut v = json(PROPOSAL);
    v["slides"][0]["notes_blocks"][0]["id"] = json!("ABC");
    let input = String::from_utf8(bytes(&v)).unwrap();
    let e = load(input.as_bytes()).unwrap_err();
    assert_eq!(e.location, "/slides/0/notes_blocks/0/id");
    assert!(input.lines().nth(e.line - 1).unwrap().contains("ABC"));
    let mut v = json(PROPOSAL);
    v["slides"][1].as_object_mut().unwrap().remove("notes");
    let e = load(&bytes(&v)).unwrap_err();
    assert!(e.message.contains("notes"));
}

#[test]
fn semantic_errors_open_with_cell_and_block_locations() {
    let mut v = json(INVOICE);
    let first = v["sheets"][0]["columns"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let price = v["sheets"][0]["columns"][2]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let calc = v["sheets"][0]["columns"][4]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let cells = v["sheets"][0]["rows"][0]["cells"].as_object_mut().unwrap();
    cells.remove(&first);
    cells.insert("orphan".into(), json!(1));
    cells.insert(price, json!(1.5));
    cells.insert(calc, json!(99));
    v["sheets"][0]["rows"][1]["id"] = v["id"].clone();
    let doc = load(&bytes(&v)).unwrap();
    let issues = validate(&doc);
    for (code, part) in [
        ("missing_cell", "/rows/0/cells/"),
        ("unknown_column", "/cells/orphan"),
        ("duplicate_id", "/rows/1"),
        ("cell_type", "/cells/"),
    ] {
        assert!(
            issues
                .iter()
                .any(|i| i.code == code && i.location.contains(part))
        );
    }
    assert_eq!(issues.iter().filter(|i| i.code == "cell_type").count(), 2);
    let written = round_trip(&bytes(&v));
    let remaining = validate(&written);
    assert!(!remaining.iter().any(|i| i.code == "missing_cell"));
    assert_eq!(
        remaining.iter().filter(|i| i.code == "cell_type").count(),
        1
    );
    let sheet = json(&canonical(&doc));
    assert!(
        sheet["sheets"][0]["rows"][0]["cells"]
            .get(&first)
            .is_some_and(Value::is_null)
    );
    let formula_id = v["sheets"][0]["columns"][4]["id"].as_str().unwrap();
    assert!(sheet["sheets"][0]["rows"][0]["cells"][formula_id].is_null());
    let mut v = json(PROPOSAL);
    v["slides"][0]["notes_blocks"][0]["id"] = v["slides"][0]["blocks"][0]["items"][0]["id"].clone();
    v["slides"][1]["layout"] = json!("消えた配置");
    let issues = validate(&load(&bytes(&v)).unwrap());
    assert!(
        issues
            .iter()
            .any(|i| i.code == "duplicate_id" && i.location.contains("notes_blocks"))
    );
    assert!(issues.iter().any(|i| i.code == "missing_layout"));
}

fn package(
    input: &[u8],
    name: &str,
    kind: &str,
    method: CompressionMethod,
    damage: bool,
) -> Vec<u8> {
    let digest = |bytes: &[u8]| format!("{:x}", Sha256::digest(bytes));
    let asset = "assets/01J9Z3K7Q8M2N4P6R8T0V2X4Z0.png";
    let png: &[u8] = include_bytes!("../../../tests/display/rectangle.png");
    let manifest = json!({"format":kind,"format_version":"1.0","main":name,
        "files":[{"path":name,"sha256":digest(input)},{"path":asset,"sha256":digest(png)}]});
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let opts = SimpleFileOptions::default().compression_method(method);
    for (path, data) in [
        (name, input),
        ("manifest.json", &bytes(&manifest)),
        (asset, if damage { b"other" } else { png }),
    ] {
        zip.start_file(path, opts).unwrap();
        zip.write_all(data).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

#[test]
fn zip_stored_and_deflated_open_as_the_same_three_documents() {
    for (sample, name, kind) in [
        (REPORT, "document.jmd", "jmd"),
        (INVOICE, "sheet.jsheet", "jsheet"),
        (PROPOSAL, "slides.jslide", "jslide"),
    ] {
        for method in [CompressionMethod::Stored, CompressionMethod::Deflated] {
            let from_zip = load(&package(sample, name, kind, method, false)).unwrap();
            let single = load(sample).unwrap();
            assert_eq!(canonical(&single), canonical(&from_zip));
            assert_eq!(
                content_hash(&single).unwrap(),
                content_hash(&from_zip).unwrap()
            );
            let written = save(&from_zip, SaveMode::Package).unwrap();
            assert_eq!(
                save(&load(&written).unwrap(), SaveMode::Package).unwrap(),
                written
            );
        }
    }
}

#[test]
fn zip_checks_manifest_main_identity_and_all_member_hashes() {
    let bytes = package(
        INVOICE,
        "sheet.jsheet",
        "jsheet",
        CompressionMethod::Deflated,
        true,
    );
    assert!(load(&bytes).unwrap_err().location.starts_with("assets/"));
    let renamed = package(
        PROPOSAL,
        "sheet.jsheet",
        "jsheet",
        CompressionMethod::Stored,
        false,
    );
    assert!(load(&renamed).unwrap_err().message.contains("differs"));
    assert!(load(b"PK\x03\x04junk").is_err());
}

#[test]
fn editor_changes_are_normalized_before_json_ordering_and_hashing() {
    let mut doc = load(INVOICE).unwrap();
    let m = doc.meta_mut();
    m.title = "か\u{3099}\r\n続き".into();
    // These keys change relative order under NFC.
    m.extra.insert("e\u{301}".into(), json!("新"));
    m.extra.insert("z".into(), json!("終"));
    let bytes = canonical(&doc);
    assert_eq!(json(&bytes)["meta"]["title"], "が\n続き");
    assert_eq!(bytes, canonical(&load(&bytes).unwrap()));
    doc.meta_mut().extra.insert("é".into(), json!("衝突"));
    assert!(save(&doc, SaveMode::SingleText).is_err());
    doc.meta_mut().extra.clear();
    doc.meta_mut().title = "a\0b".into();
    assert!(content_hash(&doc).is_err());
}

#[test]
fn unknown_numbers_and_explicit_null_named_values_are_lossless() {
    let text = std::str::from_utf8(INVOICE).unwrap().replacen(
        '{',
        "{\"x-future\":123456789012345678901234567890123456789,",
        1,
    );
    let mut book = json(text.as_bytes());
    book["named_ranges"]
        .as_array_mut()
        .unwrap()
        .push(json!({"name":"仮値","value":null,"x-a":true}));
    let result = String::from_utf8(canonical(&round_trip(&bytes(&book)))).unwrap();
    assert!(result.contains("123456789012345678901234567890123456789"));
    assert!(
        json(result.as_bytes())["named_ranges"][1]
            .get("value")
            .is_some_and(Value::is_null)
    );
}

#[test]
fn malformed_front_matter_identifies_the_affected_line() {
    let input = jmd("本文").replace("writing_mode: horizontal", "writing_mode: 99");
    let e = load(input.as_bytes()).unwrap_err();
    assert_eq!(e.location, "/writing_mode");
    assert_eq!(input.lines().nth(e.line - 1), Some("writing_mode: 99"));
}

#[test]
fn nested_markdown_attributes_and_directives_are_part_of_the_model() {
    let doc=round_trip(jmd("> 報告\n> {.box}\n>\n> ::: plugin.budget\n> 科目: 七月\n> :::\n\n- 第一項\n  {.item-body}\n  \n  ::: callout kind=note\n  詳細\n  :::").as_bytes());
    let b = doc_blocks(&doc);
    let quote = known(&b[0]);
    assert_eq!(known(&quote.children[0]).attrs["classes"], json!(["box"]));
    assert!(
        matches!(&quote.children[1],Block::Unknown{raw} if raw["markdown"]=="::: plugin.budget\n科目: 七月\n:::")
    );
    let item = known(&known(&b[1]).children[0]);
    assert_eq!(
        known(&item.children[0]).attrs["classes"],
        json!(["item-body"])
    );
    assert_eq!(known(&item.children[1]).kind, BlockKind::Callout);
}

#[test]
fn japanese_inline_attributes_survive_with_their_text_marks() {
    let d = round_trip(jmd("ここは[重要事項]{.emphasis}です。番号は[12]{.tcy}です。").as_bytes());
    let content = &known(&doc_blocks(&d)[0]).content;
    for (word, mark) in [("重要事項", "emphasis"), ("12", "tcy")] {
        assert!(content.iter().any(|i|matches!(&i.kind,InlineKind::Known(InlineValue::Text{text,marks}) if text==word&&marks.iter().any(|m|m==mark))));
    }
}

#[test]
fn literal_delimiters_lists_links_and_pipe_cells_are_stable() {
    for body in [
        "- 外側\n  1. 内側\n  2. 次\n\n- 終了",
        "参照は [資料][guide]。  \n二行目に ***両方*** と ~~取り消し~~。\n\n[guide]: <https://example.invalid/x?a=1&b=2> \"資料\"",
        "| 側 | 説明 |\n| --- | --- |\n| A\\|B | \x60日本\\|語\x60 |",
        "[通常](<https://example.invalid/丸(一)> \"題\") と ![図](assets/a.png)。",
        "[^予備]: 本文にまだ現れない注。\n\n# あとで参照",
        "::: column.future\n外部記法\n\n::: inner\n後続\n:::\n:::\n\n次の段落",
        "~~~lang\n~~~ではない\n\x60\x60\x60\n~~~",
        "<!-- note: 複数行\n作業メモ -->\n\n本文",
    ] {
        round_trip(jmd(body).as_bytes());
    }
}

#[test]
fn inserting_markdown_in_an_editor_does_not_reassign_existing_ids() {
    let before = round_trip(jmd("# 題名\n{#report}\n\n- 項目一\n- 項目二").as_bytes());
    let first = doc_blocks(&before)[0].id();
    let list = &doc_blocks(&before)[1];
    let saved = String::from_utf8(canonical(&before)).unwrap();
    let amended = saved.replace("\n# 題名", "\n新しい前書き\n\n# 題名");
    let after = round_trip(amended.as_bytes());
    let b = doc_blocks(&after);
    assert_ne!(b[0].id(), first);
    assert_eq!(b[1].id(), first);
    assert_eq!(&b[2], list);
    assert!(validate(&after).is_empty());
}

#[test]
fn unfamiliar_arguments_on_a_known_directive_keep_the_entire_source() {
    let input = "::: callout kind=note future-argument\n注意点\n:::";
    let doc = round_trip(jmd(input).as_bytes());
    assert!(matches!(&doc_blocks(&doc)[0],Block::Unknown{raw} if raw["markdown"]==input));
}

#[test]
fn canonical_fixture_bytes_match_batch_one() {
    let golden = include_bytes!("../../../tests/fixtures/canonical/weekly-report.jmd");
    for (input, expected) in [
        (REPORT, golden.as_slice()),
        (INVOICE, INVOICE),
        (PROPOSAL, PROPOSAL),
    ] {
        assert_eq!(canonical(&load(input).unwrap()), expected);
    }
}

#[test]
fn front_matter_has_interoperable_numeric_scalars() {
    let input = jmd("本文").replace("writing_mode: horizontal", "writing_mode: horizontal\nx-a: 2\npage: {size: A4, margin_mm: 20}\nx-future: {values: [3, null, -1], ratio: 0.5}\nsource: {index: 9}");
    let output = String::from_utf8(canonical(&round_trip(input.as_bytes()))).unwrap();
    let (yaml, _) = output[4..].split_once("\n---\n").unwrap();
    assert!(yaml.lines().any(|l| l == "x-a: 2"));
    assert!(!yaml.contains("$serde_json"));
    let native: serde_yaml_ng::Value = serde_yaml_ng::from_str(yaml).unwrap();
    assert_eq!(native["page"]["margin_mm"].as_u64(), Some(20));
    assert_eq!(native["source"]["index"].as_u64(), Some(9));
    assert_eq!(native["x-future"]["values"][2].as_i64(), Some(-1));
    assert_eq!(native["x-future"]["ratio"].as_f64(), Some(0.5));
}

#[test]
fn appending_a_list_item_preserves_the_following_anchors() {
    let before = round_trip(jmd("- 項目一\n- 項目二\n\n# 次の見出し\n\n本文").as_bytes());
    let saved = String::from_utf8(canonical(&before))
        .unwrap()
        .replace("- 項目二\n", "- 項目二\n- 項目三\n");
    let after = round_trip(saved.as_bytes());
    assert!(validate(&after).is_empty());
    let previous = doc_blocks(&before);
    let current = doc_blocks(&after);
    assert_eq!(previous[1..], current[1..]);
    assert_eq!(previous[0].children(), &current[0].children()[..2]);
    assert_eq!(current[0].children().len(), 3);
}

#[test]
fn inserting_opaque_source_keeps_anchors_and_ids_distinct() {
    let before = round_trip(jmd("# 見出しA\n\n<!-- note: 一 -->\n\n# 見出しB").as_bytes());
    let saved = String::from_utf8(canonical(&before)).unwrap().replace(
        "<!-- note: 一 -->",
        "<!-- note: 新 -->\n\n<!-- note: 一 -->",
    );
    let after = round_trip(saved.as_bytes());
    assert!(validate(&after).is_empty());
    let current = doc_blocks(&after);
    assert_eq!(current[0], doc_blocks(&before)[0]);
    assert_eq!(current[2..], doc_blocks(&before)[1..]);
}

#[test]
fn copying_an_anchored_subtree_allocates_new_ids() {
    let before = round_trip(jmd("- 一\n- 二").as_bytes());
    let saved = String::from_utf8(canonical(&before)).unwrap();
    let body = saved.split_once("\n---\n").unwrap().1;
    let after = round_trip(format!("{saved}\n{body}").as_bytes());
    let blocks = doc_blocks(&after);
    assert_eq!(blocks.len(), 2);
    assert_eq!(blocks[0], doc_blocks(&before)[0]);
    assert_eq!(blocks[1].children().len(), 2);
    assert!(validate(&after).is_empty());
}

#[test]
fn adjacent_nested_lists_remain_separate() {
    for (body, inside_item) in [
        ("- 外\n  - a\n  + b", true),
        ("> - a\n> + b", false),
        ("> 1. a\n> 1) b\n> 1. c", false),
    ] {
        let doc = round_trip(jmd(body).as_bytes());
        let children = if inside_item {
            doc_blocks(&doc)[0].children()[0].children()
        } else {
            doc_blocks(&doc)[0].children()
        };
        assert_eq!(
            children
                .iter()
                .filter(|b| known(b).kind == BlockKind::List)
                .count(),
            if body.contains("1. c") { 3 } else { 2 }
        );
    }
}

#[test]
fn directive_html_ends_at_the_closer() {
    for html in ["<div>注意</div>", "<section>\n中身\n</section>"] {
        let doc =
            round_trip(jmd(&format!("::: callout kind=note\n{html}\n:::\n\n次の段落")).as_bytes());
        let blocks = doc_blocks(&doc);
        assert_eq!(blocks.len(), 2);
        assert_eq!(known(&blocks[0]).kind, BlockKind::Callout);
        assert!(
            matches!(&blocks[0].children()[0], Block::Unknown { raw } if raw["markdown"] == html)
        );
        assert_eq!(known(&blocks[1]).kind, BlockKind::Paragraph);
    }
}

#[test]
fn nested_extensions_keep_document_wide_link_resolution() {
    let d = round_trip(jmd("- 外\n  - 内\n    {.x}\n\n> [資料][guide]\n> {.box}\n\n[guide]: https://example.invalid/guide \"資料集\"").as_bytes());
    let roots = doc_blocks(&d);
    let inner = &roots[0].children()[0].children()[1].children()[0].children()[0];
    assert_eq!(known(inner).attrs["classes"], json!(["x"]));
    let link = known(&roots[1].children()[0]);
    assert_eq!(link.attrs["classes"], json!(["box"]));
    assert!(
        matches!(&link.content[0].kind, InlineKind::Known(InlineValue::Link {href, ..}) if href == "https://example.invalid/guide")
    );
    assert_eq!(link.content[0].extra["title"], "資料集");
}

#[test]
fn typed_model_attributes_survive_pandoc_string_attributes() {
    let mut doc = load(jmd("本文\n{countstr=3}").as_bytes()).unwrap();
    let Document::Doc(d) = &mut doc else { panic!() };
    let Block::Known(p) = &mut d.blocks[0] else {
        panic!()
    };
    p.attrs.insert("count".into(), json!(3));
    p.attrs.insert(
        "x-color".into(),
        json!({"a":1,"nested":[null, false, "引用 \""]}),
    );
    p.attrs.insert("x-office:attrs".into(), json!("独自"));
    p.attrs.insert("#reserved".into(), json!("文字列"));
    p.attrs.insert(".reserved".into(), json!("先頭に点"));
    let expected = p.attrs.clone();
    let after = round_trip(&canonical(&doc));
    assert_eq!(known(&doc_blocks(&after)[0]).attrs, expected);
}

#[test]
fn cjk_bold_punctuation_and_editor_whitespace_remain_text() {
    let mut doc = load(jmd("**「重要」**です").as_bytes()).unwrap();
    let bold = office_core::Inline::new(InlineValue::Text {
        text: "「重要」".into(),
        marks: vec!["bold".into()],
    });
    assert_eq!(known(&doc_blocks(&doc)[0]).content[0], bold);
    let Document::Doc(d) = &mut doc else { panic!() };
    let Block::Known(p) = &mut d.blocks[0] else {
        panic!()
    };
    p.content = vec![
        office_core::Inline::text("    字下げ\n\n二段落\t"),
        bold,
        office_core::Inline::text("です  "),
    ];
    let expected = p.content.clone();
    let after = round_trip(&canonical(&doc));
    assert_eq!(doc_blocks(&after).len(), 1);
    assert_eq!(known(&doc_blocks(&after)[0]).content, expected);
}

#[test]
fn ambiguous_embed_and_unknown_marks_do_not_lose_data() {
    let raw = "{{embed:sheet=A source=X}}";
    let mut doc = round_trip(jmd(&format!("{raw}\n\n2026.11.28")).as_bytes());
    assert!(matches!(&doc_blocks(&doc)[0], Block::Unknown {raw: b} if b["markdown"] == raw));
    assert!(
        String::from_utf8(canonical(&doc))
            .unwrap()
            .contains("2026.11.28")
    );
    let Document::Doc(d) = &mut doc else { panic!() };
    let Block::Known(p) = &mut d.blocks[1] else {
        panic!()
    };
    p.content = vec![office_core::Inline::new(InlineValue::Text {
        text: "本文".into(),
        marks: vec!["plugin.keiri".into()],
    })];
    assert!(
        save(&doc, SaveMode::SingleText)
            .unwrap_err()
            .0
            .contains("plugin.keiri")
    );
}

#[test]
fn nested_markdown_combinations_are_byte_stable() {
    fn contains(blocks: &[Block], kind: BlockKind) -> bool {
        blocks
            .iter()
            .any(|b| matches!(b, Block::Known(k) if k.kind == kind) || contains(b.children(), kind))
    }
    let contents = [
        ("- 一\n+ 二", BlockKind::List),
        (
            "::: callout kind=note\n<div>注</div>\n:::",
            BlockKind::Callout,
        ),
        ("本文\n{.内側}", BlockKind::Paragraph),
        ("~~~text\n{.literal}\n:::\n~~~", BlockKind::Code),
    ];
    for (body, kind) in contents {
        for prefixes in [
            ("", ""),
            ("> ", "> "),
            ("- ", "  "),
            ("> - ", ">   "),
            ("- > ", "  > "),
        ] {
            let nested = body
                .lines()
                .enumerate()
                .map(|(i, l)| format!("{}{l}", if i == 0 { prefixes.0 } else { prefixes.1 }))
                .collect::<Vec<_>>()
                .join("\n");
            let doc = round_trip(jmd(&format!("{nested}\n\n# 次")).as_bytes());
            assert_eq!(
                known(doc_blocks(&doc).last().unwrap()).kind,
                BlockKind::Heading
            );
            assert!(contains(doc_blocks(&doc), kind), "{nested}");
            assert!(validate(&doc).is_empty());
        }
    }
}

fn assert_source_position(input: &str, needle: &str, path: &str) -> office_core::LoadError {
    let start = input.find(needle).unwrap();
    let prefix = &input[..start];
    let line = prefix.bytes().filter(|b| *b == b'\n').count() + 1;
    let col = prefix.rsplit('\n').next().unwrap().chars().count() + 1;
    let err = load(input.as_bytes()).unwrap_err();
    assert_eq!(
        (err.line, err.column, err.location.as_str()),
        (line, col, path),
        "{err}"
    );
    err
}

#[test]
fn typed_errors_point_to_original_json_values() {
    for (fixture, key, old, value, path) in [
        (INVOICE, "columns", "12", "12.0", "/sheets/1/grid/columns"),
        (
            INVOICE,
            "columns",
            "12",
            "5000000000",
            "/sheets/1/grid/columns",
        ),
        (PROPOSAL, "width", "1920", "1920.0", "/size/width"),
    ] {
        let input = std::str::from_utf8(fixture)
            .unwrap()
            .replace(&format!("\"{key}\": {old}"), &format!("\"{key}\": {value}"));
        let err = assert_source_position(&input, value, path);
        assert!(!err.message.contains(" at line "), "{err}");
    }
}

#[test]
fn yaml_schema_errors_locate_nested_block_and_flow_scalars() {
    for (source, path) in [
        ("page:\n  size: 12345", "/page/size"),
        ("page: {orientation: 横, size: 12345}", "/page/size"),
        (
            "x-office:block_ids:\n  - 01J9Z3K7Q8M2N4P6R8T0V2X4Y6\n  - 12345",
            "/x-office:block_ids/1",
        ),
    ] {
        let input = jmd("本文").replace("writing_mode: horizontal", source);
        assert_source_position(&input, "12345", path);
    }
}

#[test]
fn duplicate_json_keys_are_reported_at_the_second_spelling() {
    let source = std::str::from_utf8(INVOICE).unwrap();
    let input = source.replace("\"title\":", "\"title\": \"一\", \"\\u0074itle\":");
    assert_source_position(&input, "\"\\u0074itle\"", "/meta/title");
    let input = source.replace(
        "\"meta\": {",
        "\"meta\": {\n    \"x-future\": [{\"a/b~c\": null, \"a\\u002fb~c\": 2}],",
    );
    assert_source_position(&input, "\"a\\u002fb~c\"", "/meta/x-future/0/a~1b~0c");
}

#[test]
fn semantic_targets_track_ids_and_cell_references_after_reordering() {
    use office_core::IssueTarget;
    let mut v = json(INVOICE);
    let table = &mut v["sheets"][0];
    let row = table["rows"][0]["id"].as_str().unwrap().parse().unwrap();
    let col = table["columns"][0]["id"].as_str().unwrap().to_owned();
    table["rows"][0]["cells"]
        .as_object_mut()
        .unwrap()
        .remove(&col);
    table["rows"].as_array_mut().unwrap().swap(0, 1);
    table["columns"].as_array_mut().unwrap().swap(0, 1);
    let layout = &mut v["sheets"][1];
    let sheet = layout["id"].as_str().unwrap().parse().unwrap();
    let cell = layout["cells"][0].clone();
    let reference = cell["ref"].as_str().unwrap().to_owned();
    layout["cells"].as_array_mut().unwrap().push(cell);
    let issues = validate(&load(&bytes(&v)).unwrap());
    let issue = issues.iter().find(|i| i.code == "missing_cell").unwrap();
    assert!(issue.location.contains("/rows/1/"));
    assert_eq!(
        issue.target,
        Some(IssueTarget::TableCell { row, column: col })
    );
    assert_eq!(
        issues
            .iter()
            .find(|i| i.code == "duplicate_cell")
            .unwrap()
            .target,
        Some(IssueTarget::LayoutCell { sheet, reference })
    );
    let mut d = load(jmd("# A\n\n# B").as_bytes()).unwrap();
    let Document::Doc(doc) = &mut d else { panic!() };
    let id = doc.blocks[0].id().unwrap();
    let Block::Known(second) = &mut doc.blocks[1] else {
        panic!()
    };
    second.id = id;
    assert_eq!(validate(&d)[0].target, Some(IssueTarget::Block(id)));
}

#[test]
fn zip_requires_a_manifest_with_each_file_listed_once() {
    fn archive(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        for &(name, data) in entries {
            zip.start_file(name, SimpleFileOptions::default()).unwrap();
            zip.write_all(data).unwrap();
        }
        zip.finish().unwrap().into_inner()
    }
    let main = "sheet.jsheet";
    let missing = archive(&[(main, INVOICE)]);
    assert_eq!(load(&missing).unwrap_err().location, "manifest.json");
    let member = json!({"path":main,"sha256":format!("{:x}",Sha256::digest(INVOICE))});
    for (files, extra, expected) in [
        (json!([]), false, main),
        (json!([member]), true, "meta/note"),
        (json!([member, member]), false, main),
    ] {
        let manifest =
            bytes(&json!({"format":"jsheet","format_version":"1.0","main":main,"files": files}));
        let mut entries = vec![("manifest.json", manifest.as_slice()), (main, INVOICE)];
        if extra {
            entries.push(("meta/note", b"note"));
        }
        assert_eq!(load(&archive(&entries)).unwrap_err().location, expected);
    }
    let duplicates = include_bytes!("data/duplicate-names.zip");
    assert!(
        load(duplicates)
            .unwrap_err()
            .message
            .contains("duplicate ZIP member")
    );
}

#[test]
fn previous_major_and_future_minor_rewrite_to_current_in_all_formats() {
    for fixture in [REPORT, INVOICE, PROPOSAL] {
        for version in ["0.7", "1.7"] {
            let input = std::str::from_utf8(fixture).unwrap().replacen(
                "\"1.0\"",
                &format!("\"{version}\""),
                1,
            );
            let doc = load(input.as_bytes()).unwrap();
            assert_eq!(doc.version().as_str(), version);
            assert_eq!(
                load(&canonical(&doc)).unwrap().version().as_str(),
                office_core::CURRENT_VERSION
            );
        }
    }
}

#[test]
fn optional_empty_collections_and_extension_values_have_explicit_canonical_forms() {
    let mut deck = json(PROPOSAL);
    deck["layouts"] = json!([]);
    deck["meta"]["tags"] = json!([]);
    deck["slides"][0]["notes_blocks"] = json!([]);
    deck["meta"]["x-items"] = json!([]);
    let saved = json(&canonical(&round_trip(&bytes(&deck))));
    assert!(saved.get("layouts").is_none());
    assert!(saved["meta"].get("tags").is_none());
    assert!(saved["slides"][0].get("notes_blocks").is_none());
    assert_eq!(saved["meta"]["x-items"], json!([]));

    let mut sheet = json(INVOICE);
    sheet["named_ranges"] = json!([]);
    sheet["sheets"][1]["merges"] = json!([]);
    let saved = json(&canonical(&round_trip(&bytes(&sheet))));
    assert!(saved.get("named_ranges").is_none());
    assert!(saved["sheets"][1].get("merges").is_none());
}

#[test]
fn unknown_json_decimal_spelling_is_preserved_in_the_digest() {
    let mut v = json(PROPOSAL);
    v["meta"]["x-measure"] = json!(80);
    let integer = round_trip(&bytes(&v));
    v["meta"]["x-measure"] = json!(80.0);
    let decimal = round_trip(&bytes(&v));
    assert!(
        String::from_utf8(canonical(&decimal))
            .unwrap()
            .contains("\"x-measure\": 80.0")
    );
    assert_ne!(
        content_hash(&integer).unwrap(),
        content_hash(&decimal).unwrap()
    );
}

#[test]
fn directive_boundaries_respect_literal_markdown_contexts() {
    let input = jmd("::: callout kind=note\n~~~\n:::\n~~~\n\n<!--\n:::\n-->\n:::\n\n次の段落");
    let doc = round_trip(input.as_bytes());
    assert_eq!(doc_blocks(&doc).len(), 2);
    let children = doc_blocks(&doc)[0].children();
    assert_eq!(known(&children[0]).kind, BlockKind::Code);
    assert!(matches!(&children[1], Block::Unknown {raw} if raw["markdown"] == "<!--\n:::\n-->"));

    let opaque = "::: plugin.note\n<!-- plugin-owned syntax\n:::";
    let doc = round_trip(jmd(&format!("{opaque}\n\n# 次\n")).as_bytes());
    assert!(matches!(&doc_blocks(&doc)[0], Block::Unknown {raw} if raw["markdown"] == opaque));
    assert_eq!(known(&doc_blocks(&doc)[1]).kind, BlockKind::Heading);
}

#[test]
fn jmd_rejects_bare_extension_directives_only_where_a_block_is_parsed() {
    for name in ["plugin.", "x-"] {
        let directive = format!("> ::: {name}\n> 本文\n> :::");
        let source = jmd(&directive);
        let error = load(source.as_bytes()).unwrap_err();
        assert_eq!(error.location, "/body");
        assert_eq!(
            source.lines().nth(error.line - 1),
            Some(format!("> ::: {name}").as_str())
        );
        assert_eq!(error.column, 3);
        let literal = format!("~~~\n::: {name}\n~~~\n\n::: plugin.owner\n::: {name}\n:::\n:::");
        let saved = canonical(&round_trip(jmd(&literal).as_bytes()));
        assert_eq!(
            String::from_utf8(saved)
                .unwrap()
                .matches(&format!("::: {name}\n"))
                .count(),
            2
        );
    }
    for name in [
        "plugin.keiri.summary",
        "x-acme:badge",
        "chart",
        "keiri.summary",
    ] {
        let source = format!("::: {name}\n原文\n:::");
        let doc = round_trip(jmd(&source).as_bytes());
        assert!(
            matches!(&doc_blocks(&doc)[0], Block::Unknown { raw } if raw["markdown"] == source)
        );
    }
}

#[test]
fn jmd_extension_directives_require_a_letter_or_number_in_the_name_token() {
    for &(name, accepted) in EXTENSION_TYPE_NAMES {
        let source = format!("::: {name}\n原文\n:::");
        if accepted {
            let doc = round_trip(jmd(&source).as_bytes());
            assert!(matches!(&doc_blocks(&doc)[0], Block::Unknown { raw }
                if raw["type"] == name && raw["markdown"] == source));
        } else {
            let input = jmd(&format!("> ::: {name} tag=a\n> 原文\n> :::"));
            let err = assert_source_position(&input, ":::", "/body");
            assert!(err.message.contains("name after its prefix"), "{err}");
        }
    }
    let body = "~~~\n::: x--\n~~~\n\n::: plugin.owner\n::: plugin..\n:::\n:::";
    let doc = round_trip(jmd(body).as_bytes());
    let blocks = doc_blocks(&doc);
    assert_eq!(known(&blocks[0]).kind, BlockKind::Code);
    assert!(
        String::from_utf8(canonical(&doc))
            .unwrap()
            .contains("::: x--\n")
    );
    assert!(matches!(&blocks[1], Block::Unknown { raw }
        if raw["markdown"] == "::: plugin.owner\n::: plugin..\n:::\n:::"));
}

#[test]
fn front_matter_large_integers_are_written_as_exact_scalars() {
    let line = format!("x-count: {}", u128::MAX);
    let input = jmd("本文").replace("writing_mode: horizontal", &line);
    let saved = String::from_utf8(canonical(&round_trip(input.as_bytes()))).unwrap();
    assert!(saved.lines().any(|l| l == line));
}

use office_core::{
    pack::{Bindings, ErrorKind, Pack, Registry},
    snapshot::digest,
};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    io::{Cursor, Read, Write},
    sync::{Arc, Barrier},
};
use zip::{CompressionMethod, ZipArchive, ZipWriter, write::SimpleFileOptions};

const EXAMPLE: &[u8] = include_bytes!("../../../docs/examples/power-of-attorney.choba-pack");
const NAME: &str = "power-of-attorney.choba-pack";
const ID: &str = "01KBY400000000000000000000";
const BODY: &str = "templates/delegation.jmd";
const FIELDS: &str = "fields/delegation.json";
const CHECKS: &str = "checks/delegation.json";
const FLOW: &str = "workflows/delegation.json";
const AI: &str = "ai/delegation.txt";

type Members = BTreeMap<String, Vec<u8>>;
fn entries(bytes: &[u8]) -> Members {
    let mut zip = ZipArchive::new(Cursor::new(bytes)).unwrap();
    (0..zip.len())
        .map(|i| {
            let mut file = zip.by_index(i).unwrap();
            let mut bytes = Vec::new();
            file.read_to_end(&mut bytes).unwrap();
            (file.name().into(), bytes)
        })
        .collect()
}
fn encode(m: &Members) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (p, b) in m {
        zip.start_file(
            p,
            SimpleFileOptions::default().compression_method(CompressionMethod::Deflated),
        )
        .unwrap();
        zip.write_all(b).unwrap();
    }
    zip.finish().unwrap().into_inner()
}
fn modify_json(m: &mut Members, path: &str, f: impl FnOnce(&mut Value)) {
    let mut v: Value = serde_json::from_slice(&m[path]).unwrap();
    f(&mut v);
    m.insert(path.into(), serde_json::to_vec_pretty(&v).unwrap());
}
fn with_manifest(f: impl FnOnce(&mut Value)) -> Vec<u8> {
    let mut m = entries(EXAMPLE);
    modify_json(&mut m, "manifest.json", f);
    encode(&m)
}
fn changed(f: impl FnOnce(&mut Members)) -> Vec<u8> {
    let mut m = entries(EXAMPLE);
    f(&mut m);
    let files: Vec<_> = m
        .iter()
        .filter(|(p, _)| *p != "manifest.json")
        .map(|(p, b)| json!({"path":p,"sha256":digest(b)}))
        .collect();
    modify_json(&mut m, "manifest.json", |v| v["files"] = json!(files));
    encode(&m)
}
fn rejected(bytes: &[u8], part: &str) {
    let e = Pack::read(NAME, bytes)
        .err()
        .expect("invalid distribution accepted");
    assert!(
        !e.reason.is_empty() && e.to_string().contains(part),
        "{e}; expected {part}"
    );
}
fn with_instructions(text: &str) -> Vec<u8> {
    changed(|m| {
        m.insert(AI.into(), text.as_bytes().to_vec());
    })
}

#[test]
fn unquoted_source_lines_reject_the_whole_instruction_update() {
    let dir = tempfile::tempdir().unwrap();
    let registry = Registry::new(dir.path());
    let before = registry.import(NAME, EXAMPLE).unwrap();
    for text in [
        "欄を確認する。\n// 注記\n   #!example",
        "欄を確認する。\r<script></script>\r確認する。",
        "例を参照する。\n~~~\nprint(1)\n~~~\n\tconst a = 1",
    ] {
        let error = registry.import(NAME, &with_instructions(text)).unwrap_err();
        assert_eq!(error.path, AI);
        assert!(error.reason.contains("自然言語"));
        assert_eq!(
            registry.list().unwrap().as_slice(),
            std::slice::from_ref(&before)
        );
    }
}

#[test]
fn closed_instruction_fences_round_trip_as_quoted_examples() {
    let text = "欄を確認する。\r\n````text\r\n#!example\r\n```\r\n<script>\r\n````\r\n\
                ~~~js\nprint(1)\n~~~\n例中の execution_hook という語は転記しない。\n\
                ```json\n{\"label\":\"on_open\",\"required\":true}\n```\n";
    let bytes = with_instructions(text);
    let pack = Pack::read(NAME, &bytes).unwrap();
    assert_eq!(pack.details(1)["templates"][0]["ai_instructions"], text);
    let round_trip = pack.write().unwrap();
    assert_eq!(entries(&round_trip), entries(&bytes));
    assert_eq!(
        Pack::read(NAME, &round_trip).unwrap().details(1),
        pack.details(1)
    );
}

#[test]
fn an_unclosed_instruction_fence_does_not_quote_source_lines() {
    for text in [
        "例\n```sh\n#!example",
        "例\n~~~\nprint(1)\n```",
        "例\n````\n<script>\n```",
        "例\n```\nprint(1)\n```まだ本文",
        "例\n```\nprint(1)\n```\n~~~\nprint(2)",
    ] {
        rejected(&with_instructions(text), "自然言語");
    }
    assert!(Pack::read(NAME, &with_instructions("例\n~~~\n欄を確認する。")).is_ok());
}

#[test]
fn instruction_fences_never_exempt_structural_declarations_or_binary_content() {
    for declaration in [
        r#"例 {"outer": [{"execution_hook": "example"}]}"#,
        "{\n  \"operation\":\n  \"load_plugin\"\n}",
        "auto_fetch: true",
        "type: image\nsrc: https://example.invalid/sample",
        "plugin:\n  load: example",
        "MZ example",
        "%PDF-1.0",
        "例\u{1b}示",
    ] {
        for (open, close) in [("", ""), ("```json\n", "\n```"), ("~~~\n", "\n~~~")] {
            rejected(
                &with_instructions(&format!("説明\n{open}{declaration}{close}")),
                AI,
            );
        }
    }
}

#[test]
fn signature_prefixed_identifiers_round_trip_in_prose_and_fenced_examples() {
    let identifiers = "MZ-3 型の様式番号を参照する。\r\nMZ_4、MZ-5 を併記する。\r\n\
                       MZa を確認する。\nMZ7 を転記する。\nRar!A の欄を使う。\n\
                       %PDF-1A の記入例を参照する。\r\n%PDF-1.\n%PDF-A\n%PDF-12A.3\n%PDF-12.３";
    for text in [
        identifiers.to_owned(),
        "%PDF-A の説明で %PDF-12.34 に言及する。".to_owned(),
        format!("例\r\n~~~text\r\n{identifiers}\r\n~~~\r\n"),
    ] {
        let bytes = with_instructions(&text);
        let pack = Pack::read(NAME, &bytes).unwrap();
        assert_eq!(pack.details(1)["templates"][0]["ai_instructions"], text);
        let saved = pack.write().unwrap();
        assert_eq!(entries(&saved)[AI], text.as_bytes());
        assert_eq!(
            Pack::read(NAME, &saved).unwrap().details(1),
            pack.details(1)
        );
    }
}

#[test]
fn standalone_signatures_and_pdf_versions_reject_the_whole_instruction() {
    for line in [
        "MZ",
        "MZ example",
        "MZ\t型",
        "MZ.3",
        "MZ型",
        "Rar!",
        "%PDF-",
        "%PDF- example",
        "%PDF-1.7",
        "%PDF-2.0 以降",
    ] {
        for text in [
            line.to_owned(),
            format!("説明\n{line}"),
            format!("例\r\n```\r\n{line}\r\n```"),
        ] {
            rejected(&with_instructions(&text), AI);
        }
    }
}

#[test]
fn multi_digit_pdf_version_prefixes_reject_the_whole_pack() {
    let dir = tempfile::tempdir().unwrap();
    let registry = Registry::new(dir.path());
    for text in [
        "%PDF-10.0",
        "説明\n%PDF-1.17",
        "説明\n%PDF-12.34",
        "例\r\n```text\r\n%PDF-10.0\r\n```",
        "例\n~~~\n%PDF-123456789012345678901234567890.045draft\n~~~",
    ] {
        let error = registry
            .import(NAME, &with_instructions(text))
            .expect_err(text);
        assert_eq!(error.path, AI, "{text}");
    }
    assert!(registry.list().unwrap().is_empty());
}

#[test]
fn an_identifier_suffix_still_requires_plain_utf8_instructions() {
    for prefix in [
        b"\x7fELF".as_slice(),
        b"PK\x03\x04",
        b"PK\x05\x06",
        b"7z\xbc\xaf",
        b"\x1f\x8b",
        b"\0asm",
        b"\xd0\xcf\x11\xe0",
    ] {
        for (open, close) in [("", ""), ("~~~\n", "\n~~~")] {
            let bytes = [open.as_bytes(), prefix, b"-3", close.as_bytes()].concat();
            let pack = changed(|members| {
                members.insert(AI.into(), bytes);
            });
            rejected(&pack, AI);
        }
    }
}

#[test]
fn truncated_archive_reports_its_filename_and_the_original_zip_error() {
    let truncated = &EXAMPLE[..EXAMPLE.len() - 22];
    let cause = ZipArchive::new(Cursor::new(truncated)).unwrap_err();
    let error = Pack::read("copy.choba-pack", truncated).err().unwrap();
    assert_eq!(error.path, "copy.choba-pack");
    assert_eq!(error.reason, cause.to_string());
}

#[test]
fn import_checks_all_three_identifiers_without_format_fallback() {
    assert!(Pack::read(NAME, EXAMPLE).is_ok());
    for ext in ["delegation.jmd", "pack.CHOBA-PACK", "pack.choba-pack.zip"] {
        assert!(Pack::read(ext, EXAMPLE).is_err());
    }
    rejected(b"plain text", "ZIP");
    rejected(
        include_bytes!("../../../tests/fixtures/package/image.jmd"),
        "",
    );
    rejected(&with_manifest(|v| v["kind"] = json!("document")), "kind");
    rejected(
        &with_manifest(|v| v["main"] = json!("document.jmd")),
        "manifest.json",
    );
}
#[test]
fn inventory_requires_each_path_once_even_when_digests_differ() {
    for hash in [None, Some("a".repeat(64))] {
        let bytes = with_manifest(|v| {
            let mut row = v["files"][0].clone();
            if let Some(h) = hash {
                row["sha256"] = json!(h);
            }
            v["files"].as_array_mut().unwrap().push(row);
        });
        rejected(&bytes, "");
    }
    rejected(
        &with_manifest(|v| v["files"][0]["sha256"] = json!("0".repeat(64))),
        BODY,
    );
    let mut m = entries(EXAMPLE);
    m.remove(AI);
    rejected(&encode(&m), AI);
    let mut m = entries(EXAMPLE);
    m.insert("ai/addendum.txt".into(), b"notice".to_vec());
    rejected(&encode(&m), "ai/addendum.txt");
    rejected(
        &changed(|m| {
            m.remove(FLOW);
        }),
        "manifest.json",
    );
    rejected(
        &changed(|m| {
            let v = m.remove(FLOW).unwrap();
            m.insert("workflows/other.json".into(), v);
        }),
        "workflows/delegation",
    );
}
#[test]
fn only_safe_regular_zip_members_with_consistent_headers_are_accepted() {
    for path in [
        "/ai/name.txt",
        "../fields/x.json",
        "ai/../x.txt",
        "ai\\name.txt",
        "ai/",
        "bin/run",
    ] {
        let mut m = entries(EXAMPLE);
        m.insert(path.into(), vec![]);
        rejected(&encode(&m), "");
    }
    let zip = ZipArchive::new(Cursor::new(EXAMPLE)).unwrap();
    let mut zip = zip;
    let member = zip.by_name(AI).unwrap();
    let c = member.central_header_start() as usize;
    let l = member.header_start() as usize;
    for mode in [0o120777_u32, 0o010644, 0o040644, 0o100755] {
        let mut bytes = EXAMPLE.to_vec();
        bytes[c + 38..c + 42].copy_from_slice(&(mode << 16).to_le_bytes());
        rejected(&bytes, AI);
    }
    for (offset, value) in [(c + 8, 1), (l + 6, 1), (c + 10, 99), (l + 8, 99)] {
        let mut bytes = EXAMPLE.to_vec();
        bytes[offset] = value;
        rejected(&bytes, AI);
    }
    // The last member in the sample can also carry a streaming descriptor.
    // Check every copy of its declared sizes, including the bytes after its data.
    let central = (member.data_start() + member.compressed_size()) as usize;
    let mut streaming = EXAMPLE.to_vec();
    streaming[l + 6] |= 8;
    streaming[c + 8] |= 8;
    streaming[l + 14..l + 26].fill(0);
    let mut descriptor = b"PK\x07\x08".to_vec();
    descriptor.extend_from_slice(&EXAMPLE[c + 16..c + 28]);
    let eocd = streaming.len() - 22;
    streaming[eocd + 16..eocd + 20]
        .copy_from_slice(&((central + descriptor.len()) as u32).to_le_bytes());
    streaming.splice(central..central, descriptor);
    Pack::read(NAME, &streaming).unwrap();
    streaming[central + 12] ^= 1;
    rejected(&streaming, AI);
    // A second central record for the same local member must not be
    // silently collapsed by the ZIP library's name index.
    let end = EXAMPLE.len() - 22;
    let duplicate = &EXAMPLE[c..c + 46 + AI.len()];
    let mut bytes = EXAMPLE.to_vec();
    bytes.splice(end..end, duplicate.iter().copied());
    let pos = end + duplicate.len();
    for o in [8, 10] {
        bytes[pos + o..pos + o + 2].copy_from_slice(&7u16.to_le_bytes());
    }
    let old = u32::from_le_bytes(EXAMPLE[end + 12..end + 16].try_into().unwrap());
    bytes[pos + 12..pos + 16].copy_from_slice(&(old + duplicate.len() as u32).to_le_bytes());
    rejected(&bytes, "ZIP");
}
#[test]
fn executable_content_rejects_the_entire_update_including_rehashed_payloads() {
    let dir = tempfile::tempdir().unwrap();
    let reg = Registry::new(dir.path());
    let initial = reg.import(NAME, EXAMPLE).unwrap();
    for (path, bytes) in [
        (AI, b"\x7fELF inert signature".as_slice()),
        (AI, b"#!inert\n"),
        (AI, EXAMPLE),
        (FLOW, br#"{"presets":[],"on_open":{"macro":"inert"}}"#),
        (
            CHECKS,
            br#"{"rules":[],"extension":{"load_plugin":"inert"}}"#,
        ),
    ] {
        let bad = changed(|m| {
            m.insert(path.into(), bytes.to_vec());
            modify_json(m, "manifest.json", |v| v["version"] = json!("1.0.1"));
        });
        let e = reg.import(NAME, &bad).unwrap_err();
        assert!(e.path.contains(path), "{e}");
        assert_eq!(
            reg.list().unwrap().as_slice(),
            std::slice::from_ref(&initial)
        );
    }
    for instruction in [
        json!({"macro":"placeholder"}),
        json!({"execution_hook":"placeholder"}),
        json!({"external_reference":{"auto_fetch":true}}),
        json!({"plugin":{"load":"placeholder"}}),
    ] {
        let bytes = changed(|m| modify_json(m, CHECKS, |v| v["extension"] = instruction));
        let err = reg.import(NAME, &bytes).unwrap_err();
        assert!(err.path.contains(CHECKS), "{err}");
    }
    for extra in [
        "\n![remote](https://example.invalid/image.png)\n",
        "\n<script></script>\n",
    ] {
        rejected(
            &changed(|m| m.get_mut(BODY).unwrap().extend(extra.as_bytes())),
            BODY,
        );
    }
    rejected(
        &with_manifest(|v| v["x-extension"] = json!({"required_features":["unavailable"]})),
        "required_features",
    );
}
#[test]
fn fields_rules_and_workflows_validate_references_types_modes_and_versions() {
    for (path, ptr, value) in [
        (FIELDS, "/fields/0/type", json!("file")),
        (FIELDS, "/fields/0/name", json!("未知")),
        (FIELDS, "/fields/1/required", json!(1)),
        (CHECKS, "/rules/0/kind", json!("other")),
        (CHECKS, "/rules/0/field", json!("日付")),
        (FLOW, "/presets/0/graph_id", json!("signing")),
        (FLOW, "/presets/0/graph_version", json!("2")),
        (FLOW, "/presets/0/steps/0/quorum", json!("any")),
        (FLOW, "/presets/0/steps/0/remind_on_deadline", json!(false)),
    ] {
        rejected(
            &changed(|m| modify_json(m, path, |v| *v.pointer_mut(ptr).unwrap() = value)),
            path,
        );
    }
    rejected(
        &changed(|m| {
            modify_json(m, FIELDS, |v| {
                v["fields"][1]["default"] = json!("2026-02-29")
            })
        }),
        FIELDS,
    );
    rejected(
        &changed(|m| modify_json(m, FIELDS, |v| v["fields"][0]["fill"] = json!("today"))),
        FIELDS,
    );
    rejected(
        &changed(|m| {
            let s = String::from_utf8(m[BODY].clone())
                .unwrap()
                .replace("{{field:宛名}}", "{{field:欠落}}");
            m.insert(BODY.into(), s.into_bytes());
        }),
        FIELDS,
    );
    rejected(&with_manifest(|v| v["schema_version"] = json!("1.1")), BODY);
    rejected(
        &changed(|m| {
            m.insert(CHECKS.into(), br#"{"rules":[],"rules":[]}"#.to_vec());
        }),
        "duplicate",
    );
}
#[test]
fn future_minor_and_unknown_values_round_trip_without_reserializing_other_members() {
    let input = changed(|m| {
        modify_json(m, "manifest.json", |v| {
            v["pack_version"] = json!("1.27");
            v["note"] = json!([2, null, 1]);
        });
        modify_json(m, FIELDS, |v| {
            v["fields"][0]["notes"] = json!({"labels":[2,null,1]})
        });
    });
    let mut m = entries(&input);
    modify_json(&mut m, "manifest.json", |v| {
        v["files"][0]["unknown"] = json!([3, 2, 1])
    });
    let p = Pack::read(NAME, &encode(&m)).unwrap();
    assert_eq!(entries(&p.write().unwrap()), m);
    assert!(
        p.edit_json(FIELDS, "/fields/0", json!({"required":false}))
            .is_err()
    );
    let after = entries(
        &p.edit_json(FIELDS, "/fields/0/required", json!(false))
            .unwrap(),
    );
    for (path, bytes) in &m {
        if path != FIELDS && path != "manifest.json" {
            assert_eq!(&after[path], bytes);
        }
    }
    let v: Value = serde_json::from_slice(&after[FIELDS]).unwrap();
    assert_eq!(v["fields"][0]["notes"]["labels"], json!([2, null, 1]));
    let manifest: Value = serde_json::from_slice(&after["manifest.json"]).unwrap();
    let mut before = p.manifest().clone();
    let row = before["files"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|r| r["path"] == FIELDS)
        .unwrap();
    row["sha256"] = json!(digest(&after[FIELDS]));
    assert_eq!(before, manifest);
}
#[test]
fn registry_serializes_racing_versions_and_never_exposes_mixed_components() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let reg = Registry::new(root);
    let initial = reg.import(NAME, EXAMPLE).unwrap();
    assert_eq!(
        reg.import("copy.choba-pack", &encode(&entries(EXAMPLE)))
            .unwrap(),
        initial
    );
    assert!(
        reg.import(NAME, &with_manifest(|v| v["name"] = json!("別名")))
            .is_err()
    );
    let gate = Arc::new(Barrier::new(2));
    std::thread::scope(|scope| {
        for version in ["1.0.2", "1.0.10"] {
            let g = gate.clone();
            scope.spawn(move || {
                let bytes = changed(|m| {
                    modify_json(m, "manifest.json", |v| v["version"] = json!(version));
                    m.insert(AI.into(), version.as_bytes().to_vec());
                });
                g.wait();
                let _ = Registry::new(root).import(NAME, &bytes);
            });
        }
    });
    let active = reg.list().unwrap();
    assert_eq!(active.len(), 1);
    assert_eq!(active[0]["version"], "1.0.10");
    assert_eq!(active[0]["templates"][0]["ai_instructions"], "1.0.10");
    assert!(reg.import(NAME, EXAMPLE).is_err());
    assert!(
        reg.import(NAME, &with_manifest(|v| v["name"] = json!("別名")))
            .is_err()
    );
    reg.remove(ID).unwrap();
    assert!(reg.list().unwrap().is_empty());
    assert!(reg.get(ID).is_err());
    assert!(
        reg.import(NAME, &with_manifest(|v| v["name"] = json!("別名")))
            .is_err()
    );
}
#[test]
fn field_resolution_uses_typed_explicit_values_then_bindings_then_defaults() {
    let bytes = changed(|m| {
        modify_json(m, FIELDS, |v| {
            v["fields"][0]["default"] = json!("既定");
            v["fields"][1]["default"] = json!("2000-01-01");
            v["fields"][2]["required"] = json!(false);
        })
    });
    let p = Pack::read(NAME, &bytes).unwrap();
    let t = p.template("delegation").unwrap();
    let mut bindings = Bindings::default();
    bindings
        .company
        .insert("representative_name".into(), json!("本人"));
    bindings.partner.insert("name".into(), json!("取引先"));
    for (explicit, expected) in [(json!({"宛名":"入力"}), "入力"), (json!({}), "取引先")] {
        let r = t.resolve(&json!({"fields":explicit}), &bindings).unwrap();
        assert_eq!(r.fields["宛名"], expected);
        assert_eq!(r.fields["記名押印"], "本人");
        assert_eq!(r.fields["委任事項"], "");
    }
    bindings.partner.clear();
    assert_eq!(
        t.resolve(&json!({}), &bindings).unwrap().fields["宛名"],
        "既定"
    );
    assert!(
        t.resolve(&json!({"fields":{"日付":"2025-02-29"}}), &bindings)
            .is_err()
    );
    assert!(
        t.resolve(&json!({"fields":{"記名押印":" "}}), &bindings)
            .is_err()
    );
    let r = t
        .resolve(&json!({"fields":{"委任事項":"字".repeat(121)}}), &bindings)
        .unwrap();
    assert_eq!(r.warnings.len(), 1);
}

fn sheet_variant(formula: &str, invoice: bool) -> Vec<u8> {
    changed(|m| {
        m.remove(BODY);
        let mut book: Value =
            serde_json::from_slice(include_bytes!("../../../tests/fixtures/invoice.jsheet"))
                .unwrap();
        let mut layout = book["sheets"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["kind"] == "layout")
            .unwrap()
            .clone();
        layout["cells"] = json!([
            {"ref":"A1","value":"{{field:個数}}"},
            {"ref":"A2","value":"{{field:確認}}"},
            {"ref":"A3","value":[{"t":"field","name":"宛名"}]},
            {"ref":"A4","value":formula}
        ]);
        book["sheets"] = json!([layout]);
        book.as_object_mut().unwrap().remove("named_ranges");
        m.insert(
            "templates/delegation.jsheet".into(),
            serde_json::to_vec(&book).unwrap(),
        );
        modify_json(m, FIELDS, |v| {
            v["fields"] = json!([
                {"name":"個数","type":"integer","required":true},
                {"name":"確認","type":"boolean","required":true},
                {"name":"宛名","type":"text","fill":"document_number","required":true}
            ])
        });
        modify_json(m, CHECKS, |v| {
            v["rules"] = if invoice {
                json!([{"kind":"invoice-jp","severity":"error"}])
            } else {
                json!([])
            }
        });
    })
}
#[test]
fn sheet_slots_preserve_zero_false_and_literal_text_and_check_unselected_formula_branches() {
    let p = Pack::read(NAME, &sheet_variant("=IF(1=1,A1,ABS(2))", false)).unwrap();
    let bindings = Bindings {
        document_number: Some("12".into()),
        ..Default::default()
    };
    let t = p.template("delegation").unwrap();
    let mut data = json!({"fields":{"個数":0,"確認":false}});
    assert!(t.needs_number(&data));
    let (generated, values) = p
        .generate(
            "delegation",
            data.clone(),
            "委任状",
            "user:author",
            &bindings,
        )
        .unwrap();
    let book: Value = serde_json::from_slice(&generated.bytes).unwrap();
    let cells = &book["sheets"][0]["cells"];
    assert_eq!(cells[0]["value"], 0);
    assert_eq!(cells[1]["value"], false);
    assert_eq!(cells[2]["value"][0]["text"], "12");
    let contract = t.submission_data(&values).unwrap();
    let read = office_core::load(&generated.bytes).unwrap();
    assert_eq!(
        office_core::pack::validate_saved(&read, contract)
            .unwrap()
            .fields,
        values.fields
    );
    data["fields"]["宛名"] = json!("=1 + {{field:個数}}");
    assert!(!t.needs_number(&data));
    let (out, _) = p
        .generate(
            "delegation",
            data.clone(),
            "委任状",
            "user:author",
            &bindings,
        )
        .unwrap();
    let literal: Value = serde_json::from_slice(&out.bytes).unwrap();
    assert_eq!(
        literal["sheets"][0]["cells"][2]["value"][0]["text"],
        data["fields"]["宛名"]
    );
    let invalid = Pack::read(NAME, &sheet_variant("=1", true)).unwrap();
    assert!(
        invalid
            .generate("delegation", data, "委任状", "user:author", &bindings)
            .is_err()
    );
    rejected(&sheet_variant("=IF(1=1,0,UNKNOWN())", false), "UNKNOWN");
}
#[test]
fn saved_input_rules_follow_the_original_document_without_the_registry() {
    let bytes = changed(|m| {
        modify_json(m, CHECKS, |v| {
            v["rules"][0]["limit"] = json!(3);
            v["rules"][0]["severity"] = json!("error");
        })
    });
    let p = Pack::read(NAME, &bytes).unwrap();
    let data = json!({"fields":{"宛名":"先方","委任事項":"受取り","記名押印":"本人"}});
    let (doc, values) = p
        .generate(
            "delegation",
            data,
            "委任状",
            "user:author",
            &Bindings::default(),
        )
        .unwrap();
    let contract = p
        .template("delegation")
        .unwrap()
        .submission_data(&values)
        .unwrap();
    drop(p);
    let text = String::from_utf8(doc.bytes).unwrap();
    let ok = office_core::load(text.as_bytes()).unwrap();
    assert_eq!(
        office_core::pack::validate_saved(&ok, contract.clone())
            .unwrap()
            .fields,
        values.fields
    );
    for term in ["", "長過ぎる文字列"] {
        let updated = office_core::load(text.replace("受取り", term).as_bytes()).unwrap();
        let e = office_core::pack::validate_saved(&updated, contract.clone())
            .err()
            .unwrap();
        assert!(
            e.path.contains("委任事項") || e.path.contains("blocks"),
            "{e}"
        );
    }
}
#[test]
fn original_document_major_is_checked_before_migration_and_pack_text_edits_preserve_others() {
    let bytes = changed(|m| {
        let source = String::from_utf8(m[BODY].clone())
            .unwrap()
            .replace("format_version: \"1.0\"", "format_version: \"0.9\"");
        m.insert(BODY.into(), source.into_bytes());
        modify_json(m, "manifest.json", |v| v["schema_version"] = json!("0.9"));
    });
    let p = Pack::read(NAME, &bytes).unwrap();
    let data = json!({"fields":{"宛名":"宛先","委任事項":"資料","記名押印":"本人"}});
    let (doc, _) = p
        .generate(
            "delegation",
            data,
            "委任状",
            "user:author",
            &Bindings::default(),
        )
        .unwrap();
    assert_eq!(
        office_core::load(&doc.bytes).unwrap().version().as_str(),
        "1.0"
    );
    assert_eq!(entries(&p.write().unwrap()), entries(&bytes));
    let before = entries(&bytes);
    let after = entries(&p.edit_text(AI, 0..0, "注記。\n").unwrap());
    assert!(after[AI].starts_with("注記。\n".as_bytes()));
    for (path, raw) in before {
        if path != AI && path != "manifest.json" {
            assert_eq!(after[&path], raw);
        }
    }
}

#[test]
fn manual_files_never_register_and_persisted_bytes_pass_the_same_validator() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join(NAME), EXAMPLE).unwrap();
    let reg = Registry::new(dir.path());
    assert!(reg.list().unwrap().is_empty());
    reg.import(NAME, EXAMPLE).unwrap();
    let db = rusqlite::Connection::open(dir.path().join(".office-packs.sqlite3")).unwrap();
    db.execute(
        "UPDATE packs SET archive=?",
        [b"inert invalid archive".as_slice()],
    )
    .unwrap();
    let damaged = reg.get(ID).err().unwrap();
    assert_eq!(
        reg.list().unwrap(),
        [json!({
            "pack_id": ID, "status": "corrupt", "reason": damaged.to_string(), "templates": []
        })]
    );
    let substitute = with_manifest(|v| v["name"] = json!("different"));
    db.execute("UPDATE packs SET archive=?", [substitute])
        .unwrap();
    let substituted = reg.get(ID).err().unwrap();
    assert_ne!(substituted.reason, damaged.reason);
    assert_eq!(reg.list().unwrap()[0]["reason"], substituted.to_string());
    let repaired = reg.import(NAME, EXAMPLE).unwrap();
    assert_eq!(reg.list().unwrap(), [repaired]);
}

#[test]
fn removal_distinguishes_an_absent_registration_from_a_deleted_row() {
    let dir = tempfile::tempdir().unwrap();
    let reg = Registry::new(dir.path());
    let absent = || {
        let e = reg.remove(ID).unwrap_err();
        assert_eq!(e.kind, ErrorKind::NotRegistered);
        assert_eq!(e.path, ID);
        assert!(e.reason.contains("登録されていません"));
    };
    absent();
    assert!(!dir.path().join(".office-packs.sqlite3").exists());
    reg.import(NAME, EXAMPLE).unwrap();
    reg.remove(ID).unwrap();
    absent();
    assert!(
        reg.import(NAME, &with_manifest(|v| v["name"] = json!("別内容")))
            .is_err()
    );
}

#[test]
fn manifest_identity_compares_values_without_losing_decimal_precision() {
    let dir = tempfile::tempdir().unwrap();
    let reg = Registry::new(dir.path());
    let with_numbers =
        |raw: &str| with_manifest(|v| v["x-values"] = serde_json::from_str(raw).unwrap());
    let initial = reg
        .import(NAME, &with_numbers("[1,-0.0,1000,9007199254740993]"))
        .unwrap();
    assert_eq!(
        reg.import(NAME, &with_numbers("[1.000,0,1e3,9007199254740993.00]"))
            .unwrap(),
        initial
    );
    assert!(
        reg.import(NAME, &with_numbers("[1,0,1000,9007199254740992]"))
            .is_err()
    );
}

#[test]
fn empty_optional_paragraph_keeps_its_id_and_can_be_edited_after_removal() {
    let bytes = changed(|m| {
        modify_json(m, FIELDS, |v| v["fields"][2]["required"] = json!(false));
        let text = String::from_utf8(m[BODY].clone())
            .unwrap()
            .replace("委任事項　{{field:委任事項}}", "{{field:委任事項}}");
        m.insert(BODY.into(), text.into_bytes());
    });
    let pack = Pack::read(NAME, &bytes).unwrap();
    let (out, fields) = pack
        .generate(
            "delegation",
            json!({"fields":{"宛名":"先方","記名押印":"本人"}}),
            "委任状",
            "user:author",
            &Bindings::default(),
        )
        .unwrap();
    assert_eq!(fields.fields["委任事項"], "");
    let contract = pack
        .template("delegation")
        .unwrap()
        .submission_data(&fields)
        .unwrap();
    drop(pack);
    let generated = String::from_utf8(out.bytes).unwrap();
    assert!(generated.contains('\u{200b}'));
    for (edit, expected) in [("\u{200b}", ""), ("資料\u{200b}", "資料"), ("追記", "追記")] {
        let doc = office_core::load(generated.replace('\u{200b}', edit).as_bytes()).unwrap();
        let saved = office_core::pack::validate_saved(&doc, contract.clone()).unwrap();
        assert_eq!(saved.fields["委任事項"], expected);
    }
}

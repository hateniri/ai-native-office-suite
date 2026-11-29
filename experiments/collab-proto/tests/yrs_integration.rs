use collab_proto::{
    Id, Op, block_id,
    integration::{JmdSession, Revival, SheetTrial, measure},
};
use office_core::{
    Block, Document, Inline, SaveMode, Sheet, TableSheet, load, operations::block_text, save,
};
use serde_json::{Value, json};
use std::{collections::BTreeSet, fs, process::Command};

fn doc(bytes: &[u8]) -> office_core::DocFile {
    let Document::Doc(doc) = load(bytes).unwrap() else {
        unreachable!()
    };
    doc
}
fn insert_text(id: Id, text: &str) -> Op {
    Op::Splice {
        id,
        at: 0,
        delete: 0,
        text: text.into(),
    }
}
fn set(id: Id, key: &str, value: &str) -> Op {
    Op::SetAttr {
        id,
        key: key.into(),
        value: value.into(),
    }
}
fn sessions<const N: usize>(source: &[u8], actors: [u8; N]) -> [JmdSession; N] {
    let initial = JmdSession::import(source).unwrap();
    actors.map(|a| JmdSession::join(a, &initial).unwrap())
}
fn invoice() -> TableSheet {
    let bytes = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/fixtures/invoice.jsheet"
    ));
    let Document::Sheet(s) = load(bytes).unwrap() else {
        unreachable!()
    };
    let Sheet::Table(t) = s.sheets.into_iter().next().unwrap() else {
        unreachable!()
    };
    t
}

#[test]
fn weekly_keeps_all_original_ids_rich_content_typed_attrs_and_unknowns() {
    let unknown = "::: plugin.future code=9\n  注記の {将来|しょうらい} 記法\n:::";
    let source = format!(
        "{}\n{unknown}\n",
        std::str::from_utf8(measure::WEEKLY).unwrap().replace(
            "writing_mode: horizontal",
            "writing_mode: horizontal\nx-future: {flags: [3, null]}"
        )
    );
    let mut expected = doc(source.as_bytes());
    let [mut a, mut b, mut c] = sessions(source.as_bytes(), [1, 25, 50]);
    assert_eq!(
        a.snapshot().unwrap(),
        save(&Document::Doc(expected.clone()), SaveMode::SingleText).unwrap()
    );
    let first = expected.blocks[0].id().unwrap();
    let rich = expected.blocks[1].id().unwrap();
    let val = "再確認 🌱";
    let edited = a.edit(&insert_text(first, val)).unwrap();
    let attributed = b.edit(&set(rich, "audience", "全部署")).unwrap();
    // A projected string must not flatten a ruby, a link or its footnote.
    let before = c.state_vector();
    assert!(c.edit(&insert_text(rich, "壊れない")).is_err());
    assert_eq!(before, c.state_vector());
    let title = format!("{val}{}", block_text(&expected.blocks[0]));
    let Block::Known(heading) = &mut expected.blocks[0] else {
        unreachable!()
    };
    heading.content = vec![Inline::text(title)];
    let Block::Known(para) = &mut expected.blocks[1] else {
        unreachable!()
    };
    para.attrs.insert("audience".into(), "全部署".into());
    let golden = save(&Document::Doc(expected.clone()), SaveMode::SingleText).unwrap();
    let dir = tempfile::tempdir().unwrap();
    for peer in [&mut a, &mut b, &mut c] {
        peer.receive(&attributed).unwrap();
        peer.receive(&edited).unwrap();
        let path = dir.path().join(format!("{}.jmd", peer.actor()));
        peer.save_jmd(&path).unwrap();
        let bytes = fs::read(path).unwrap();
        assert_eq!(bytes, golden);
        let actual = doc(&bytes);
        assert_eq!(actual, expected);
        assert!(
            matches!(actual.blocks.last(), Some(Block::Unknown{raw}) if raw["markdown"] == unknown)
        );
    }
}

#[test]
fn empty_inserted_paragraph_continues_after_snapshot_and_native_resume() {
    let [mut a, mut b] = sessions(measure::WEEKLY, [2, 49]);
    let id = block_id(2, 42);
    let frame = a
        .edit(&Op::Insert {
            id,
            after: None,
            text: String::new(),
        })
        .unwrap();
    b.receive(&frame).unwrap();
    let bytes = a.snapshot().unwrap();
    assert_eq!(b.snapshot().unwrap(), bytes);
    assert_eq!(doc(&bytes).blocks[0].id(), Some(id));
    let [mut imported] = sessions(&bytes, [3]);
    let mut restored = JmdSession::join(2, &a.state()).unwrap();
    let op = insert_text(id, "𠮷野");
    imported.edit(&op).unwrap();
    let frame = restored.edit(&op).unwrap();
    b.receive(&frame).unwrap();
    assert_eq!(b.snapshot().unwrap(), imported.snapshot().unwrap());
    assert_eq!(block_text(&doc(&b.snapshot().unwrap()).blocks[0]), "𠮷野");
}

#[test]
fn checkpoint_recovers_unsaved_jmd_and_a_stable_inbox_in_a_new_process() {
    let [mut a, mut b, mut c] = sessions(measure::WEEKLY, [1, 2, 50]);
    let id = doc(measure::WEEKLY).blocks[0].id().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let canonical = dir.path().join("accepted.jmd");
    a.save_jmd(&canonical).unwrap();
    let committed = fs::read(&canonical).unwrap();
    let deleted_a = a.edit(&Op::Delete { id }).unwrap();
    let deleted_b = b.edit(&Op::Delete { id }).unwrap();
    let kept = c.edit(&insert_text(id, "未保存の修正")).unwrap();
    let mut expected_inbox = BTreeSet::new();
    for recipient in [1, 2] {
        expected_inbox.insert(Revival {
            recipient,
            block: id,
            delete_sequence: 1,
        });
    }
    let cp = dir.path().join("draft.yrs");
    a.checkpoint(&cp).unwrap();
    drop(a);
    let mut a = JmdSession::resume(&cp).unwrap();
    for p in [&mut a, &mut b, &mut c] {
        for f in [&kept, &deleted_b, &deleted_a, &deleted_a] {
            p.receive(f).unwrap();
        }
    }
    // A later edit advances the live frontier before anyone opens the inbox.
    let after = c.edit(&set(id, "status", "復活済み")).unwrap();
    let mut checkpoint_sizes = Vec::new();
    for p in [&mut a, &mut b, &mut c] {
        p.receive(&after).unwrap();
        p.checkpoint(&cp).unwrap();
        checkpoint_sizes.push(fs::metadata(&cp).unwrap().len());
        let output = dir.path().join("recovered.jmd");
        let child = Command::new(env!("CARGO_BIN_EXE_yrs-integration"))
            .arg("resume")
            .arg(&cp)
            .arg(&output)
            .output()
            .unwrap();
        assert!(
            child.status.success(),
            "{}",
            String::from_utf8_lossy(&child.stderr)
        );
        let report: Value = serde_json::from_slice(&child.stdout).unwrap();
        assert_eq!(report["actor"], p.actor());
        assert_eq!(
            report["notices"],
            json!(
                expected_inbox
                    .iter()
                    .filter(|n| n.recipient == p.actor())
                    .collect::<Vec<_>>()
            )
        );
        let recovered = fs::read(output).unwrap();
        assert_eq!(recovered, p.snapshot().unwrap());
        assert_ne!(recovered, committed);
        let restored = JmdSession::resume(&cp).unwrap();
        assert_eq!(restored.notifications(), expected_inbox);
        let Block::Known(heading) = &doc(&recovered).blocks[0] else {
            unreachable!()
        };
        assert_eq!(heading.id, id);
        assert_eq!(heading.attrs["status"], "復活済み");
    }
    assert_eq!(fs::read(canonical).unwrap(), committed);
    println!(
        "restart {}",
        json!({"saved_jmd_bytes":committed.len(),"unsaved_jmd_bytes":a.snapshot().unwrap().len(),
        "checkpoint_bytes":checkpoint_sizes,"recipients":[1,2],"sha256":office_core::snapshot::digest(&a.snapshot().unwrap())})
    );
    let del_again = a.edit(&Op::Delete { id }).unwrap();
    b.receive(&del_again).unwrap();
    b.receive(&kept).unwrap();
    b.checkpoint(&cp).unwrap();
    let mut reopened = JmdSession::resume(&cp).unwrap();
    assert!(
        doc(&reopened.snapshot().unwrap())
            .blocks
            .iter()
            .all(|b| b.id() != Some(id))
    );
    assert_eq!(reopened.notifications(), expected_inbox);
    let next = doc(measure::WEEKLY).blocks[3].id().unwrap();
    let late = reopened.edit(&insert_text(next, "引継ぎ")).unwrap();
    a.receive(&late).unwrap();
    assert_eq!(reopened.snapshot().unwrap(), a.snapshot().unwrap());
}

#[test]
fn saved_nfc_offsets_work_after_another_editor_inserts_a_combining_mark() {
    let id = block_id(1, 71);
    let [mut a, mut b] = sessions(measure::WEEKLY, [1, 50]);
    let initial = a
        .edit(&Op::Insert {
            id,
            after: None,
            text: "かし".into(),
        })
        .unwrap();
    b.receive(&initial).unwrap();
    let accent = b
        .edit(&Op::Splice {
            id,
            at: 1,
            delete: 0,
            text: "\u{3099}".into(),
        })
        .unwrap();
    a.receive(&accent).unwrap();
    let saved = a.snapshot().unwrap();
    assert_eq!(block_text(&doc(&saved).blocks[0]), "がし");
    let [mut from_jmd] = sessions(&saved, [3]);
    let edit = Op::Splice {
        id,
        at: 1,
        delete: 1,
        text: "き".into(),
    };
    b.receive(&a.edit(&edit).unwrap()).unwrap();
    from_jmd.edit(&edit).unwrap();
    assert_eq!(a.snapshot().unwrap(), from_jmd.snapshot().unwrap());
    assert_eq!(b.snapshot().unwrap(), from_jmd.snapshot().unwrap());
    assert_eq!(block_text(&doc(&b.snapshot().unwrap()).blocks[0]), "がき");
    let replace = Op::Splice {
        id,
        at: 0,
        delete: 1,
        text: "は\u{309A}".into(),
    };
    b.receive(&a.edit(&replace).unwrap()).unwrap();
    assert_eq!(block_text(&doc(&b.snapshot().unwrap()).blocks[0]), "ぱき");
}

#[test]
fn two_writers_cannot_duplicate_a_cluster_at_an_unrepresentable_nfc_boundary() {
    let [mut a, mut b] = sessions(measure::WEEKLY, [1, 2]);
    let id = block_id(1, 72);
    b.receive(
        &a.edit(&Op::Insert {
            id,
            after: None,
            text: "a\u{0315}Z".into(),
        })
        .unwrap(),
    )
    .unwrap();
    b.receive(
        &a.edit(&Op::Splice {
            id,
            at: 2,
            delete: 0,
            text: "\u{0300}".into(),
        })
        .unwrap(),
    )
    .unwrap();
    assert_eq!(
        block_text(&doc(&a.snapshot().unwrap()).blocks[0]),
        "à\u{0315}Z"
    );
    for (peer, text) in [(&mut a, "甲"), (&mut b, "乙")] {
        let before = peer.state_vector();
        assert!(
            peer.edit(&Op::Splice {
                id,
                at: 1,
                delete: 0,
                text: text.into()
            })
            .is_err()
        );
        assert_eq!(before, peer.state_vector());
        assert_eq!(
            block_text(&doc(&peer.snapshot().unwrap()).blocks[0]),
            "à\u{0315}Z"
        );
    }
    b.receive(
        &a.edit(&Op::Splice {
            id,
            at: 0,
            delete: 2,
            text: "界".into(),
        })
        .unwrap(),
    )
    .unwrap();
    assert_eq!(block_text(&doc(&b.snapshot().unwrap()).blocks[0]), "界Z");
}

#[test]
fn persisted_pending_update_is_applied_when_its_dependency_arrives() {
    let [mut a, mut b] = sessions(measure::WEEKLY, [1, 50]);
    let id = doc(measure::WEEKLY).blocks[0].id().unwrap();
    let first = b.edit(&insert_text(id, "甲")).unwrap();
    let second = b.edit(&insert_text(id, "乙")).unwrap();
    let original = a.snapshot().unwrap();
    a.receive(&second).unwrap();
    assert_eq!(a.snapshot().unwrap(), original);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("pending.yrs");
    a.checkpoint(&path).unwrap();
    drop(a);
    let mut a = JmdSession::resume(&path).unwrap();
    a.receive(&first).unwrap();
    assert_eq!(a.snapshot().unwrap(), b.snapshot().unwrap());
    assert!(block_text(&doc(&a.snapshot().unwrap()).blocks[0]).starts_with("乙甲"));
}

#[test]
fn invalid_edits_and_corrupt_checkpoints_leave_the_saved_document_intact() {
    let [mut a] = sessions(measure::WEEKLY, [1]);
    let baseline = a.snapshot().unwrap();
    let parsed = doc(&baseline);
    let id = parsed.blocks[0].id().unwrap();
    for bad in [
        set(id, "level", "9"),
        insert_text(block_id(1, 999), "x"),
        Op::Splice {
            id,
            at: usize::MAX,
            delete: 1,
            text: "x".into(),
        },
        Op::Move {
            id,
            after: Some(id),
        },
        Op::Insert {
            id: parsed.blocks[2].children()[0].id().unwrap(),
            after: None,
            text: "重複".into(),
        },
    ] {
        assert!(a.edit(&bad).is_err());
    }
    assert_eq!(a.snapshot().unwrap(), baseline);
    let state = a.state();
    assert!(JmdSession::join(0, &state).is_err() && JmdSession::join(51, &state).is_err());
    assert!(a.receive(&[]).is_err() && a.diff(&[]).is_err());
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("draft.yrs");
    a.checkpoint(&path).unwrap();
    let mut buf = fs::read(&path).unwrap();
    *buf.last_mut().unwrap() ^= 1;
    fs::write(&path, &buf).unwrap();
    assert!(JmdSession::resume(&path).is_err());
    fs::write(&path, &buf[..8]).unwrap();
    assert!(JmdSession::resume(&path).is_err());
}

#[test]
fn same_cell_keeps_typed_losers_and_causality_overrides_the_actor_tie() {
    let t = invoice();
    let (row, col) = (t.rows[0].id, t.columns[1].id);
    let mut p = SheetTrial::peers(&t, &[1, 25, 50]).unwrap();
    let frames: Vec<_> = p
        .iter_mut()
        .zip([json!(12), json!(0), json!(7.5)])
        .map(|(p, v)| p.set(row, col, v).unwrap())
        .collect();
    for (i, peer) in p.iter_mut().enumerate() {
        for j in [i, (i + 2) % 3, (i + 1) % 3, i] {
            peer.receive(&frames[j]).unwrap();
        }
        let state = peer.cell(row, col).unwrap();
        assert_eq!(state.value, json!(7.5));
        assert_eq!(
            state
                .history
                .iter()
                .map(|(a, _, v)| (*a, v.clone()))
                .collect::<Vec<_>>(),
            vec![
                (0, json!(3)),
                (1, json!(12)),
                (25, json!(0)),
                (50, json!(7.5))
            ]
        );
    }
    let causal = p[0].set(row, col, Value::Null).unwrap();
    for peer in &mut p {
        peer.receive(&causal).unwrap();
        peer.receive(&frames[2]).unwrap();
        let state = peer.cell(row, col).unwrap();
        assert_eq!(state.value, Value::Null);
        assert_eq!(state.history.len(), 5);
    }
}

#[test]
fn writes_to_distinct_columns_and_rows_preserve_each_value() {
    let t = invoice();
    let (row, next, qty, label) = (t.rows[0].id, t.rows[1].id, t.columns[1].id, t.columns[0].id);
    let mut peers = SheetTrial::peers(&t, &[1, 2, 50]).unwrap();
    let f = [
        peers[0].set(row, qty, json!(22)).unwrap(),
        peers[1].set(row, label, json!("遠隔")).unwrap(),
        peers[2].set(next, qty, json!(17)).unwrap(),
    ];
    for p in &mut peers {
        for u in f.iter().rev() {
            p.receive(u).unwrap();
        }
        assert_eq!(p.cell(row, qty).unwrap().value, json!(22));
        assert_eq!(p.cell(row, label).unwrap().value, json!("遠隔"));
        assert_eq!(p.cell(next, qty).unwrap().value, json!(17));
        assert_eq!(p.cell(next, label).unwrap().value, json!("交通費"));
        assert!(p.set(row, t.columns[4].id, json!(1)).is_err());
    }
}

#[test]
fn concurrent_cell_edit_revives_only_its_row_and_later_delete_hides_it() {
    let t = invoice();
    let (row, other, col) = (t.rows[0].id, t.rows[1].id, t.columns[1].id);
    let mut p = SheetTrial::peers(&t, &[1, 25, 50]).unwrap();
    let del = p[0].delete_row(row).unwrap();
    let other_del = p[1].delete_row(other).unwrap();
    let edit = p[2].set(row, col, json!(42)).unwrap();
    for peer in &mut p {
        for f in [&other_del, &edit, &del, &del] {
            peer.receive(f).unwrap();
        }
        assert_eq!(peer.cell(row, col).unwrap().value, json!(42));
        assert!(peer.cell(other, col).is_none());
        assert_eq!(
            peer.notifications(),
            BTreeSet::from([Revival {
                recipient: 1,
                block: row,
                delete_sequence: 1
            }])
        );
    }
    let again = p[0].delete_row(row).unwrap();
    for peer in &mut p {
        peer.receive(&again).unwrap();
        peer.receive(&edit).unwrap();
        assert!(peer.cell(row, col).is_none());
        assert_eq!(peer.notifications().len(), 1);
    }
}

#[test]
fn long_offline_sync_exchanges_two_real_diffs() {
    let m = measure::offline().unwrap();
    assert!(m.offline_edits >= 1000);
    for i in 0..2 {
        assert!(m.diff_bytes[i] > 0 && m.vector_bytes[i] + m.diff_bytes[i] < m.full_bytes[i]);
    }
}

#[test]
fn fifty_writers_retain_every_edit_in_fifty_core_roundtrips() {
    let m = measure::scale(50).unwrap();
    assert_eq!((m.editors, m.edits, m.frames_delivered), (50, 1000, 2450));
    assert_eq!(m.delivered_bytes, 49 * m.emitted_bytes);
    assert!(m.emitted_bytes > 0);
}

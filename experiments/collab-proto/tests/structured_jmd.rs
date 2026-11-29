use collab_proto::{
    Id, Op, block_id,
    integration::{JmdSession, Revival},
};
use office_core::{
    Block, BlockKind, Document, InlineKind, InlineValue, KnownBlock, SaveMode, load,
    operations::block_text, save, snapshot::digest,
};
use std::collections::BTreeSet;

fn jmd(body: &str) -> Vec<u8> {
    let (header, _) = include_str!("../seed.jmd").split_once("---\n\n").unwrap();
    format!("{header}---\n\n{body}\n").into_bytes()
}
fn parsed(bytes: &[u8]) -> office_core::DocFile {
    let Document::Doc(d) = load(bytes).unwrap() else {
        unreachable!()
    };
    d
}
fn peers(src: &[u8]) -> [JmdSession; 3] {
    let state = JmdSession::import(src).unwrap();
    [1, 25, 50].map(|a| JmdSession::join(a, &state).unwrap())
}
fn splice(id: Id, at: usize, delete: usize, s: &str) -> Op {
    Op::Splice {
        id,
        at,
        delete,
        text: s.into(),
    }
}
fn node(b: &Block) -> &KnownBlock {
    let Block::Known(k) = b else {
        panic!("expected known block")
    };
    k
}
fn text_runs(b: &Block) -> Vec<(String, Vec<String>)> {
    let mut out: Vec<(String, Vec<String>)> = vec![];
    for i in &node(b).content {
        if let InlineKind::Known(InlineValue::Text { text, marks }) = &i.kind {
            if let Some((s, m)) = out.last_mut()
                && m == marks
            {
                s.push_str(text);
            } else {
                out.push((text.clone(), marks.clone()));
            }
        }
    }
    out
}
fn exchange(peers: &mut [JmdSession; 3], frames: &[Vec<u8>]) {
    for (n, p) in peers.iter_mut().enumerate() {
        for i in 0..frames.len() {
            let f = &frames[(i + n) % frames.len()];
            p.receive(f).unwrap();
            p.receive(f).unwrap();
        }
    }
}
fn agreed(peers: &[JmdSession; 3]) -> Vec<u8> {
    let bytes = peers[0].snapshot().unwrap();
    for p in peers {
        assert_eq!(p.snapshot().unwrap(), bytes);
    }
    let decoded = load(&bytes).unwrap();
    assert_eq!(save(&decoded, SaveMode::SingleText).unwrap(), bytes);
    bytes
}

#[test]
fn overlapping_fonts_splices_preserve_marks_ruby_footnote_and_ids() {
    let src = jmd(
        "前**春夏秋冬**間*東西南北*後{点検|てんけん}は[^n]。\n{audience=社内}\n\n[^n]: 脚注本文",
    );
    let original = parsed(&src);
    let id = original.blocks[0].id().unwrap();
    let mut p = peers(&src);
    let a = p[0].edit(&splice(id, 2, 1, "甲")).unwrap();
    let b = p[1].edit(&splice(id, 8, 1, "乙")).unwrap();
    let issued = a.len() + b.len();
    exchange(&mut p, &[a, b]);
    let bytes = agreed(&p);
    assert_eq!(
        block_text(&parsed(&bytes).blocks[0]),
        "前春甲秋冬間東西乙北後点検はn。"
    );
    let cross = p[2].edit(&splice(id, 3, 5, "丙")).unwrap();
    let issued = issued + cross.len();
    exchange(&mut p, &[cross]);
    let bytes = agreed(&p);
    let result = parsed(&bytes);
    let k = node(&result.blocks[0]);
    let before = node(&original.blocks[0]);
    assert_eq!((k.id, &k.attrs), (before.id, &before.attrs));
    assert_eq!(result.blocks[1..], original.blocks[1..]);
    let atoms = |k: &KnownBlock| {
        k.content
            .iter()
            .filter(|i| !matches!(i.kind, InlineKind::Known(InlineValue::Text { .. })))
            .cloned()
            .collect::<Vec<_>>()
    };
    assert_eq!(atoms(k), atoms(before));
    let runs = text_runs(&result.blocks[0]);
    assert!(runs.contains(&("春甲丙".into(), vec!["bold".into()])));
    assert!(runs.contains(&("乙北".into(), vec!["italic".into()])));
    assert_eq!(block_text(&result.blocks[0]), "前春甲丙乙北後点検はn。");
    let restored = JmdSession::join(50, &p[2].state()).unwrap();
    assert_eq!(restored.snapshot().unwrap(), bytes);
    println!(
        "rich snapshot={} frames={} sha={}",
        bytes.len(),
        issued,
        digest(&bytes)
    );
}

#[test]
fn same_native_run_keeps_both_concurrent_insertions_and_stacked_marks() {
    let src = jmd("前***青空***後");
    let id = parsed(&src).blocks[0].id().unwrap();
    let mut p = peers(&src);
    let a = p[0].edit(&splice(id, 2, 0, "甲")).unwrap();
    let b = p[2].edit(&splice(id, 2, 0, "乙")).unwrap();
    exchange(&mut p, &[b, a]);
    let runs = text_runs(&parsed(&agreed(&p)).blocks[0]);
    let (text, marks) = runs.iter().find(|(s, _)| s.contains('甲')).unwrap();
    assert!(text.starts_with('青') && text.ends_with('空'));
    assert_eq!(text.matches('甲').count(), 1);
    assert_eq!(text.matches('乙').count(), 1);
    assert!(marks.contains(&"bold".into()) && marks.contains(&"italic".into()));
}

#[test]
fn editing_next_to_ruby_refs_links_and_notes_never_rewrites_their_targets() {
    let src = jmd(
        "前{東京|とうきょう}本文[資料](https://example.org/)後{{ref:figure:図一}}末[^memo]。\n\n[^memo]: 保存",
    );
    let orig = parsed(&src);
    let id = orig.blocks[0].id().unwrap();
    let mut p = peers(&src);
    for (at, del) in [(2, 1), (5, 2), (8, 1), (12, 2)] {
        let before = p[0].state_vector();
        assert!(p[0].edit(&splice(id, at, del, "壊")).is_err());
        assert_eq!(p[0].state_vector(), before);
    }
    let f = p[1].edit(&splice(id, 4, 1, "章")).unwrap();
    exchange(&mut p, &[f]);
    let d = parsed(&agreed(&p));
    let atoms = |b: &Block| {
        node(b)
            .content
            .iter()
            .filter(|i| !matches!(i.kind, InlineKind::Known(InlineValue::Text { .. })))
            .cloned()
            .collect::<Vec<_>>()
    };
    assert_eq!(atoms(&d.blocks[0]), atoms(&orig.blocks[0]));
    assert_eq!(d.blocks[1], orig.blocks[1]);

    let src = jmd("**元**{東京|とうきょう}");
    let id = parsed(&src).blocks[0].id().unwrap();
    let mut p = peers(&src);
    for op in [splice(id, 0, 1, ""), splice(id, 0, 0, "新")] {
        let frame = p[0].edit(&op).unwrap();
        exchange(&mut p, &[frame]);
    }
    assert_eq!(
        text_runs(&parsed(&agreed(&p)).blocks[0]),
        [("新".into(), vec!["bold".into()])]
    );
}

#[test]
fn nfc_position_after_equal_styled_runs_join_uses_the_saved_text() {
    let src = jmd("**か**外**丸し**。");
    let id = parsed(&src).blocks[0].id().unwrap();
    let mut p = peers(&src);
    for op in [splice(id, 2, 1, "\u{3099}"), splice(id, 1, 1, "")] {
        let f = p[0].edit(&op).unwrap();
        exchange(&mut p, &[f]);
    }
    assert_eq!(block_text(&parsed(&agreed(&p)).blocks[0]), "がし。");
    let f = p[1].edit(&splice(id, 1, 1, "終")).unwrap();
    exchange(&mut p, &[f]);
    assert_eq!(
        text_runs(&parsed(&agreed(&p)).blocks[0])[0],
        ("が終".into(), vec!["bold".into()])
    );
}

#[test]
fn escaped_punctuation_may_split_a_single_visible_marked_run() {
    let src = jmd(r"**A\[文\]B**");
    let original = parsed(&src);
    let id = original.blocks[0].id().unwrap();
    let mut p = peers(&src);
    assert_eq!(
        agreed(&p),
        save(&Document::Doc(original), SaveMode::SingleText).unwrap()
    );
    let frame = p[0].edit(&splice(id, 4, 0, "＊😀甲乙")).unwrap();
    exchange(&mut p, &[frame]);
    assert_eq!(
        text_runs(&parsed(&agreed(&p)).blocks[0]),
        [("A[文]＊😀甲乙B".into(), vec!["bold".into()])]
    );
}

#[test]
fn unrepresentable_mark_edges_preserve_the_previous_file_and_are_repairable() {
    let src = jmd("外**甲乙丙**中");
    let id = parsed(&src).blocks[0].id().unwrap();
    let mut p = peers(&src);
    let initial = p[0].state_vector();
    assert!(p[0].edit(&splice(id, 1, 1, " ")).is_err());
    assert_eq!(initial, p[0].state_vector());
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("kept.jmd");
    p[0].save_jmd(&path).unwrap();
    let before = std::fs::read(&path).unwrap();
    let a = p[0].edit(&splice(id, 2, 1, " ")).unwrap();
    let b = p[1].edit(&splice(id, 1, 1, "")).unwrap();
    exchange(&mut p, &[a, b]);
    for peer in &p {
        assert!(peer.save_jmd(&path).is_err());
    }
    assert_eq!(std::fs::read(&path).unwrap(), before);
    let mut recovered = JmdSession::join(50, &p[2].state()).unwrap();
    let fix = recovered.edit(&splice(id, 1, 1, "修")).unwrap();
    exchange(&mut p, &[fix]);
    let result = parsed(&agreed(&p));
    assert_eq!(block_text(&result.blocks[0]), "外修丙中");
    assert!(text_runs(&result.blocks[0]).contains(&("修丙".into(), vec!["bold".into()])));
}

const NESTED: &str = "外側\n\n::: callout kind=decision\n> 深い本文 {{ref:figure:図一}} と[資料](https://example.org/)\n> {audience=社内}\n>\n> 同じ親の段落\n:::\n\n終端";

#[test]
fn parent_move_child_text_attribute_and_sibling_move_keep_deep_links() {
    let src = jmd(NESTED);
    let initial = parsed(&src);
    let mut p = peers(&src);
    let parent = initial.blocks[1].id().unwrap();
    let last = initial.blocks[2].id();
    let quote = &initial.blocks[1].children()[0];
    assert_eq!(node(quote).kind, BlockKind::Quote);
    let child = &quote.children()[0];
    let id = child.id().unwrap();
    let sibling = quote.children()[1].id().unwrap();
    let frames = vec![
        p[0].edit(&Op::Move {
            id: parent,
            after: last,
        })
        .unwrap(),
        p[1].edit(&splice(id, 0, 1, "広")).unwrap(),
        p[1].edit(&Op::SetAttr {
            id,
            key: "audience".into(),
            value: "開発".into(),
        })
        .unwrap(),
        p[2].edit(&Op::Move {
            id: sibling,
            after: None,
        })
        .unwrap(),
    ];
    let issued: usize = frames.iter().map(Vec::len).sum();
    exchange(&mut p, &frames);
    let bytes = agreed(&p);
    let d = parsed(&bytes);
    assert_eq!(d.header, initial.header);
    assert_eq!(d.blocks[0], initial.blocks[0]);
    assert_eq!(d.blocks[1], initial.blocks[2]);
    assert_eq!(d.blocks[2].id(), Some(parent));
    let q = &d.blocks[2].children()[0];
    assert_eq!(q.id(), quote.id());
    assert_eq!(q.children()[0], quote.children()[1]);
    let changed = node(&q.children()[1]);
    assert_eq!(changed.id, id);
    assert_eq!(changed.attrs["audience"], "開発");
    let atoms = |b: &KnownBlock| {
        b.content
            .iter()
            .filter(|i| !matches!(i.kind, InlineKind::Known(InlineValue::Text { .. })))
            .cloned()
            .collect::<Vec<_>>()
    };
    assert_eq!(atoms(changed), atoms(node(child)));
    assert!(block_text(&q.children()[1]).starts_with("広い本文"));
    assert_eq!(
        JmdSession::join(1, &p[0].state())
            .unwrap()
            .snapshot()
            .unwrap(),
        bytes
    );
    println!(
        "nested snapshot={} frames={} sha={}",
        bytes.len(),
        issued,
        digest(&bytes)
    );
}

#[test]
fn concurrent_child_edit_revives_a_deleted_ancestor_and_known_ids_stay_reserved() {
    let src = jmd(NESTED);
    let d = parsed(&src);
    let parent = d.blocks[1].id().unwrap();
    let id = d.blocks[1].children()[0].children()[0].id().unwrap();
    let mut p = peers(&src);
    let a = p[0].edit(&Op::Delete { id: parent }).unwrap();
    for bad in [
        Op::Insert {
            id,
            after: None,
            text: "複製".into(),
        },
        splice(id, 0, 1, "隠"),
        Op::Move {
            id: d.blocks[0].id().unwrap(),
            after: Some(id),
        },
    ] {
        let before = p[0].state_vector();
        assert!(p[0].edit(&bad).is_err());
        assert_eq!(p[0].state_vector(), before);
    }
    let b = p[1].edit(&splice(id, 0, 1, "新")).unwrap();
    exchange(&mut p, &[a, b]);
    let d = parsed(&agreed(&p));
    assert!(block_text(&d.blocks[1].children()[0].children()[0]).starts_with('新'));
    assert_eq!(
        p[0].notifications(),
        BTreeSet::from([Revival {
            block: parent,
            recipient: 1,
            delete_sequence: 1
        }])
    );
}

#[test]
fn the_trial_reserves_both_ids_assigned_by_core_to_duplicate_markdown_anchors() {
    let mut d = parsed(&jmd(NESTED));
    let Block::Known(parent) = &mut d.blocks[1] else {
        unreachable!()
    };
    let Block::Known(child) = &mut parent.children[0] else {
        unreachable!()
    };
    child.id = parent.id;
    let bytes = save(&Document::Doc(d), SaveMode::SingleText).unwrap();
    // The JMD reader repairs repeated anchors while importing the text.
    let loaded = parsed(&bytes);
    let parent = loaded.blocks[1].id().unwrap();
    let child = loaded.blocks[1].children()[0].id().unwrap();
    assert_ne!(parent, child);
    let mut p = peers(&bytes);
    let reopened = parsed(&agreed(&p));
    assert_eq!(reopened.blocks[1], loaded.blocks[1]);
    for id in [parent, child] {
        let before = p[0].state_vector();
        assert!(
            p[0].edit(&Op::Insert {
                id,
                after: None,
                text: "重複".into()
            })
            .is_err()
        );
        assert_eq!(before, p[0].state_vector());
    }
}

#[test]
fn two_disconnected_creations_with_one_ulid_cannot_overwrite_a_snapshot() {
    let src = jmd("元原稿");
    let id = block_id(1, 1);
    let mut p = peers(&src);
    let a = p[0]
        .edit(&Op::Insert {
            id,
            after: None,
            text: "甲".into(),
        })
        .unwrap();
    let b = p[1]
        .edit(&Op::Insert {
            id,
            after: None,
            text: "乙".into(),
        })
        .unwrap();
    exchange(&mut p, &[a, b]);
    for peer in &p {
        assert!(
            peer.snapshot()
                .unwrap_err()
                .to_string()
                .contains("same ULID")
        );
    }
}

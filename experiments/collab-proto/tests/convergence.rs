#[cfg(feature = "comparison")]
use collab_proto::AutomergeStore;
use collab_proto::{Id, Op, Replica, Store, YrsStore, block_id, seed_blocks, workload};
use office_core::{Document, SaveMode, load, operations::block_text, save};
use std::collections::BTreeSet;

fn set(id: Id, key: &str, value: &str) -> Op {
    Op::SetAttr {
        id,
        key: key.into(),
        value: value.into(),
    }
}
fn insert_text(id: Id, at: usize, text: &str) -> Op {
    Op::Splice {
        id,
        at,
        delete: 0,
        text: text.into(),
    }
}

fn seeded<S: Store>() {
    for seed in [1, 739, 20261129, 0xf00d] {
        let trace = workload::trace(seed, 60);
        assert!(workload::counts(&trace).into_iter().all(|n| n > 0));
        let forward: Vec<_> = (0..trace.len()).collect();
        let baseline = workload::run::<S>(&trace, &forward, false);
        for order in [
            forward.into_iter().rev().collect(),
            workload::mix_order(trace.len(), seed),
        ] {
            let other = workload::run::<S>(&trace, &order, true);
            assert_eq!(other.canonical_sha256, baseline.canonical_sha256);
            assert_eq!(other.delivered_bytes, 4 * other.update_bytes);
        }
    }
}

fn offline<S: Store>() {
    let [mut a, mut b, mut c] = Replica::<S>::peers();
    let id = seed_blocks()[0].id;
    let first = a.apply(&insert_text(id, 1, "甲"));
    b.receive(&first);
    let second = b.apply(&insert_text(id, 2, "乙"));
    let third = c.apply(&insert_text(id, 1, "🌱"));
    let extra = block_id(3, 99);
    let offline = c.apply(&Op::Insert {
        id: extra,
        after: Some(id),
        text: "切断中の段落".into(),
    });
    // Two dependent packets arrive before the changes they refer to.
    for r in [&mut a, &mut b, &mut c] {
        for data in [&offline, &second, &third, &first, &second] {
            r.receive(data);
        }
    }
    assert_eq!(a.canonical(), b.canonical());
    assert_eq!(a.canonical(), c.canonical());
    let view = c.view();
    let text = &view.blocks.iter().find(|v| v.id == id).unwrap().text;
    for marker in ["甲", "乙", "🌱"] {
        assert_eq!(text.matches(marker).count(), 1);
    }
    assert_eq!(
        view.blocks
            .iter()
            .filter(|v| v.id == extra && v.text == "切断中の段落")
            .count(),
        1
    );
}

fn edit_wins<S: Store>() {
    let [mut a, mut b, mut c] = Replica::<S>::peers();
    let id = seed_blocks()[1].id;
    let del = a.apply(&Op::Delete { id });
    let attr = b.apply(&set(id, "tone", "要確認"));
    let text = c.apply(&insert_text(id, 0, "追記"));
    for r in [&mut a, &mut b, &mut c] {
        for data in [&text, &del, &attr] {
            r.receive(data);
        }
        let v = r.view();
        let block = v.blocks.iter().find(|b| b.id == id).unwrap();
        assert!(block.text.starts_with("追記"));
        assert_eq!(block.attrs["tone"], "要確認");
        assert_eq!(v.revived[&id], vec![1]);
    }
    let known_delete = a.apply(&Op::Delete { id });
    for r in [&mut b, &mut c] {
        r.receive(&known_delete);
        r.receive(&text);
        assert!(r.view().blocks.iter().all(|b| b.id != id));
        assert!(!r.view().revived.contains_key(&id));
        assert_eq!(r.canonical(), a.canonical());
    }
}

fn causal_attrs<S: Store>() {
    let [mut a, mut b, mut c] = Replica::<S>::peers();
    let id = seed_blocks()[0].id;
    let mut unrelated = Vec::new();
    for i in 0..8 {
        let frame = a.apply(&set(id, "unrelated", &i.to_string()));
        c.receive(&frame);
        unrelated.push(frame);
    }
    let red = a.apply(&set(id, "tone", "赤"));
    let blue = b.apply(&set(id, "tone", "青"));
    for frame in &unrelated {
        b.receive(frame);
    }
    for r in [&mut a, &mut b, &mut c] {
        r.receive(&blue);
        r.receive(&red);
        assert_eq!(r.view().blocks[0].attrs["tone"], "青");
    }
    // C observes both values. Its later write is relayed before A changes the
    // same key. A then wins over higher-ID C by causality.
    let green = c.apply(&set(id, "tone", "緑"));
    a.receive(&green);
    let gold = a.apply(&set(id, "tone", "金"));
    for r in [&mut a, &mut b, &mut c] {
        r.receive(&gold);
        r.receive(&green);
        let v = r.view();
        assert_eq!(v.blocks[0].attrs["tone"], "金");
        let values: BTreeSet<_> = v.attribute_history[&(id, "tone".into())]
            .iter()
            .map(|v| v.value.as_str())
            .collect();
        assert_eq!(values, BTreeSet::from(["赤", "青", "緑", "金"]));
    }
}

fn moves<S: Store>() {
    let [mut a, mut b, mut c] = Replica::<S>::peers();
    let init = seed_blocks();
    let (first, second, third) = (init[0].id, init[1].id, init[2].id);
    let back = a.apply(&Op::Move {
        id: first,
        after: Some(third),
    });
    let middle = b.apply(&Op::Move {
        id: first,
        after: Some(second),
    });
    let mut new_ids = vec![];
    let mut changes = vec![back, middle];
    for (peer, r) in [(1, &mut a), (2, &mut b)] {
        let id = block_id(peer, 9);
        changes.push(r.apply(&Op::Insert {
            id,
            after: Some(second),
            text: format!("新規{peer}"),
        }));
        new_ids.push(id);
    }
    for r in [&mut a, &mut b, &mut c] {
        for u in changes.iter().rev() {
            r.receive(u);
            r.receive(u);
        }
        let ids: Vec<_> = r.view().blocks.iter().map(|b| b.id).collect();
        assert_eq!(ids.iter().copied().collect::<BTreeSet<_>>().len(), 5);
        assert!(new_ids.iter().all(|id| ids.contains(id)));
        let pos = |id| ids.iter().position(|i| *i == id).unwrap();
        assert!(pos(second) < pos(first) && pos(first) < pos(third));
    }
    assert_eq!(a.canonical(), c.canonical());
    assert_eq!(b.canonical(), c.canonical());
}

fn saved<S: Store>() {
    let [mut a, _, _] = Replica::<S>::peers();
    let first = &seed_blocks()[0];
    a.apply(&Op::Splice {
        id: first.id,
        at: 0,
        delete: first.text.chars().count(),
        text: String::new(),
    });
    let second = seed_blocks()[1].id;
    a.apply(&insert_text(second, 1, "🌱"));
    a.apply(&Op::Splice {
        id: second,
        at: 1,
        delete: 1,
        text: "𠮷".into(),
    });
    let expected = a.view();
    let bytes = expected.canonical();
    let parsed = load(&bytes).unwrap();
    let Document::Doc(doc) = &parsed else {
        panic!("expected JMD")
    };
    let actual: Vec<_> = doc
        .blocks
        .iter()
        .map(|b| (b.id().unwrap(), block_text(b)))
        .collect();
    assert_eq!(
        actual,
        expected
            .blocks
            .iter()
            .map(|b| (b.id, b.text.clone()))
            .collect::<Vec<_>>()
    );
    assert!(actual[0].1.is_empty() && actual[1].1.contains('𠮷'));
    assert_eq!(save(&parsed, SaveMode::SingleText).unwrap(), bytes);
    let mut restored = Replica::<S>::load(1, &a.save());
    assert_eq!(restored.view(), expected);
    restored.apply(&insert_text(first.id, 0, "復元"));
    assert_eq!(restored.view().blocks[0].text, "復元");
}

fn relayed_cause<S: Store>() {
    let [mut a, mut b, mut c] = Replica::<S>::peers();
    let blocks = seed_blocks();
    let id = blocks[0].id;
    let cause = c.apply(&set(id, "tone", "原案"));
    b.receive(&cause);
    let relay = b.apply(&set(blocks[1].id, "unrelated", "受領済み"));
    a.receive(&relay);
    // Some native updates expose independent objects before their transitive
    // predecessor; others buffer the entire change. Issue the write once A
    // can observe B, without assuming either delivery policy.
    if !a.view().blocks[1].attrs.contains_key("unrelated") {
        a.receive(&cause);
    }
    assert_eq!(a.view().blocks[1].attrs["unrelated"], "受領済み");
    let later = a.apply(&set(id, "tone", "再検討"));
    for peer in [&mut a, &mut b, &mut c] {
        for frame in [&later, &relay, &cause] {
            peer.receive(frame);
        }
        assert_eq!(peer.view().blocks[0].attrs["tone"], "再検討");
    }
    assert_eq!(a.canonical(), c.canonical());
}

macro_rules! backend_tests {
    ($module:ident,$store:ty) => {
        mod $module {
            use super::*;
            #[test]
            fn seeded_convergence() {
                seeded::<$store>()
            }
            #[test]
            fn reconnect_preserves_offline_edits() {
                offline::<$store>()
            }
            #[test]
            fn concurrent_edit_resurrects_but_later_delete_wins() {
                edit_wins::<$store>()
            }
            #[test]
            fn causal_attributes_and_deterministic_actor_tie() {
                causal_attrs::<$store>()
            }
            #[test]
            fn a_relay_carries_dependencies_across_unrelated_blocks() {
                relayed_cause::<$store>()
            }
            #[test]
            fn concurrent_moves_and_inserts_keep_each_id_once() {
                moves::<$store>()
            }
            #[test]
            fn native_and_jmd_roundtrips_keep_unicode_and_empty_paragraphs() {
                saved::<$store>()
            }
        }
    };
}
backend_tests!(yrs, YrsStore);
#[cfg(feature = "comparison")]
backend_tests!(automerge, AutomergeStore);

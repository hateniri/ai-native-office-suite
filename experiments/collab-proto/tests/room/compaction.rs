use super::*;
use office_core::{Column, Sheet, operations::Evaluator};

fn measured_pull(peers: &mut [Peer]) -> [usize; 2] {
    let request = peers[2].cursor().unwrap();
    let reply = peers[0].delta_for(&request).unwrap();
    peers[2].receive(&reply).unwrap();
    assert_eq!(peers[2].snapshot().unwrap(), peers[0].snapshot().unwrap());
    [request.len(), reply.len()]
}

#[test]
fn missing_or_lagging_member_blocks_compaction_until_its_offline_edits_arrive() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("epoch");
    let (mut room, mut p) = Room::jmd(SEED, &endpoints()).unwrap();
    let old_packet = packet(&p, 0, 1);
    let mut offline = p.pop().unwrap();
    let id = seed_blocks()[0].id;
    offline.edit_jmd(&splice(id, 0, 0, "離線")).unwrap();
    p[0].edit_jmd(&splice(id, 0, 0, "接続")).unwrap();
    send(&mut p, 0, 1);
    let old_cursor = p[0].cursor().unwrap();
    let prior = b"previous group checkpoint";
    fs::write(&path, prior).unwrap();
    assert!(
        room.compact(&mut p, &path)
            .unwrap_err()
            .to_string()
            .contains("every active")
    );
    assert!(room.handoff(&mut p, 3, device(1, 42), &path).is_err());
    p.push(offline);
    let unsent = p[2].snapshot().unwrap();
    assert!(room.compact(&mut p, &path).is_err());
    assert_eq!(p[2].snapshot().unwrap(), unsent);
    assert_eq!(p[0].cursor().unwrap(), old_cursor);
    assert_eq!(fs::read(&path).unwrap(), prior);
    settle(&mut p);
    let canonical_before = canonical(&p);
    let saved = String::from_utf8(canonical_before.clone()).unwrap();
    assert!(saved.contains("離線") && saved.contains("接続"));
    // A failed atomic write must leave every writer on the old epoch.
    let current = p[0].cursor().unwrap();
    assert!(
        room.compact(&mut p, &dir.path().join("missing/epoch"))
            .is_err()
    );
    assert_eq!(p[0].cursor().unwrap(), current);
    // The nonempty sentinel above is not a generation file.
    let path = dir.path().join("synchronized-epoch");
    room.compact(&mut p, &path).unwrap();
    assert!(p[1].receive(&old_packet).is_err());
    let (_, restored) = Room::restore_group(&path).unwrap();
    assert_eq!(canonical(&restored), canonical_before);
    let mut truncated = fs::read(&path).unwrap();
    truncated.pop();
    fs::write(&path, truncated).unwrap();
    assert!(Room::restore_group(&path).is_err());
}

#[test]
fn differential_packets_reject_missing_prefixes_and_can_be_requested_again() {
    let (_, mut p) = Room::jmd(SEED, &endpoints()).unwrap();
    let id = seed_blocks()[0].id;
    p[0].edit_jmd(&splice(id, 0, 0, "甲")).unwrap();
    send(&mut p, 0, 1);
    p[0].edit_jmd(&splice(id, 0, 0, "乙")).unwrap();
    let middle = packet(&p, 0, 1);
    let before = p[2].cursor().unwrap();
    assert!(p[2].receive(&middle).is_err());
    assert_eq!(before, p[2].cursor().unwrap());
    send(&mut p, 0, 2);
    assert!(p[2].receive(&middle).unwrap().is_empty());
    settle(&mut p);
    assert!(String::from_utf8(canonical(&p)).unwrap().contains("乙甲"));
}

#[test]
fn an_unrepresentable_ulid_collision_cannot_be_committed_as_a_compressed_generation() {
    let (mut room, mut p) = Room::jmd(SEED, &endpoints()).unwrap();
    let id = block_id(1, 77);
    for (peer, text) in p.iter_mut().zip(["甲", "乙"]) {
        peer.edit_jmd(&Op::Insert {
            id,
            after: None,
            text: text.into(),
        })
        .unwrap();
    }
    settle(&mut p);
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("prior");
    fs::write(&file, b"keep").unwrap();
    let before = p[0].cursor().unwrap();
    assert!(
        room.compact(&mut p, &file)
            .unwrap_err()
            .to_string()
            .contains("same ULID")
    );
    assert_eq!(p[0].cursor().unwrap(), before);
    assert_eq!(fs::read(&file).unwrap(), b"keep");
}

#[test]
fn an_idle_second_compaction_measures_the_cost_of_distributing_a_new_baseline() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("idle");
    let (mut room, mut p) = Room::jmd(SEED, &endpoints()).unwrap();
    let initial = canonical(&p);
    let old = p[0].metrics().unwrap();
    room.compact(&mut p, &file).unwrap();
    let once = p[0].metrics().unwrap();
    let request = measured_pull(&mut p);
    room.compact(&mut p, &file).unwrap();
    let again = p[0].metrics().unwrap();
    assert_eq!(again.native_bytes, once.native_bytes);
    assert_eq!(again.delete_set_bytes, 1);
    assert_eq!(measured_pull(&mut p), request);
    let (_, restored) = Room::restore_group(&file).unwrap();
    assert_eq!(canonical(&restored), initial);
    println!(
        "idle {}",
        json!({"original_native":old.native_bytes,"first_native":once.native_bytes,
        "second_native":again.native_bytes,"group_bytes":fs::metadata(file).unwrap().len(),
        "unchanged_sync":request})
    );
}

#[test]
fn mixed_text_and_moves_follow_an_uncompressed_control_for_sixteen_histories() {
    fn next(s: &mut u32, range: usize) -> usize {
        *s = s.wrapping_mul(1664525).wrapping_add(1013904223);
        (*s as usize >> 9) % range
    }
    fn edits(peer: &mut Peer, mut other: Option<&mut Peer>, seed: &mut u32) {
        let ids: Vec<_> = seed_blocks().into_iter().map(|b| b.id).collect();
        for _ in 0..4 {
            let pos = next(seed, 3);
            let id = ids[pos];
            let edit = match next(seed, 4) {
                0 => Op::Move {
                    id,
                    after: if next(seed, 3) == 0 {
                        None
                    } else {
                        Some(ids[(pos + 1 + next(seed, 2)) % 3])
                    },
                },
                1 => attr(id, "履歴/担当", &next(seed, 8).to_string()),
                _ => {
                    let Document::Doc(doc) = load(&peer.snapshot().unwrap()).unwrap() else {
                        unreachable!()
                    };
                    let text = office_core::operations::block_text(
                        doc.blocks.iter().find(|b| b.id() == Some(id)).unwrap(),
                    );
                    let width = text.chars().count();
                    let at = next(seed, width + 1);
                    let delete = next(seed, (width - at).min(2) + 1);
                    splice(id, at, delete, ["甲", "乙", ""][next(seed, 3)])
                }
            };
            peer.edit_jmd(&edit).unwrap();
            if let Some(target) = other.as_deref_mut() {
                target.edit_jmd(&edit).unwrap();
            }
        }
    }
    let dir = tempfile::tempdir().unwrap();
    for case in 0..16 {
        let mut seed = 1001 + case;
        let (mut room, mut original) = Room::jmd(SEED, &endpoints()).unwrap();
        for _ in 0..2 {
            for peer in &mut original {
                edits(peer, None, &mut seed);
            }
            settle(&mut original);
        }
        let (_, mut control) = copies(&room, &mut original, dir.path());
        room.compact(&mut original, &dir.path().join(format!("epoch-{case}")))
            .unwrap();
        for wave in 0..3 {
            for (peer, compressed) in control.iter_mut().zip(&mut original) {
                edits(peer, Some(compressed), &mut seed);
            }
            settle(&mut control);
            settle(&mut original);
            assert_eq!(
                canonical(&original),
                canonical(&control),
                "case {case}, wave {wave}"
            );
            for b in seed_blocks() {
                assert_eq!(
                    original[0].versions(b.id, "履歴/担当"),
                    control[0].versions(b.id, "履歴/担当")
                );
            }
        }
    }
}

#[test]
fn jmd_history_and_delete_sets_shrink_without_changing_future_conflicts_or_inboxes() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("generation");
    let (mut room, mut p) = Room::jmd(WEEKLY, &endpoints()).unwrap();
    let Document::Doc(original) = load(WEEKLY).unwrap() else {
        unreachable!()
    };
    let (id, rich, parent) = (
        original.blocks[0].id().unwrap(),
        original.blocks[1].id().unwrap(),
        original.blocks[2].id().unwrap(),
    );
    let child = original.blocks[2].children()[0].id().unwrap();
    let tail = original.blocks.last().unwrap().id();
    let deleted = block_id(2, 144);
    p[1].edit_jmd(&Op::Insert {
        id: deleted,
        after: None,
        text: "一時段落".into(),
    })
    .unwrap();
    p[1].edit_jmd(&Op::Delete { id: deleted }).unwrap();
    // Both read and unread notices are present at the compaction boundary.
    for target in [id, rich] {
        p[0].edit_jmd(&Op::Delete { id: target }).unwrap();
        p[1].edit_jmd(&attr(target, "確認", "復活")).unwrap();
    }
    settle(&mut p);
    let first = p[0].inbox()[0].id;
    p[2].mark_read(first).unwrap();
    for i in 0..256 {
        let s = if i % 2 == 0 { "甲" } else { "乙" };
        p[1].edit_jmd(&splice(id, 0, 1, s)).unwrap();
        if i % 4 == 0 {
            p[1].edit_jmd(&attr(id, "x/履歴", &i.to_string())).unwrap();
            p[1].edit_jmd(&Op::Move {
                id: parent,
                after: if i % 8 == 0 { None } else { tail },
            })
            .unwrap();
        }
    }
    p[1].edit_jmd(&splice(child, 8, 0, "試")).unwrap();
    settle(&mut p);
    let before = canonical(&p);
    let inbox = p[0].inbox();
    assert_eq!(
        inbox.iter().map(|n| n.read).collect::<Vec<_>>(),
        [true, false]
    );
    let versions = p[0].versions(id, "x/履歴");
    let activity = p[0].activity(id, 2);
    let (_, mut control) = copies(&room, &mut p, dir.path());
    let old = p[0].metrics().unwrap();
    let wire_before = measured_pull(&mut p);
    room.compact(&mut p, &file).unwrap();
    let new = p[0].metrics().unwrap();
    let wire_after = measured_pull(&mut p);
    assert_eq!(canonical(&p), before);
    assert_eq!(p[0].inbox(), inbox);
    assert_eq!(p[0].versions(id, "x/履歴"), versions);
    assert_eq!(p[0].activity(id, 2), activity);
    assert_eq!(p[0].versions(id, "x/履歴").len(), 64);
    assert_eq!(new.delete_set_bytes, 1);
    assert_eq!((new.events, new.proofs), (0, 0));
    assert!(new.native_bytes < old.native_bytes && new.checkpoint_bytes < old.checkpoint_bytes);
    assert!(wire_after.iter().sum::<usize>() < wire_before.iter().sum());
    assert!(
        p[0].edit_jmd(&Op::Insert {
            id: deleted,
            after: None,
            text: "再利用".into()
        })
        .is_err()
    );
    println!(
        "jmd {}",
        json!({"before":old,"after":new,"steady_before":wire_before,"steady_after":wire_after,
        "group_bytes":fs::metadata(&file).unwrap().len(),"canonical_bytes":before.len(),"sha":digest(&before)})
    );
    let (_, restored) = Room::restore_group(&file).unwrap();
    assert_eq!(restored[0].inbox(), inbox);
    assert_eq!(canonical(&restored), before);

    let mut one_edit = Vec::new();
    for peers in [&mut control, &mut p] {
        peers[0].edit_jmd(&Op::Delete { id: parent }).unwrap();
        one_edit.push(measured_pull(peers));
        peers[1].edit_jmd(&splice(child, 0, 0, "子")).unwrap();
        peers[0].edit_jmd(&attr(id, "x/履歴", "甲")).unwrap();
        peers[2].edit_jmd(&attr(id, "x/履歴", "乙")).unwrap();
        peers[1].edit_jmd(&splice(id, 1, 0, "西")).unwrap();
        peers[2].edit_jmd(&splice(id, 1, 0, "東")).unwrap();
        settle(peers);
    }
    assert_eq!(canonical(&p), canonical(&control));
    assert_eq!(p[0].inbox(), control[0].inbox());
    assert_eq!(p[0].inbox().len(), 3);
    assert_eq!(
        p[0].versions(id, "x/履歴"),
        control[0].versions(id, "x/履歴")
    );
    assert_eq!(p[0].activity(parent, 2), control[0].activity(parent, 2));
    assert!(one_edit[1].iter().sum::<usize>() < one_edit[0].iter().sum());
    println!("jmd one_edit_request_and_reply={one_edit:?}");
    let again = canonical(&p);
    room.compact(&mut p, &file).unwrap();
    assert_eq!(canonical(&p), again);
    assert_eq!(p[0].inbox(), control[0].inbox());
    assert_eq!(p[0].activity(parent, 2), control[0].activity(parent, 2));
}

fn invoice_totals(bytes: &[u8]) -> Vec<Value> {
    let Document::Sheet(book) = load(bytes).unwrap() else {
        unreachable!()
    };
    let (Sheet::Table(t), Sheet::Layout(l)) = (&book.sheets[0], &book.sheets[1]) else {
        unreachable!()
    };
    let amount = t.columns.iter().find(|c| c.name == "金額").unwrap();
    let mut eval = Evaluator::new(&book);
    let mut out: Vec<_> = t
        .rows
        .iter()
        .map(|r| {
            assert!(r.cells[&amount.id.to_string()].is_null());
            eval.table_cell(t, r, amount).unwrap()
        })
        .collect();
    out.push(
        eval.layout_cell(l, l.cells.iter().find(|c| c.reference == "A3").unwrap())
            .unwrap(),
    );
    out
}

#[test]
fn jsheet_retains_typed_losers_formula_history_and_column_reservations_across_epochs() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sheet-group");
    let Document::Sheet(book) = load(INVOICE).unwrap() else {
        unreachable!()
    };
    let (Sheet::Table(t), Sheet::Layout(l)) = (&book.sheets[0], &book.sheets[1]) else {
        unreachable!()
    };
    let (mut room, mut p) = Room::jsheet(INVOICE, t.id, &endpoints()).unwrap();
    let (row, qty, amount, desc) = (
        t.rows[0].id,
        t.columns[1].id,
        t.columns[4].id,
        t.columns[0].id,
    );
    let hidden: Column =
        serde_json::from_value(json!({"id":block_id(1,24),"name":"過去欄","type":"number"}))
            .unwrap();
    p[0].edit_sheet(SheetEdit::AddColumn {
        column: hidden.clone(),
        after: None,
    })
    .unwrap();
    p[0].edit_sheet(SheetEdit::DeleteColumn(hidden.id)).unwrap();
    p[0].edit_sheet(SheetEdit::DeleteColumn(desc)).unwrap();
    p[1].edit_sheet(SheetEdit::Cell {
        row,
        column: desc,
        value: json!("復帰"),
    })
    .unwrap();
    settle(&mut p);
    for i in 1..=192 {
        p[1].edit_sheet(SheetEdit::Cell {
            row,
            column: qty,
            value: json!(i),
        })
        .unwrap();
        if i % 4 == 0 {
            p[1].edit_sheet(SheetEdit::Formula {
                column: amount,
                expression: format!("= 数量 * 単価 + {i}"),
            })
            .unwrap();
            p[1].edit_sheet(SheetEdit::MoveColumn {
                column: desc,
                after: if i % 8 == 0 { None } else { Some(qty) },
            })
            .unwrap();
        }
    }
    settle(&mut p);
    p[0].edit_sheet(SheetEdit::Cell {
        row,
        column: qty,
        value: json!(4.25),
    })
    .unwrap();
    p[2].edit_sheet(SheetEdit::Cell {
        row,
        column: qty,
        value: json!(5),
    })
    .unwrap();
    p[1].edit_sheet(SheetEdit::LayoutFormula {
        sheet: l.id,
        address: "A3".into(),
        expression: "= SUM(明細.金額) + 7".into(),
    })
    .unwrap();
    settle(&mut p);
    let before = canonical(&p);
    assert_eq!(
        invoice_totals(&before),
        [json!(600192), json!(18592), json!(618791)]
    );
    let (_, mut control) = copies(&room, &mut p, dir.path());
    let (old, wire_before) = (p[0].metrics().unwrap(), measured_pull(&mut p));
    room.compact(&mut p, &path).unwrap();
    let (new, wire_after) = (p[0].metrics().unwrap(), measured_pull(&mut p));
    assert_eq!(canonical(&p), before);
    assert_eq!(p[0].inbox().len(), 1);
    assert!(!p[0].inbox()[0].read);
    assert_eq!(
        p[0].versions(row, &qty.to_string()),
        control[0].versions(row, &qty.to_string())
    );
    assert_eq!(p[0].versions(row, &qty.to_string()).len(), 195);
    assert_eq!(p[0].versions(amount, "formula").len(), 49);
    assert_eq!(new.delete_set_bytes, 1);
    assert!(new.native_bytes < old.native_bytes && new.checkpoint_bytes < old.checkpoint_bytes);
    assert!(wire_after.iter().sum::<usize>() < wire_before.iter().sum());
    assert!(
        p[0].edit_sheet(SheetEdit::AddColumn {
            column: hidden,
            after: None
        })
        .is_err()
    );
    assert!(
        p[0].edit_sheet(SheetEdit::Formula {
            column: amount,
            expression: "= 過去欄 + 1".into()
        })
        .is_err()
    );
    println!(
        "jsheet {}",
        json!({"before":old,"after":new,"steady_before":wire_before,"steady_after":wire_after,
        "group_bytes":fs::metadata(&path).unwrap().len(),"canonical_bytes":before.len(),"sha":digest(&before)})
    );
    let mut one_edit = Vec::new();
    for peers in [&mut control, &mut p] {
        peers[0]
            .edit_sheet(SheetEdit::Cell {
                row,
                column: qty,
                value: json!(7),
            })
            .unwrap();
        one_edit.push(measured_pull(peers));
        peers[0]
            .edit_sheet(SheetEdit::Formula {
                column: amount,
                expression: "= 数量 * 単価 + 1".into(),
            })
            .unwrap();
        peers[2]
            .edit_sheet(SheetEdit::Formula {
                column: amount,
                expression: "= 数量 * 単価 + 8".into(),
            })
            .unwrap();
        peers[0].edit_sheet(SheetEdit::DeleteColumn(desc)).unwrap();
        peers[1]
            .edit_sheet(SheetEdit::Cell {
                row,
                column: desc,
                value: json!("再復活"),
            })
            .unwrap();
        settle(peers);
    }
    assert_eq!(canonical(&p), canonical(&control));
    assert_eq!(
        invoice_totals(&canonical(&p)),
        [json!(840008), json!(18408), json!(858423)]
    );
    assert_eq!(
        p[0].versions(amount, "formula"),
        control[0].versions(amount, "formula")
    );
    assert_eq!(p[0].inbox(), control[0].inbox());
    assert_eq!(p[0].inbox().len(), 2);
    assert!(one_edit[1].iter().sum::<usize>() < one_edit[0].iter().sum());
    println!("jsheet one_edit_request_and_reply={one_edit:?}");
}

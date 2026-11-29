use super::*;
use collab_proto::integration::room::lock_checkpoint;
use office_core::Sheet;

fn generations(sheet: bool) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("generations");
    let (mut room, mut p, object, column) = if sheet {
        let Document::Sheet(book) = load(INVOICE).unwrap() else {
            unreachable!()
        };
        let Sheet::Table(t) = &book.sheets[0] else {
            unreachable!()
        };
        let (room, p) = Room::jsheet(INVOICE, t.id, &endpoints()).unwrap();
        (room, p, t.rows[0].id, Some(t.columns[1].id))
    } else {
        let Document::Doc(doc) = load(WEEKLY).unwrap() else {
            unreachable!()
        };
        let (room, p) = Room::jmd(WEEKLY, &endpoints()).unwrap();
        (room, p, doc.blocks[0].id().unwrap(), None)
    };
    let mut epochs = Vec::new();
    let mut prev_bytes = None;
    for cut in 0..3 {
        epochs.push(room.epoch());
        if column.is_some() {
            p[0].edit_sheet(SheetEdit::DeleteRow(object)).unwrap();
        } else {
            p[0].edit_jmd(&Op::Delete { id: object }).unwrap();
        }
        for i in 0..24 {
            if let Some(col) = column {
                p[1].edit_sheet(SheetEdit::Cell {
                    row: object,
                    column: col,
                    value: json!(30 + 24 * cut + i),
                })
                .unwrap();
            } else {
                p[1].edit_jmd(&splice(object, 0, 0, &format!("{cut}-{i} ")))
                    .unwrap();
            }
        }
        settle(&mut p);
        if cut == 0 {
            let id = p[2].inbox()[0].id;
            p[2].mark_read(id).unwrap();
            settle(&mut p);
        }
        let before = canonical(&p);
        assert_ne!(prev_bytes.as_ref(), Some(&before));
        prev_bytes = Some(before.clone());
        let cursor: Vec<_> = p.iter().map(|q| q.cursor().unwrap()).collect();
        let inbox: Vec<_> = p.iter().map(Peer::inbox).collect();
        let metrics = p[0].metrics().unwrap();
        let activity = p[1].activity(object, 2);
        room.compact(&mut p, &path).unwrap();
        assert_eq!(canonical(&p), before);
        let (restored, live) = Room::restore_group(&path).unwrap();
        assert_eq!(restored, room);
        assert_eq!(canonical(&live), before);
        let archived_epoch = Room::previous_epoch(&path).unwrap().unwrap();
        assert_eq!(archived_epoch, epochs[cut]);
        let mut old = Room::recover_previous(&path, archived_epoch).unwrap();
        let cold = Command::new(env!("CARGO_BIN_EXE_yrs-integration"))
            .arg("previous")
            .arg(&path)
            .output()
            .unwrap();
        assert!(cold.status.success());
        assert_eq!(cold.stdout, before);
        assert_eq!(old.canonical, before);
        assert_eq!(canonical(&old.peers), before);
        assert_eq!(old.peers.iter().map(Peer::inbox).collect::<Vec<_>>(), inbox);
        for (q, c) in old.peers.iter().zip(&cursor) {
            assert_eq!(q.cursor().unwrap(), *c);
        }
        assert_eq!(old.peers[0].activity(object, 2), activity);
        assert_eq!(old.peers[0].metrics().unwrap().events, metrics.events);
        assert!(metrics.events > 0);
        assert_eq!(p[0].metrics().unwrap().events, 0);
        for &expired in &epochs[..cut] {
            assert!(Room::recover_previous(&path, expired).is_err());
        }
        assert!(Room::recover_previous(&path, room.epoch()).is_err());
        let archive_before = fs::read(&path).unwrap();
        assert!(old.room.compact(&mut old.peers, &path).is_err());
        assert_eq!(fs::read(&path).unwrap(), archive_before);
        if let Some(col) = column {
            old.peers[0]
                .edit_sheet(SheetEdit::Cell {
                    row: object,
                    column: col,
                    value: json!(9876),
                })
                .unwrap();
        } else {
            old.peers[0]
                .edit_jmd(&splice(object, 0, 0, "復元原稿 "))
                .unwrap();
        }
        settle(&mut old.peers);
        assert_ne!(canonical(&old.peers), before);
        let old_delta = packet(&old.peers, 0, 1);
        assert!(p[1].receive(&old_delta).is_err());
        assert_eq!(canonical(&p), before);
        let sizes = Room::generation_sizes(&path).unwrap();
        assert_eq!(sizes.total, fs::metadata(&path).unwrap().len() as usize);
        assert_eq!(sizes.canonical, before.len());
        assert!(sizes.total > sizes.previous + sizes.current + sizes.canonical);
        println!(
            "retention sheet={sheet} cut={} sizes={} extra={} sha={} old_events={} presentations={:?}",
            cut + 1,
            json!(sizes),
            sizes.total - sizes.current,
            digest(&before),
            metrics.events,
            inbox.iter().map(Vec::len).collect::<Vec<_>>()
        );
        (room, p) = Room::restore_group(&path).unwrap();
    }
}

#[test]
fn previous_weekly_generation_restores_all_bytes_and_raw_history_then_expires() {
    generations(false);
}
#[test]
fn previous_invoice_generation_restores_all_bytes_and_raw_history_then_expires() {
    generations(true);
}

#[test]
fn archive_survives_membership_changes_incomplete_barriers_and_failed_publication() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("archive");
    let (mut room, mut p) = Room::jmd(SEED, &endpoints()).unwrap();
    let genesis = room.epoch();
    room.enroll(&mut p, device(4, 4), &path).unwrap();
    assert_eq!(Room::generation_sizes(&path).unwrap().previous, 0);
    assert!(Room::recover_previous(&path, genesis).is_err());
    let retained = room.epoch();
    room.compact(&mut p, &path).unwrap();
    let historical = Room::recover_previous(&path, retained).unwrap().canonical;
    room.handoff(&mut p, 4, device(5, 5), &path).unwrap();
    assert_eq!(
        Room::recover_previous(&path, retained).unwrap().canonical,
        historical
    );
    let published = fs::read(&path).unwrap();
    let (mut other_room, mut other_peers) = Room::jmd(SEED, &endpoints()).unwrap();
    assert!(other_room.compact(&mut other_peers, &path).is_err());
    assert_eq!(fs::read(&path).unwrap(), published);
    let now = room.epoch();
    let lock = lock_checkpoint(&path).unwrap();
    assert!(room.compact(&mut p, &path).is_err());
    drop(lock);
    p[0].edit_jmd(&splice(seed_blocks()[2].id, 0, 0, "未配送"))
        .unwrap();
    assert!(room.compact(&mut p, &path).is_err());
    assert_eq!(room.epoch(), now);
    assert_eq!(fs::read(&path).unwrap(), published);
    let mut truncated = published;
    truncated.truncate(truncated.len() / 2);
    fs::write(&path, &truncated).unwrap();
    assert!(Room::restore_group(&path).is_err());
    assert!(Room::recover_previous(&path, retained).is_err());
    settle(&mut p);
    assert!(room.compact(&mut p, &path).is_err());
    assert_eq!(fs::read(&path).unwrap(), truncated);
    assert_eq!(room.epoch(), now);
    truncated[0] ^= 1;
    fs::write(&path, &truncated).unwrap();
    assert!(room.compact(&mut p, &path).is_err());
    assert_eq!(fs::read(&path).unwrap(), truncated);
}

use collab_proto::{
    Id, Op, block_id,
    integration::{
        measure::WEEKLY,
        room::{Device, Notice, Peer, Room, SheetEdit},
    },
    seed_blocks,
};
use office_core::{Document, SaveMode, load, save, snapshot::digest};
use serde_json::{Value, json};
use std::{fs, path::Path, process::Command};

#[path = "room/compaction.rs"]
mod compaction;
#[path = "room/identity.rs"]
mod identity;
#[path = "room/injection.rs"]
mod injection;
#[path = "room/retention.rs"]
mod retention;
#[path = "room/transport.rs"]
mod transport;

const SEED: &[u8] = include_bytes!("../seed.jmd");
const INVOICE: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/fixtures/invoice.jsheet"
));

fn device(owner: u8, installation: u8) -> Device {
    Device {
        principal: block_id(owner, 8000),
        installation: block_id(installation, 9000),
    }
}
fn endpoints() -> [Device; 3] {
    [device(1, 1), device(2, 2), device(1, 3)]
}
fn splice(id: Id, at: usize, delete: usize, text: &str) -> Op {
    Op::Splice {
        id,
        at,
        delete,
        text: text.into(),
    }
}
fn attr(id: Id, key: &str, value: &str) -> Op {
    Op::SetAttr {
        id,
        key: key.into(),
        value: value.into(),
    }
}
fn packet(peers: &[Peer], from: usize, to: usize) -> Vec<u8> {
    peers[from].delta_for(&peers[to].cursor().unwrap()).unwrap()
}
fn send(peers: &mut [Peer], from: usize, to: usize) -> Vec<Notice> {
    let wire = packet(peers, from, to);
    peers[to].receive(&wire).unwrap()
}
fn settle(peers: &mut [Peer]) {
    // Full exchange, followed by a replay with each peer's older cursor.
    let mut packets = Vec::new();
    for to in 0..peers.len() {
        for from in (0..peers.len()).rev().filter(|i| *i != to) {
            packets.push((to, packet(peers, from, to)));
        }
    }
    for (to, wire) in &packets {
        peers[*to].receive(wire).unwrap();
    }
    for (to, wire) in packets.iter().rev() {
        assert!(peers[*to].receive(wire).unwrap().is_empty());
    }
}
fn canonical(peers: &[Peer]) -> Vec<u8> {
    let bytes = peers[0].snapshot().unwrap();
    for p in peers {
        assert_eq!(p.snapshot().unwrap(), bytes);
    }
    assert_eq!(
        save(&load(&bytes).unwrap(), SaveMode::SingleText).unwrap(),
        bytes
    );
    bytes
}
fn copies(room: &Room, peers: &mut [Peer], dir: &Path) -> (Room, Vec<Peer>) {
    room.checkpoint(&dir.join("roster")).unwrap();
    let room = Room::restore(&dir.join("roster")).unwrap();
    let peers = peers
        .iter_mut()
        .map(|p| {
            let file = dir.join(format!("device-{}", p.writer().slot));
            p.checkpoint(&file).unwrap();
            room.resume(p.writer().device, &file).unwrap()
        })
        .collect();
    (room, peers)
}

#[test]
fn offline_delivery_reads_replay_and_a_new_process_keep_personal_inboxes() {
    let devices = [device(1, 1), device(2, 2), device(1, 3), device(4, 4)];
    let (room, mut p) = Room::jmd(SEED, &devices).unwrap();
    let (one, two) = (seed_blocks()[1].id, seed_blocks()[0].id);
    p[0].edit_jmd(&Op::Delete { id: one }).unwrap();
    p[0].edit_jmd(&Op::Delete { id: two }).unwrap();
    p[3].edit_jmd(&Op::Delete { id: one }).unwrap();
    p[1].edit_jmd(&splice(one, 0, 0, "復")).unwrap();
    p[1].edit_jmd(&splice(two, 0, 0, "帰")).unwrap();
    assert!(send(&mut p, 0, 1).is_empty());
    assert!(send(&mut p, 3, 1).is_empty());
    p[1].edit_jmd(&Op::Delete { id: one }).unwrap();
    p[1].edit_jmd(&attr(two, "担当", "遠隔")).unwrap();
    assert!(p[0].inbox().is_empty());
    let queued = packet(&p, 1, 0);
    let delivered = send(&mut p, 1, 2);
    assert_eq!(
        delivered
            .iter()
            .map(|n| (n.id.block, n.id.delete_sequence, n.read))
            .collect::<Vec<_>>(),
        [(one, 1, false), (two, 2, false)]
    );
    let first = delivered[0].id;
    p[2].mark_read(first).unwrap();
    let once = p[2].cursor().unwrap();
    p[2].mark_read(first).unwrap();
    assert_eq!(p[2].cursor().unwrap(), once);
    let other = send(&mut p, 1, 3);
    assert_eq!(other.len(), 1);
    assert_eq!(other[0].id.recipient, 4);
    assert!(p[2].mark_read(other[0].id).is_err());
    assert!(p[3].mark_read(first).is_err());
    // The receipt reaches the original, disconnected installation before the
    // old delivery packet. The new notification is already read on first view.
    let received = send(&mut p, 2, 0);
    assert_eq!(
        received.iter().map(|n| n.read).collect::<Vec<_>>(),
        [true, false]
    );
    assert!(p[0].receive(&queued).unwrap().is_empty());
    settle(&mut p);
    let bytes = canonical(&p);
    assert_eq!(p[0].inbox(), p[2].inbox());
    assert!(p[1].inbox().is_empty());
    assert!(!p[3].inbox()[0].read);
    let dir = tempfile::tempdir().unwrap();
    let (manifest, local) = (dir.path().join("room"), dir.path().join("device"));
    room.checkpoint(&manifest).unwrap();
    p[0].checkpoint(&local).unwrap();
    let mut reopened = Room::restore(&manifest)
        .unwrap()
        .resume(devices[0], &local)
        .unwrap();
    assert!(reopened.receive(&queued).unwrap().is_empty());
    assert_eq!(reopened.inbox(), received);
    let out = Command::new(env!("CARGO_BIN_EXE_yrs-integration"))
        .arg("inbox")
        .arg(&manifest)
        .arg(&local)
        .arg(devices[0].principal.to_string())
        .arg(devices[0].installation.to_string())
        .output()
        .unwrap();
    assert!(out.status.success(), "{:?}", out.stderr);
    let report: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(report["inbox"], json!(received));
    assert_eq!(report["sha256"], digest(&bytes));
    println!(
        "delivery recipients=2,0,2,1 read=1,0,1,0 queued_bytes={} canonical={} sha={}",
        queued.len(),
        bytes.len(),
        digest(&bytes)
    );
}

#[test]
fn late_earlier_notice_sorts_before_an_already_read_later_notice() {
    let (_, mut p) = Room::jmd(SEED, &[device(1, 1), device(2, 2), device(3, 3)]).unwrap();
    let (first, last) = (seed_blocks()[2].id, seed_blocks()[0].id);
    p[0].edit_jmd(&Op::Delete { id: first }).unwrap();
    p[0].edit_jmd(&Op::Delete { id: last }).unwrap();
    p[1].edit_jmd(&splice(first, 0, 0, "甲")).unwrap();
    p[2].edit_jmd(&splice(last, 0, 0, "乙")).unwrap();
    let late = send(&mut p, 2, 0);
    assert_eq!(late[0].id.delete_sequence, 2);
    p[0].mark_read(late[0].id).unwrap();
    let early = send(&mut p, 1, 0);
    assert_eq!(early[0].id.delete_sequence, 1);
    assert_eq!(
        p[0].inbox()
            .iter()
            .map(|n| (n.id.block, n.read))
            .collect::<Vec<_>>(),
        [(first, false), (last, true)]
    );
    settle(&mut p);
    canonical(&p);
}

#[test]
fn concurrent_reads_are_monotone_and_a_second_revival_gets_a_new_key() {
    let (_, mut p) = Room::jmd(SEED, &endpoints()).unwrap();
    let id = seed_blocks()[0].id;
    p[0].edit_jmd(&Op::Delete { id }).unwrap();
    p[1].edit_jmd(&splice(id, 0, 0, "1")).unwrap();
    settle(&mut p);
    let old = p[0].inbox()[0].id;
    p[0].mark_read(old).unwrap();
    p[2].mark_read(old).unwrap();
    settle(&mut p);
    p[0].edit_jmd(&Op::Delete { id }).unwrap();
    p[2].edit_jmd(&splice(id, 0, 0, "2")).unwrap();
    settle(&mut p);
    for i in [0, 2] {
        assert_eq!(
            p[i].inbox()
                .iter()
                .map(|n| (n.id.delete_sequence, n.read))
                .collect::<Vec<_>>(),
            [(1, true), (2, false)]
        );
    }
    assert!(p[1].inbox().is_empty());
}

use super::{JmdSession, MAX_EDITORS, invalid, jmd::document};
use crate::{Id, Op, block_id, workload::mix_order};
use office_core::{
    Block, Document, SaveMode, load, operations::block_text, save, snapshot::digest,
};
use serde::Serialize;
use std::{io, time::Instant};

pub const WEEKLY: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/fixtures/weekly-report.jmd"
));
pub const SEED: u64 = 20261129;

fn splice(id: Id, text: String) -> Op {
    Op::Splice {
        id,
        at: 0,
        delete: 0,
        text,
    }
}

fn find(blocks: &[Block], id: Id) -> &Block {
    blocks
        .iter()
        .find(|b| b.id() == Some(id))
        .expect("expected block in saved JMD")
}

fn check_saved(bytes: &[u8]) -> office_core::DocFile {
    let model = load(bytes).expect("office-core loads the saved snapshot");
    assert_eq!(save(&model, SaveMode::SingleText).unwrap(), bytes);
    let Document::Doc(doc) = model else {
        unreachable!()
    };
    doc
}

#[derive(Serialize)]
pub struct OfflineMeasurement {
    pub common_edits: usize,
    pub offline_edits: usize,
    pub online_edits: usize,
    pub vector_bytes: [usize; 2],
    pub diff_bytes: [usize; 2],
    pub full_bytes: [usize; 2],
    pub repeat_diff_bytes: [usize; 2],
    pub sync_us: u128,
    pub jmd_bytes: usize,
    pub sha256: String,
}

pub fn offline() -> io::Result<OfflineMeasurement> {
    let mut a = JmdSession::join(1, &JmdSession::import(WEEKLY)?)?;
    let first = document(WEEKLY)?.blocks[0].id().unwrap();
    let left = block_id(1, 10);
    let right = block_id(2, 10);
    for (id, text) in [(left, "切断前"), (right, "接続側")] {
        a.edit(&Op::Insert {
            id,
            after: Some(first),
            text: text.into(),
        })?;
    }
    const HISTORY: usize = 128;
    for n in 0..HISTORY {
        a.edit(&Op::SetAttr {
            id: first,
            key: "status".into(),
            value: format!("共通{n}"),
        })?;
    }
    let mut b = JmdSession::join(2, &a.state())?;
    const OFFLINE: usize = 1_000;
    const ONLINE: usize = 64;
    let token = |i| format!("離{i:04} ");
    let online_token = |i| format!("在{i:02} ");
    for n in 0..OFFLINE {
        a.edit(&splice(left, token(n)))?;
    }
    for n in 0..ONLINE {
        b.edit(&splice(right, online_token(n)))?;
    }

    // Capture both senders' full-state alternatives at the same pre-handshake cut.
    let full_bytes = [a.state().len(), b.state().len()];
    let start = Instant::now();
    let (av, bv) = (a.state_vector(), b.state_vector());
    let (ab, ba) = (a.diff(&bv)?, b.diff(&av)?);
    a.receive(&ba)?;
    b.receive(&ab)?;
    let sync_us = start.elapsed().as_micros();
    let bytes = a.snapshot()?;
    assert_eq!(b.snapshot()?, bytes);
    let doc = check_saved(&bytes);
    assert_eq!(
        block_text(find(&doc.blocks, left)),
        (0..OFFLINE).rev().map(token).collect::<String>() + "切断前"
    );
    assert_eq!(
        block_text(find(&doc.blocks, right)),
        (0..ONLINE).rev().map(online_token).collect::<String>() + "接続側"
    );
    let (again_ab, again_ba) = (a.diff(&b.state_vector())?, b.diff(&a.state_vector())?);
    b.receive(&again_ab)?;
    a.receive(&again_ba)?;
    assert_eq!(a.snapshot()?, bytes);
    assert_eq!(b.snapshot()?, bytes);
    Ok(OfflineMeasurement {
        common_edits: HISTORY + 2,
        offline_edits: OFFLINE,
        online_edits: ONLINE,
        vector_bytes: [av.len(), bv.len()],
        diff_bytes: [ab.len(), ba.len()],
        full_bytes,
        repeat_diff_bytes: [again_ab.len(), again_ba.len()],
        sync_us,
        jmd_bytes: bytes.len(),
        sha256: digest(&bytes),
    })
}

#[derive(Serialize)]
pub struct ScaleMeasurement {
    pub editors: u8,
    pub edits: usize,
    pub import_bytes_per_editor: usize,
    pub shared_vector_bytes: usize,
    pub frames_delivered: usize,
    pub emitted_bytes: usize,
    pub delivered_bytes: usize,
    pub local_apply_us: u128,
    pub encode_us: u128,
    pub remote_apply_us: u128,
    pub jmd_checks_us: u128,
    pub jmd_bytes: usize,
    pub sha256: String,
}

pub fn scale(editors: u8) -> io::Result<ScaleMeasurement> {
    if !(2..=MAX_EDITORS).contains(&editors) {
        return Err(invalid("scale trial requires 2 to 50 editors"));
    }
    let state = JmdSession::import(WEEKLY)?;
    let mut peers = (1..=editors)
        .map(|a| JmdSession::join(a, &state))
        .collect::<io::Result<Vec<_>>>()?;
    let base_vector = peers[0].state_vector();
    let doc = document(WEEKLY)?;
    let first = doc.blocks[0].id().unwrap();
    let last = doc.blocks.last().unwrap().id();
    let token = |a, n| format!("筆{a:02}-{n:02} ");
    let start = Instant::now();
    for peer in &mut peers {
        let a = peer.actor();
        let id = block_id(a, 1);
        peer.edit(&Op::Insert {
            id,
            after: last,
            text: "原稿".into(),
        })?;
        peer.edit(&Op::SetAttr {
            id,
            key: "writer".into(),
            value: a.to_string(),
        })?;
        peer.edit(&Op::SetAttr {
            id: first,
            key: "reviewer".into(),
            value: a.to_string(),
        })?;
        peer.edit(&Op::Move {
            id,
            after: Some(first),
        })?;
        for n in 0..16 {
            peer.edit(&splice(id, token(a, n)))?;
        }
    }
    let local_apply_us = start.elapsed().as_micros();
    let start = Instant::now();
    let frames = peers
        .iter()
        .map(|p| p.diff(&base_vector))
        .collect::<io::Result<Vec<_>>>()?;
    let encode_us = start.elapsed().as_micros();
    let emitted_bytes = frames.iter().map(Vec::len).sum();
    let mut delivered_bytes = 0;
    let mut frames_delivered = 0;
    let start = Instant::now();
    for (i, peer) in peers.iter_mut().enumerate() {
        for src in mix_order(frames.len(), SEED + i as u64) {
            if src != i {
                peer.receive(&frames[src])?;
                delivered_bytes += frames[src].len();
                frames_delivered += 1;
            }
        }
    }
    let remote_apply_us = start.elapsed().as_micros();
    let start = Instant::now();
    let bytes = peers[0].snapshot()?;
    for peer in &peers {
        let actual = peer.snapshot()?;
        assert_eq!(actual, bytes);
        let saved = check_saved(&actual);
        assert_eq!(saved.blocks.len(), doc.blocks.len() + usize::from(editors));
        let Block::Known(heading) = find(&saved.blocks, first) else {
            unreachable!()
        };
        assert_eq!(heading.attrs["reviewer"], editors.to_string());
        for a in 1..=editors {
            let b = find(&saved.blocks, block_id(a, 1));
            assert_eq!(
                block_text(b),
                (0..16).rev().map(|n| token(a, n)).collect::<String>() + "原稿"
            );
            let Block::Known(b) = b else { unreachable!() };
            assert_eq!(b.attrs["writer"], a.to_string());
        }
    }
    Ok(ScaleMeasurement {
        editors,
        edits: 20 * usize::from(editors),
        import_bytes_per_editor: state.len(),
        shared_vector_bytes: base_vector.len(),
        frames_delivered,
        emitted_bytes,
        delivered_bytes,
        local_apply_us,
        encode_us,
        remote_apply_us,
        jmd_checks_us: start.elapsed().as_micros(),
        jmd_bytes: bytes.len(),
        sha256: digest(&bytes),
    })
}

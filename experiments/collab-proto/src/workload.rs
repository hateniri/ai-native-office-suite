use crate::{BlockView, Op, Replica, Store, block_id, seed_blocks};
use office_core::snapshot::digest;
use serde::Serialize;
use std::{collections::BTreeMap, time::Instant};

/// SplitMix64, independent of Rust's randomized hash or rand crate versions.
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        z ^ (z >> 31)
    }
    fn index(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

pub type Trace = Vec<(usize, Op)>;

/// Plan against three independent local views. All array and text positions
/// are valid at issue time; neither backend influences the trace or its IDs.
pub fn trace(seed: u64, count: usize) -> Trace {
    let mut rng = Rng(seed);
    let mut views = [seed_blocks(), seed_blocks(), seed_blocks()];
    let mut trace = Vec::with_capacity(count);
    for step in 0..count {
        let peer = step % 3;
        let blocks = &mut views[peer];
        let index = rng.index(blocks.len());
        let id = blocks[index].id;
        let kind = rng.index(5);
        let op = match kind {
            0 => {
                let index = rng.index(blocks.len() + 1);
                let after = index.checked_sub(1).map(|i| blocks[i].id);
                let id = block_id((peer + 1) as u8, (step + 1) as u32);
                let text = format!("追記{step}");
                blocks.insert(
                    index,
                    BlockView {
                        id,
                        text: text.clone(),
                        attrs: BTreeMap::new(),
                    },
                );
                Op::Insert { id, after, text }
            }
            1 if blocks.len() > 1 => {
                blocks.remove(index);
                Op::Delete { id }
            }
            2 if blocks.len() > 1 => {
                let block = blocks.remove(index);
                // Choose a different effective position.
                let choice = rng.index(blocks.len());
                let dest = choice + usize::from(choice >= index);
                let after = dest.checked_sub(1).map(|i| blocks[i].id);
                blocks.insert(dest, block);
                Op::Move { id, after }
            }
            3 => {
                let key = ["tone", "audience", "style"][rng.index(3)].to_owned();
                let value = format!("v{peer}-{step}");
                Op::SetAttr { id, key, value }
            }
            _ => {
                let current = &mut blocks[index].text;
                let indices: Vec<_> = current
                    .char_indices()
                    .map(|(i, _)| i)
                    .chain([current.len()])
                    .collect();
                let at = rng.index(indices.len());
                let delete = rng.index(1 + 2.min(indices.len() - 1 - at));
                let text = ["日", "字", "🌱", "編", "é", "A"][rng.index(6)].to_owned();
                current.replace_range(indices[at]..indices[at + delete], &text);
                Op::Splice {
                    id,
                    at,
                    delete,
                    text,
                }
            }
        };
        trace.push((peer, op));
    }
    trace
}

pub fn mix_order(n: usize, seed: u64) -> Vec<usize> {
    let mut rng = Rng(seed);
    let mut order: Vec<_> = (0..n).collect();
    for i in (1..n).rev() {
        let j = rng.index(i + 1);
        order.swap(i, j);
    }
    order
}

pub fn counts(trace: &Trace) -> [usize; 5] {
    let mut counts = [0; 5];
    for (_, op) in trace {
        counts[match op {
            Op::Insert { .. } => 0,
            Op::Delete { .. } => 1,
            Op::Move { .. } => 2,
            Op::SetAttr { .. } => 3,
            Op::Splice { .. } => 4,
        }] += 1;
    }
    counts
}

#[derive(Serialize)]
pub struct Measurement {
    pub apply_us: u128,
    pub deliver_us: u128,
    pub update_bytes: usize,
    pub delivered_bytes: usize,
    pub state_bytes: [usize; 3],
    pub canonical_sha256: String,
}

pub fn run<S: Store>(trace: &Trace, order: &[usize], duplicate: bool) -> Measurement {
    let mut peers = Replica::<S>::peers();
    let start = Instant::now();
    let frames: Vec<_> = trace
        .iter()
        .map(|(p, op)| (*p, peers[*p].apply(op)))
        .collect();
    let apply_us = start.elapsed().as_micros();
    let update_bytes = frames.iter().map(|(_, bytes)| bytes.len()).sum();
    let mut delivered_bytes = 0;
    let start = Instant::now();
    for &i in order {
        let (source, data) = &frames[i];
        for (dest, peer) in peers.iter_mut().enumerate() {
            if dest != *source {
                peer.receive(data);
                delivered_bytes += data.len();
                if duplicate {
                    peer.receive(data);
                    delivered_bytes += data.len();
                }
            }
        }
    }
    let deliver_us = start.elapsed().as_micros();
    let view = peers[0].view();
    let bytes = view.canonical();
    for peer in &peers[1..] {
        assert_eq!(
            peer.view(),
            view,
            "divergent block model or conflict history"
        );
        assert_eq!(peer.canonical(), bytes, "divergent JMD bytes");
    }
    let saved = office_core::load(&bytes).unwrap();
    let office_core::Document::Doc(doc) = &saved else {
        unreachable!()
    };
    assert_eq!(doc.blocks.len(), view.blocks.len());
    for (block, expected) in doc.blocks.iter().zip(&view.blocks) {
        assert_eq!(block.id(), Some(expected.id));
        assert_eq!(office_core::operations::block_text(block), expected.text);
        let office_core::Block::Known(block) = block else {
            unreachable!()
        };
        for (key, value) in &expected.attrs {
            assert_eq!(block.attrs[key].as_str(), Some(value.as_str()));
        }
    }
    assert_eq!(
        office_core::save(&saved, office_core::SaveMode::SingleText).unwrap(),
        bytes
    );
    let state_bytes = std::array::from_fn(|i| peers[i].save().len());
    Measurement {
        apply_us,
        deliver_us,
        update_bytes,
        delivered_bytes,
        state_bytes,
        canonical_sha256: digest(&bytes),
    }
}

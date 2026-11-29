use super::{
    wire::{Group, pack},
    *,
};
use crate::{Life, positions};
use yrs::updates::encoder::Encode;

/// Number of edits (including ancestor/dependency touches) and deletions a
/// writer made to one object. Logical sequence numbers survive every epoch.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Activity {
    pub edits: u64,
    pub deletions: u64,
    pub first: u32,
    pub last: u32,
}

impl Activity {
    fn include(&mut self, other: Self) {
        if self.edits + self.deletions == 0 {
            self.first = other.first;
        }
        self.edits += other.edits;
        self.deletions += other.deletions;
        self.first = self.first.min(other.first);
        self.last = self.last.max(other.last);
    }
}

fn activity(replica: &Replica<YrsStore>) -> BTreeMap<(Id, u8), Activity> {
    let mut by_author = BTreeMap::<_, Activity>::new();
    for (key, value) in replica.store.fields() {
        if let Some(suffix) = key.strip_prefix("activity/") {
            let (id, actor) = suffix.split_once('/').unwrap();
            by_author
                .entry((id.parse().unwrap(), actor.parse().unwrap()))
                .or_default()
                .include(serde_json::from_str(&value).unwrap());
        } else if let Some(event) = key.strip_prefix("event/") {
            let id = event.split('/').next().unwrap().parse().unwrap();
            let life: Life = serde_json::from_str(&value).unwrap();
            let sequence = life.at.sequence();
            by_author
                .entry((id, life.at.actor))
                .or_default()
                .include(Activity {
                    edits: u64::from(!life.deleted),
                    deletions: u64::from(life.deleted),
                    first: sequence,
                    last: sequence,
                });
        }
    }
    by_author
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Metrics {
    pub native_bytes: usize,
    pub checkpoint_bytes: usize,
    pub delete_set_bytes: usize,
    pub events: usize,
    pub placements: usize,
    pub proofs: usize,
}

impl Peer {
    pub fn activity(&self, id: Id, writer: u8) -> Activity {
        activity(self.doc.replica())
            .get(&(id, writer))
            .copied()
            .unwrap_or_default()
    }

    pub fn metrics(&mut self) -> io::Result<Metrics> {
        let checkpoint_bytes = self.checkpoint_bytes()?.len();
        let store = &mut self.doc.replica_mut().store;
        Ok(Metrics {
            native_bytes: store.save().len(),
            checkpoint_bytes,
            delete_set_bytes: store.snapshot_marker()?.delete_set.encode_v1().len(),
            events: store
                .fields()
                .iter()
                .filter(|(k, _)| k.starts_with("event/"))
                .count(),
            placements: store.order().len(),
            proofs: self.chains.values().map(Vec::len).sum(),
        })
    }

    /// The closed frontier makes every subsequent edit causally later than
    /// every discarded event. Store the notices that those events established.
    fn compacted_native(&self) -> io::Result<Vec<u8>> {
        let r = self.doc.replica();
        let mut fields: BTreeMap<_, _> = r
            .store
            .fields()
            .into_iter()
            .filter(|(k, _)| {
                !["event/", "attr/", "history/", "activity/"]
                    .iter()
                    .any(|prefix| k.starts_with(prefix))
            })
            .collect();
        for ((id, key), versions) in r.view().attribute_history {
            fields.insert(
                format!("history/{id}/{key}"),
                serde_json::to_string(&versions).map_err(io::Error::other)?,
            );
        }
        for ((id, actor), counts) in activity(r) {
            fields.insert(
                format!("activity/{id}/{actor}"),
                serde_json::to_string(&counts).map_err(io::Error::other)?,
            );
        }
        for id in r.notifications() {
            fields.insert(
                notice_key("notice", id),
                serde_json::to_string(&id).map_err(io::Error::other)?,
            );
        }
        let order = r.store.order();
        let selected = positions(&order);
        let survivors: Vec<_> = order
            .into_iter()
            .enumerate()
            .filter_map(|(i, p)| (selected[&p.id] == i).then_some(p))
            .collect();
        Ok(r.store.repack(fields, &survivors))
    }
}

impl Room {
    /// Borrow every registered editor for the whole barrier; a disconnected
    /// or lagging member prevents the epoch transition.
    fn barrier(&self, peers: &[Peer]) -> io::Result<()> {
        let slots: BTreeSet<_> = peers.iter().map(|p| p.writer.slot).collect();
        if slots != self.active || peers.len() != slots.len() {
            return Err(invalid(
                "every active installation must attend the barrier exactly once",
            ));
        }
        let first = &peers[0];
        let marker = first.doc.replica().store.snapshot_marker()?;
        for p in peers {
            self.verify(p.context())?;
            if p.room != *self
                || p.chains != first.chains
                || p.doc.replica().store.snapshot_marker()? != marker
            {
                return Err(invalid(
                    "members disagree on revision proofs, state vector or deletion set; synchronize first",
                ));
            }
        }
        Ok(())
    }

    pub fn compact(&mut self, peers: &mut Vec<Peer>, group_file: &Path) -> io::Result<()> {
        self.transition(peers, None, group_file)
    }

    pub fn enroll(
        &mut self,
        peers: &mut Vec<Peer>,
        device: Device,
        group_file: &Path,
    ) -> io::Result<()> {
        self.transition(peers, Some((None, device)), group_file)
    }

    pub fn handoff(
        &mut self,
        peers: &mut Vec<Peer>,
        retiring: u8,
        device: Device,
        group_file: &Path,
    ) -> io::Result<()> {
        self.transition(peers, Some((Some(retiring), device)), group_file)
    }

    fn transition(
        &mut self,
        peers: &mut Vec<Peer>,
        assignment: Option<(Option<u8>, Device)>,
        path: &Path,
    ) -> io::Result<()> {
        self.barrier(peers)?;
        let mut next = self.clone();
        next.epoch = fresh()?;
        if let Some((retiring, device)) = assignment {
            if let Some(retiring) = retiring {
                if !next.active.remove(&retiring) {
                    return Err(invalid("cannot hand off an inactive writer"));
                }
                let old = peers.iter().find(|p| p.writer.slot == retiring).unwrap();
                if !old.delivered.is_empty() {
                    next.retired_deliveries
                        .insert(retiring, old.delivered.clone());
                }
            }
            next.allocate(device)?;
        }

        let canonical = peers[0].snapshot()?;
        let notices = peers[0].doc.replica().notifications();
        let view = peers[0].doc.replica().view();
        for p in peers.iter().skip(1) {
            if p.snapshot()? != canonical
                || p.doc.replica().notifications() != notices
                || p.doc.replica().view() != view
            {
                return Err(invalid(
                    "members disagree on the materialized document or history",
                ));
            }
        }
        // Membership changes fence previous writers without trimming the
        // native document's history. Compaction is a separate explicit action.
        let native = if assignment.is_none() {
            peers[0].compacted_native()?
        } else {
            peers[0].doc.replica_mut().save()
        };
        let mut delivered = BTreeMap::new();
        for &slot in &next.active {
            let device = next.grants[&slot];
            let mut inbox = peers
                .iter()
                .find(|p| p.writer.slot == slot)
                .map(|p| p.delivered.clone())
                .unwrap_or_default();
            // A re-enrolled installation with the same principal has already
            // seen these notifications, even if its writer number changed.
            if let Some(previous) = next
                .retired_deliveries
                .keys()
                .copied()
                .find(|s| next.grants[s] == device)
            {
                inbox.extend(next.retired_deliveries.remove(&previous).unwrap());
            }
            delivered.insert(slot, inbox);
        }
        let mut replacements = Vec::new();
        for (&slot, inbox) in &delivered {
            let mut p = Peer::join(&next, slot, &native)?;
            if p.snapshot()? != canonical
                || p.doc.replica().view() != view
                || p.doc.replica().notifications() != notices
            {
                return Err(invalid(
                    "rebuilt epoch changed the office document, register history or notices",
                ));
            }
            p.restore_inbox(inbox.clone())?;
            replacements.push(p);
        }
        // The roster, all delivery cursors and a single shared Yrs state
        // become durable together, before publishing the replacement peers.
        let group = Group {
            room: next.clone(),
            delivered,
            chains: BTreeMap::new(),
        };
        let current = pack(b'G', &group, &native)?;
        let _lock = super::retention::lock(path)?;
        let previous = super::retention::previous_at(path, self, assignment.is_some())?;
        let bytes = if assignment.is_none() {
            let old_group = Group {
                room: self.clone(),
                delivered: peers
                    .iter()
                    .map(|p| (p.writer.slot, p.delivered.clone()))
                    .collect(),
                chains: peers[0].chains.clone(),
            };
            let raw = peers[0].doc.replica_mut().save();
            let archive = pack(b'G', &old_group, &raw)?;
            super::retention::bundle(&current, &archive, &canonical)?
        } else if let Some((archive, canonical)) = previous {
            super::retention::bundle(&current, &archive, &canonical)?
        } else {
            current
        };
        super::super::replace_file(path, &bytes, || {
            *self = next;
            *peers = replacements;
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{TextChange, block_id, seed_blocks};

    fn two_peers() -> (Room, Vec<Peer>) {
        let devices = [1, 2].map(|i| Device {
            principal: block_id(i, 1),
            installation: block_id(i, 2),
        });
        Room::jmd(include_bytes!("../../../seed.jmd"), &devices).unwrap()
    }

    #[test]
    fn identical_native_vectors_with_different_delete_sets_are_not_a_barrier() {
        let (mut room, mut peers) = two_peers();
        // Exercise a deletion-only native packet, which does not advance the
        // Yrs vector. Normal editor operations also change causal metadata.
        let id = seed_blocks()[0].id;
        peers[0].doc.replica_mut().store.commit(Change {
            id,
            fields: vec![],
            placement: None,
            text: Some(TextChange::Splice {
                byte: 0,
                remove_bytes: "計".len(),
                insert: String::new(),
            }),
        });
        let a = peers[0].doc.replica().store.snapshot_marker().unwrap();
        let b = peers[1].doc.replica().store.snapshot_marker().unwrap();
        assert_eq!(a.state_map, b.state_map);
        assert_ne!(a.delete_set, b.delete_set);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("group");
        assert!(room.compact(&mut peers, &path).is_err());
        let packet = peers[0].delta_for(&peers[1].cursor().unwrap()).unwrap();
        peers[1].receive(&packet).unwrap();
        room.compact(&mut peers, &path).unwrap();
        assert_eq!(peers[0].snapshot().unwrap(), peers[1].snapshot().unwrap());
    }

    #[test]
    fn pending_native_dependency_blocks_the_barrier_even_before_the_vector_advances() {
        let (mut room, mut peers) = two_peers();
        let id = seed_blocks()[0].id;
        let mut side = JmdSession::join(3, &peers[0].doc.replica_mut().save()).unwrap();
        let operation = |text: &str| Op::Splice {
            id,
            at: 0,
            delete: 0,
            text: text.into(),
        };
        side.edit(&operation("甲")).unwrap();
        let latter = side.edit(&operation("乙")).unwrap();
        peers[1]
            .doc
            .replica_mut()
            .store
            .apply_bytes(&latter)
            .unwrap();
        assert!(peers[1].doc.replica().store.snapshot_marker().is_err());
        let tmp = tempfile::tempdir().unwrap();
        assert!(
            room.compact(&mut peers, &tmp.path().join("blocked"))
                .is_err()
        );
    }
}

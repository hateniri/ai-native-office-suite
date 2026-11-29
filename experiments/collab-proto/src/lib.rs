//! Compare two editing-state representations of the same office document.
#[cfg(feature = "comparison")]
mod am;
pub mod integration;
mod model;
pub mod workload;
mod y;

#[cfg(feature = "comparison")]
pub use am::AutomergeStore;
pub use model::{Attribute, BlockView, Op, Placement, Stamp, View, block_id, seed_blocks};
use model::{Life, frontier, positions};
pub use office_core::Id;
use std::collections::BTreeMap;
pub use y::YrsStore;

/// One native transaction per user operation, including its causal metadata.
pub struct Change {
    pub id: Id,
    pub fields: Vec<(String, String)>,
    pub placement: Option<(usize, Placement)>,
    pub text: Option<TextChange>,
}

impl Change {
    fn attribute(&mut self, id: Id, key: &str, value: String, at: &Stamp) {
        let attr = Attribute {
            at: at.clone(),
            value,
        };
        self.fields.push((
            format!("attr/{id}/{}/{}/{key}", at.actor, at.sequence()),
            serde_json::to_string(&attr).unwrap(),
        ));
    }
}

pub enum TextChange {
    Create(String),
    Splice {
        byte: usize,
        remove_bytes: usize,
        insert: String,
    },
}

pub trait Store: Sized {
    fn empty(actor: u8) -> Self;
    fn load(actor: u8, state: &[u8]) -> Self;
    fn field(&self, key: &str) -> Option<String>;
    fn fields(&self) -> Vec<(String, String)>;
    fn order(&self) -> Vec<Placement>;
    fn text(&self, id: Id) -> String;
    fn commit(&mut self, change: Change) -> Vec<u8>;
    fn receive(&mut self, update: &[u8]);
    fn save(&mut self) -> Vec<u8>;
}

pub struct Replica<S> {
    actor: u8,
    store: S,
    trial: Trial,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Trial {
    Comparison,
    Integration,
}

impl Trial {
    fn max_editor(self) -> u8 {
        match self {
            Self::Comparison => 3,
            Self::Integration => integration::MAX_EDITORS,
        }
    }
}

impl<S: Store> Replica<S> {
    pub fn peers() -> [Self; 3] {
        let mut origin = Self {
            actor: 0,
            store: S::empty(0),
            trial: Trial::Comparison,
        };
        let mut after = None;
        for b in seed_blocks() {
            origin.apply(&Op::Insert {
                id: b.id,
                after,
                text: b.text,
            });
            after = Some(b.id);
        }
        let state = origin.save();
        std::array::from_fn(|p| Self::load((p + 1) as u8, &state))
    }

    pub fn load(actor: u8, state: &[u8]) -> Self {
        assert!(actor < 4);
        Self {
            actor,
            store: S::load(actor, state),
            trial: Trial::Comparison,
        }
    }

    pub fn receive(&mut self, update: &[u8]) {
        self.store.receive(update)
    }
    pub fn save(&mut self) -> Vec<u8> {
        self.store.save()
    }
    pub fn canonical(&self) -> Vec<u8> {
        self.view().canonical()
    }

    pub fn apply(&mut self, op: &Op) -> Vec<u8> {
        let (change, _) = self.prepare(op);
        self.store.commit(change)
    }

    fn record_life(&self, change: &mut Change, id: Id, at: &Stamp, deleted: bool) {
        let life = serde_json::to_string(&Life {
            at: at.clone(),
            deleted,
        })
        .unwrap();
        change
            .fields
            .push((format!("life/{id}/{}", at.actor), life.clone()));
        if self.trial == Trial::Integration {
            change
                .fields
                .push((format!("event/{id}/{}/{}", at.actor, at.sequence()), life));
        }
    }

    fn mutation(&self, id: Id, deleted: bool) -> (Change, Stamp) {
        let actor = self.actor;
        // A peer can receive B's edit to an unrelated block before A's
        // original update. Carry everything B observed, including A's clock.
        let mut clock = vec![0_u32; 4.max(usize::from(actor) + 1)];
        for writer in 0..=self.trial.max_editor() {
            if let Some(v) = self.store.field(&format!("clock/{writer}")) {
                let observed: Vec<u32> = serde_json::from_str(&v).unwrap();
                clock.resize(clock.len().max(observed.len()), 0);
                for (known, remote) in clock.iter_mut().zip(observed) {
                    *known = (*known).max(remote);
                }
            }
        }
        clock[actor as usize] += 1;
        let at = Stamp { actor, clock };
        let mut change = Change {
            id,
            fields: vec![(
                format!("clock/{actor}"),
                serde_json::to_string(&at.clock).unwrap(),
            )],
            placement: None,
            text: None,
        };
        self.record_life(&mut change, id, &at, deleted);
        (change, at)
    }

    fn prepare(&self, op: &Op) -> (Change, Stamp) {
        let id = op.id();
        let (mut change, at) = self.mutation(id, matches!(op, Op::Delete { .. }));
        if let Op::Insert { after, .. } | Op::Move { after, .. } = op {
            assert_ne!(*after, Some(id), "a block cannot be its own anchor");
            let index = after.map_or(0, |anchor| positions(&self.store.order())[&anchor] + 1);
            change.placement = Some((index, Placement { id, at: at.clone() }));
        }
        if self.actor != 0 && self.trial == Trial::Integration && matches!(op, Op::Insert { .. }) {
            change.fields.push((
                format!("birth/{id}/{}/{}", at.actor, at.sequence()),
                String::new(),
            ));
        }
        match op {
            Op::Insert { text, .. } => change.text = Some(TextChange::Create(text.clone())),
            Op::SetAttr { key, value, .. } => {
                change.attribute(id, key, value.clone(), &at);
            }
            Op::Splice {
                at: offset,
                delete,
                text,
                ..
            } => {
                let current = self.store.text(id);
                let mut indices = current
                    .char_indices()
                    .map(|(i, _)| i)
                    .chain([current.len()]);
                let byte = indices.nth(*offset).expect("valid character offset");
                let end = if *delete == 0 {
                    byte
                } else {
                    indices.nth(delete - 1).expect("valid deletion")
                };
                change.text = Some(TextChange::Splice {
                    byte,
                    remove_bytes: end - byte,
                    insert: text.clone(),
                });
            }
            Op::Move { .. } | Op::Delete { .. } => {}
        }
        (change, at)
    }

    pub fn view(&self) -> View {
        let mut life = BTreeMap::<Id, Vec<Life>>::new();
        let mut view = View::default();
        for (key, value) in self.store.fields() {
            if let Some(archived) = key.strip_prefix("history/") {
                let (id, name) = archived.split_once('/').expect("archived register key");
                let versions: Vec<Attribute> = serde_json::from_str(&value).unwrap();
                view.attribute_history
                    .entry((id.parse().unwrap(), name.into()))
                    .or_default()
                    .extend(versions);
                continue;
            }
            let mut parts = key.splitn(5, '/');
            match parts.next() {
                Some("life") => {
                    let id = parts.next().unwrap().parse().unwrap();
                    life.entry(id)
                        .or_default()
                        .push(serde_json::from_str(&value).unwrap());
                }
                Some("attr") => {
                    let id = parts.next().unwrap().parse().unwrap();
                    let name = parts.nth(2).unwrap();
                    view.attribute_history
                        .entry((id, name.to_owned()))
                        .or_default()
                        .push(serde_json::from_str(&value).unwrap());
                }
                _ => {}
            }
        }
        let mut attrs = BTreeMap::<Id, BTreeMap<String, String>>::new();
        for ((id, key), versions) in &mut view.attribute_history {
            versions.sort_by_key(|v| (v.at.actor, v.at.sequence()));
            let current = frontier(versions, |v| &v.at);
            attrs
                .entry(*id)
                .or_default()
                .insert(key.clone(), current.last().unwrap().value.clone());
        }
        let order = self.store.order();
        let chosen = positions(&order);
        for (index, p) in order.iter().enumerate() {
            if chosen[&p.id] != index {
                continue;
            }
            let heads = frontier(&life[&p.id], |m| &m.at);
            if heads.iter().all(|m| m.deleted) {
                continue;
            }
            let recipients: Vec<_> = heads
                .iter()
                .filter(|m| m.deleted)
                .map(|m| m.at.actor)
                .collect();
            if !recipients.is_empty() {
                view.revived.insert(p.id, recipients);
            }
            view.blocks.push(BlockView {
                id: p.id,
                text: self.store.text(p.id),
                attrs: attrs.remove(&p.id).unwrap_or_default(),
            });
        }
        view
    }
}

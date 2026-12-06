use super::rich;
use crate::{BlockView, Change, Id, Life, Placement, Replica, Stamp, Store, TextChange, YrsStore};
use office_core::{
    Block, BlockKind, DocFile, DocHeader, Inline, KnownBlock, operations::block_text,
};
use std::collections::BTreeMap;
use unicode_normalization::UnicodeNormalization;

pub(super) const STRUCTURE: &str = "import/tree-v1";

/// A separate deterministic importer extends the original flat checkpoint.
/// Its native client 52 is reserved (the original importer is 1, editors 2..51).
/// An old session can independently install the same Yrs structs on every peer.
pub(super) fn overlay(doc: &DocFile) -> Vec<u8> {
    fn seed(blocks: &[Block], nested: bool, next: &mut usize, store: &mut YrsStore, stamp: &Stamp) {
        for b in blocks {
            let id = b.id().unwrap();
            let mut change = Change {
                id,
                fields: vec![],
                placement: None,
                text: None,
            };
            if nested {
                let life = Life {
                    at: stamp.clone(),
                    deleted: false,
                };
                change.fields.push((
                    format!("life/{id}/0"),
                    serde_json::to_string(&life).unwrap(),
                ));
                change.placement = Some((
                    *next,
                    Placement {
                        id,
                        at: stamp.clone(),
                    },
                ));
                change.text = Some(TextChange::Create(block_text(b)));
                *next += 1;
            }
            let runs = match b {
                Block::Known(b) => rich::seed(b),
                _ => vec![],
            };
            store.commit_texts(change, runs);
            seed(b.children(), true, next, store, stamp);
        }
    }
    let mut store = YrsStore::empty(super::MAX_EDITORS + 1);
    seed(
        &doc.blocks,
        false,
        &mut 0,
        &mut store,
        &Stamp {
            actor: 0,
            clock: vec![1, 0, 0, 0],
        },
    );
    store.commit(Change {
        id: doc.header.id,
        fields: vec![(STRUCTURE.into(), "1".into())],
        placement: None,
        text: None,
    });
    store.save()
}

#[derive(Clone)]
pub(super) struct Tree {
    pub header: DocHeader,
    nodes: BTreeMap<Id, (Option<Id>, Block)>,
}

impl Tree {
    pub fn from_doc(doc: DocFile) -> Self {
        fn index(
            blocks: Vec<Block>,
            parent: Option<Id>,
            nodes: &mut BTreeMap<Id, (Option<Id>, Block)>,
        ) {
            for mut b in blocks {
                let id = b.id().unwrap();
                if let Block::Known(k) = &mut b {
                    index(std::mem::take(&mut k.children), Some(id), nodes);
                }
                nodes.insert(id, (parent, b));
            }
        }
        let mut nodes = BTreeMap::new();
        index(doc.blocks, None, &mut nodes);
        Self {
            header: doc.header,
            nodes,
        }
    }
    pub fn parent(&self, id: Id) -> Option<Id> {
        self.nodes.get(&id).and_then(|(parent, _)| *parent)
    }
    pub fn original(&self, id: Id) -> Option<&Block> {
        self.nodes.get(&id).map(|(_, b)| b)
    }
    pub fn ancestors(&self, id: Id) -> impl Iterator<Item = Id> + '_ {
        std::iter::successors(self.parent(id), |&ancestor| self.parent(ancestor))
    }
    pub fn project(&self, replica: &Replica<YrsStore>) -> DocFile {
        let mut groups = BTreeMap::<Option<Id>, Vec<BlockView>>::new();
        for b in replica.view().blocks {
            groups.entry(self.parent(b.id)).or_default().push(b);
        }
        let blocks = self.children(None, &mut groups, &replica.store);
        DocFile {
            header: self.header.clone(),
            blocks,
            warnings: vec![],
            package: None,
        }
    }
    fn children(
        &self,
        parent: Option<Id>,
        groups: &mut BTreeMap<Option<Id>, Vec<BlockView>>,
        store: &YrsStore,
    ) -> Vec<Block> {
        groups
            .remove(&parent)
            .unwrap_or_default()
            .into_iter()
            .map(|BlockView { id, text, attrs }| {
                let original = self.original(id);
                let mut block = original
                    .cloned()
                    .unwrap_or_else(|| Block::Known(KnownBlock::new(id, BlockKind::Paragraph)));
                if let Block::Known(b) = &mut block {
                    if rich::rich(b) {
                        b.content = rich::content(b, store);
                    } else if original.is_none_or(|src| block_text(src) != text) {
                        b.content = vec![if text.is_empty() {
                            rich::empty_paragraph()
                        } else {
                            Inline::text(text.nfc().collect::<String>())
                        }];
                    }
                    b.attrs
                        .extend(attrs.into_iter().map(|(k, v)| (k, v.into())));
                    b.children = self.children(Some(id), groups, store);
                }
                block
            })
            .collect()
    }
}

use super::{
    Revival, invalid, load_with_ids, rich, text,
    tree::{self, Tree},
    write_file,
};
use crate::{Change, Op, Replica, Store, YrsStore};
use office_core::{
    Block, BlockKind, DocFile, Document, SaveMode, operations::block_text, save, snapshot::digest,
};
use std::{collections::BTreeSet, fs, io, path::Path};

const BASE: &str = "import/jmd";
const MAGIC: &[u8] = b"office-yrs/1\n";

pub(super) fn document(bytes: &[u8]) -> io::Result<DocFile> {
    match load_with_ids(bytes)? {
        Document::Doc(doc) => Ok(doc),
        _ => Err(invalid("expected a JMD document")),
    }
}

fn mutable_attr(key: &str) -> bool {
    !key.is_empty()
        && !matches!(
            key,
            "level" | "classes" | "anchor" | "x-office:id" | "x-office:attrs"
        )
}

pub struct JmdSession {
    pub(super) replica: Replica<YrsStore>,
    base: Tree,
}

impl JmdSession {
    /// Import once. Every participating editor joins from these same Yrs structs.
    pub fn import(bytes: &[u8]) -> io::Result<Vec<u8>> {
        let doc = document(bytes)?;
        let canonical =
            save(&Document::Doc(doc.clone()), SaveMode::SingleText).map_err(io::Error::other)?;
        let mut replica = Replica::importer();
        replica.store.commit(Change {
            id: doc.header.id,
            fields: vec![(
                BASE.into(),
                String::from_utf8(canonical).map_err(io::Error::other)?,
            )],
            placement: None,
            text: None,
        });
        let mut after = None;
        for b in &doc.blocks {
            let id = b.id().ok_or_else(|| invalid("block lacks an ID"))?;
            replica.apply(&Op::Insert {
                id,
                after,
                text: block_text(b),
            });
            if let Block::Known(b) = b
                && matches!(b.kind, BlockKind::Heading | BlockKind::Paragraph)
            {
                for (key, value) in &b.attrs {
                    if mutable_attr(key)
                        && let Some(text) = value.as_str()
                    {
                        replica.apply(&Op::SetAttr {
                            id,
                            key: key.clone(),
                            value: text.into(),
                        });
                    }
                }
            }
            after = Some(id);
        }
        let base = replica.store.field(BASE).unwrap();
        replica
            .store
            .apply_bytes(&tree::overlay(&document(base.as_bytes())?))?;
        Ok(replica.save())
    }

    /// Raw Yrs session for the earlier fixed-slot trials. Use
    /// [super::room::Room] to enroll writers and exchange fenced packets.
    pub fn join(actor: u8, state: &[u8]) -> io::Result<Self> {
        let mut replica = Replica::join(actor, state)?;
        let baseline = replica
            .store
            .field(BASE)
            .ok_or_else(|| invalid("missing imported JMD"))?;
        let doc = document(baseline.as_bytes())?;
        if replica.store.field(tree::STRUCTURE).is_none() {
            replica.store.apply_bytes(&tree::overlay(&doc))?;
        }
        Ok(Self {
            base: Tree::from_doc(doc),
            replica,
        })
    }

    pub fn actor(&self) -> u8 {
        self.replica.actor
    }

    pub fn edit(&mut self, op: &Op) -> io::Result<Vec<u8>> {
        let id = op.id();
        let parent = self.base.parent(id);
        let ancestors: Vec<_> = self.base.ancestors(id).collect();
        let original = self.base.original(id);
        if let Op::Insert { .. } = op {
            if self.base.header.id == id
                || original.is_some()
                || self.replica.store.order().iter().any(|p| p.id == id)
            {
                return Err(invalid("insert requires a fresh document-wide block ID"));
            }
        } else if !self.replica.visible(id) || ancestors.iter().any(|&p| !self.replica.visible(p)) {
            return Err(invalid("target or its parent is not visible"));
        }
        if let Op::Insert {
            after: Some(anchor),
            ..
        }
        | Op::Move {
            after: Some(anchor),
            ..
        } = op
            && (*anchor == id
                || self.base.parent(*anchor) != parent
                || !self.replica.visible(*anchor))
        {
            return Err(invalid("placement requires a visible sibling anchor"));
        }
        let in_table = ancestors.iter().any(|&p| {
            matches!(self.base.original(p),
            Some(Block::Known(b)) if b.kind == BlockKind::Table)
        });
        if in_table || (parent.is_some() && matches!(op, Op::Delete { .. })) {
            return Err(invalid(
                "nested deletion and editing Markdown table structure are outside this trial",
            ));
        }
        let mut runs = Vec::new();
        let decorated = matches!(original, Some(Block::Known(b)) if rich::rich(b));
        let (mut change, at) = match op {
            Op::Splice {
                at,
                delete,
                text: input,
                ..
            } => {
                if original.is_some_and(|b| !matches!(b, Block::Known(b) if rich::editable_kind(b)))
                {
                    return Err(invalid("text editing requires a heading or paragraph"));
                }
                if let Some(Block::Known(b)) = original
                    && decorated
                {
                    runs = rich::splice(b, &self.replica.store, *at, *delete, input)?;
                    self.replica.mutation(id, false)
                } else {
                    self.replica.prepare(&text::splice(
                        id,
                        &self.replica.store.text(id),
                        *at,
                        *delete,
                        input,
                    )?)
                }
            }
            Op::Insert {
                after, text: value, ..
            } => self.replica.prepare(&Op::Insert {
                id,
                after: *after,
                text: text::normalized(value)?,
            }),
            Op::SetAttr { key, value, .. } => {
                let key = text::normalized(key)?;
                if !mutable_attr(&key)
                    || original.is_some_and(|b| {
                        !matches!(b, Block::Known(b)
                    if rich::editable_kind(b) && b.attrs.get(&key).is_none_or(|v| v.is_string()))
                    })
                {
                    return Err(invalid(
                        "attribute is structural or belongs to an opaque block",
                    ));
                }
                self.replica.prepare(&Op::SetAttr {
                    id,
                    key,
                    value: text::normalized(value)?,
                })
            }
            Op::Move { .. } | Op::Delete { .. } => self.replica.prepare(op),
        };
        for ancestor in ancestors {
            self.replica.record_life(&mut change, ancestor, &at, false);
        }
        if parent.is_some() || decorated {
            // Try the exact update on a private replica. CommonMark can otherwise
            // reinterpret delimiter whitespace or a new sibling arrangement.
            let mut probe = Self {
                base: self.base.clone(),
                replica: Replica::join(self.actor(), &self.state())?,
            };
            let frame = probe.replica.store.commit_texts(change, runs);
            probe.snapshot()?;
            self.receive(&frame)?;
            Ok(frame)
        } else {
            Ok(self.replica.store.commit(change))
        }
    }

    pub fn receive(&mut self, frame: &[u8]) -> io::Result<()> {
        self.replica.store.apply_bytes(frame)
    }
    pub fn state_vector(&self) -> Vec<u8> {
        self.replica.store.state_vector()
    }
    pub fn diff(&self, remote: &[u8]) -> io::Result<Vec<u8>> {
        self.replica.store.diff(remote)
    }
    pub fn state(&mut self) -> Vec<u8> {
        self.replica.save()
    }
    pub fn notifications(&self) -> BTreeSet<Revival> {
        self.replica.notifications()
    }

    pub fn snapshot(&self) -> io::Result<Vec<u8>> {
        self.replica.check_births()?;
        let mut intended = self.base.project(&self.replica);
        let bytes = save(&Document::Doc(intended.clone()), SaveMode::SingleText)
            .map_err(io::Error::other)?;
        let mut parsed = document(&bytes)?;
        if save(&Document::Doc(parsed.clone()), SaveMode::SingleText).map_err(io::Error::other)?
            != bytes
        {
            return Err(invalid("saved JMD is not stable on reserialization"));
        }
        // Markdown escapes can split an otherwise identical text run into
        // several parser events. Compare all marks, text and semantic atoms.
        rich::coalesce_blocks(&mut parsed.blocks);
        rich::coalesce_blocks(&mut intended.blocks);
        if parsed != intended {
            return Err(invalid(
                "JMD cannot represent these inline marks or block boundaries losslessly",
            ));
        }
        Ok(bytes)
    }

    pub fn save_jmd(&self, path: &Path) -> io::Result<()> {
        write_file(path, &self.snapshot()?)
    }

    /// One atomic file stores the stable local actor and the complete native state,
    /// including unapplied updates and the immutable evidence for the inbox.
    pub fn checkpoint(&mut self, path: &Path) -> io::Result<()> {
        let mut payload = vec![self.actor()];
        payload.extend(self.state());
        let mut bytes = MAGIC.to_vec();
        bytes.extend(digest(&payload).bytes());
        bytes.extend(payload);
        write_file(path, &bytes)
    }

    pub fn resume(path: &Path) -> io::Result<Self> {
        let file = fs::read(path)?;
        let (hash, payload) = file
            .strip_prefix(MAGIC)
            .and_then(|f| f.split_at_checked(64))
            .ok_or_else(|| invalid("invalid checkpoint header"))?;
        if hash != digest(payload).as_bytes() {
            return Err(invalid("checkpoint checksum mismatch"));
        }
        let (&actor, state) = payload
            .split_first()
            .ok_or_else(|| invalid("missing actor"))?;
        Self::join(actor, state)
    }
}

use super::{Revival, invalid, text, write_file};
use crate::{BlockView, Change, Id, Op, Replica, Store, YrsStore};
use office_core::{
    Block, BlockKind, DocFile, Document, Inline, InlineKind, InlineValue, KnownBlock, SaveMode,
    load, operations::block_text, save, snapshot::digest,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs, io,
    path::Path,
};

const BASE: &str = "import/jmd";
const MAGIC: &[u8] = b"office-yrs/1\n";

pub(super) fn document(bytes: &[u8]) -> io::Result<DocFile> {
    match load(bytes).map_err(io::Error::other)? {
        Document::Doc(doc) => Ok(doc),
        _ => Err(invalid("expected a JMD document")),
    }
}

fn plain(block: &KnownBlock) -> bool {
    matches!(block.kind, BlockKind::Heading | BlockKind::Paragraph)
        && block.content.iter().all(|i| {
            i.extra.is_empty()
                && match &i.kind {
                    InlineKind::Known(InlineValue::Text { marks, .. }) => marks.is_empty(),
                    InlineKind::Known(InlineValue::Link { href, content }) => {
                        href.is_empty() && content.is_empty()
                    }
                    _ => false,
                }
        })
}

fn mutable_attr(key: &str) -> bool {
    !key.is_empty()
        && !matches!(
            key,
            "level" | "classes" | "anchor" | "x-office:id" | "x-office:attrs"
        )
}

pub struct JmdSession {
    replica: Replica<YrsStore>,
    base: DocFile,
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
        Ok(replica.save())
    }

    pub fn join(actor: u8, state: &[u8]) -> io::Result<Self> {
        let replica = Replica::join(actor, state)?;
        let baseline = replica
            .store
            .field(BASE)
            .ok_or_else(|| invalid("missing imported JMD"))?;
        Ok(Self {
            base: document(baseline.as_bytes())?,
            replica,
        })
    }

    pub fn actor(&self) -> u8 {
        self.replica.actor
    }

    pub fn edit(&mut self, op: &Op) -> io::Result<Vec<u8>> {
        let id = op.id();
        if let Op::Insert { .. } = op {
            fn contains(blocks: &[Block], id: Id) -> bool {
                blocks
                    .iter()
                    .any(|b| b.id() == Some(id) || contains(b.children(), id))
            }
            if self.base.header.id == id
                || contains(&self.base.blocks, id)
                || self.replica.store.order().iter().any(|p| p.id == id)
            {
                return Err(invalid("insert requires a fresh block ID"));
            }
        } else if !self.replica.visible(id) {
            return Err(invalid("target is not a visible top-level block"));
        }
        if let Op::Insert {
            after: Some(anchor),
            ..
        }
        | Op::Move {
            after: Some(anchor),
            ..
        } = op
            && (*anchor == id || !self.replica.visible(*anchor))
        {
            return Err(invalid("invalid placement anchor"));
        }
        let original = self.base.blocks.iter().find(|b| b.id() == Some(id));
        match op {
            Op::Splice {
                at,
                delete,
                text: insert,
                ..
            } => {
                if original.is_some_and(|b| !matches!(b, Block::Known(b) if plain(b))) {
                    return Err(invalid(
                        "text editing requires a plain heading or paragraph",
                    ));
                }
                let edit = text::splice(id, &self.replica.store.text(id), *at, *delete, insert)?;
                return Ok(self.replica.apply(&edit));
            }
            Op::Insert {
                after, text: value, ..
            } => {
                let edit = Op::Insert {
                    id,
                    after: *after,
                    text: text::normalized(value)?,
                };
                return Ok(self.replica.apply(&edit));
            }
            Op::SetAttr { key, value, .. } => {
                let key = text::normalized(key)?;
                if !mutable_attr(&key)
                    || original.is_some_and(|b| {
                        !matches!(b, Block::Known(b)
                    if matches!(b.kind, BlockKind::Heading | BlockKind::Paragraph)
                       && b.attrs.get(&key).is_none_or(|v| v.is_string()))
                    })
                {
                    return Err(invalid(
                        "attribute is structural or belongs to an opaque block",
                    ));
                }
                let edit = Op::SetAttr {
                    id,
                    key,
                    value: text::normalized(value)?,
                };
                return Ok(self.replica.apply(&edit));
            }
            _ => {}
        }
        Ok(self.replica.apply(op))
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

    fn project(&self) -> DocFile {
        let original: BTreeMap<_, _> = self
            .base
            .blocks
            .iter()
            .map(|b| (b.id().unwrap(), b))
            .collect();
        let blocks = self
            .replica
            .view()
            .blocks
            .into_iter()
            .map(|BlockView { id, text, attrs }| {
                let mut block = original.get(&id).map_or_else(
                    || Block::Known(KnownBlock::new(id, BlockKind::Paragraph)),
                    |b| (*b).clone(),
                );
                if let Block::Known(b) = &mut block {
                    if original.get(&id).is_none_or(|src| block_text(src) != text) {
                        b.content = vec![if text.is_empty() {
                            Inline::new(InlineValue::Link {
                                href: String::new(),
                                content: vec![],
                            })
                        } else {
                            Inline::text(text)
                        }];
                    }
                    b.attrs
                        .extend(attrs.into_iter().map(|(k, v)| (k, v.into())));
                }
                block
            })
            .collect();
        DocFile {
            header: self.base.header.clone(),
            blocks,
            warnings: vec![],
        }
    }

    pub fn snapshot(&self) -> io::Result<Vec<u8>> {
        save(&Document::Doc(self.project()), SaveMode::SingleText).map_err(io::Error::other)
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

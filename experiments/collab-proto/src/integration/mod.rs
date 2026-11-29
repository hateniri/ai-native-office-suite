//! Yrs-only integration trial. Actor 0 imports the document once, then each
//! editor uses their own stable slot in updates and on disk.
mod cells;
mod columns;
mod jmd;
pub mod measure;
mod rich;
pub mod room;
mod text;
mod tree;

pub use cells::{CellState, SheetTrial};
pub use jmd::JmdSession;

use crate::{Id, Life, Replica, Store, Trial, YrsStore};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::File,
    io::{self, Write},
    path::Path,
};

pub const MAX_EDITORS: u8 = 50;

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

fn load_with_ids(bytes: &[u8]) -> io::Result<office_core::Document> {
    let doc = office_core::load(bytes).map_err(io::Error::other)?;
    if let Some(issue) = office_core::validate(&doc)
        .into_iter()
        .find(|i| matches!(i.code, "duplicate_id" | "invalid_id"))
    {
        return Err(invalid(format!("{} at {}", issue.code, issue.location)));
    }
    Ok(doc)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Revival {
    pub recipient: u8,
    pub block: Id,
    pub delete_sequence: u32,
}

impl Replica<YrsStore> {
    fn check_births(&self) -> io::Result<()> {
        let mut ids = BTreeSet::new();
        for (key, _) in self.store.fields() {
            if let Some(birth) = key.strip_prefix("birth/")
                && !ids.insert(birth.split('/').next().unwrap().to_owned())
            {
                return Err(invalid("two offline insertions used the same ULID"));
            }
        }
        Ok(())
    }
    fn importer() -> Self {
        Self {
            actor: 0,
            trial: Trial::Integration,
            store: YrsStore::empty(0),
        }
    }

    fn join(actor: u8, state: &[u8]) -> io::Result<Self> {
        if !(1..=MAX_EDITORS).contains(&actor) {
            return Err(invalid("editor ID must be between 1 and 50"));
        }
        let mut store = YrsStore::empty(actor);
        store.apply_bytes(state)?;
        Ok(Self {
            actor,
            trial: Trial::Integration,
            store,
        })
    }

    fn visible(&self, id: Id) -> bool {
        let events: Vec<Life> = (0..=self.trial.max_editor())
            .filter_map(|a| self.store.field(&format!("life/{id}/{a}")))
            .map(|s| serde_json::from_str(&s).expect("stored life event"))
            .collect();
        crate::frontier(&events, |e| &e.at)
            .iter()
            .any(|e| !e.deleted)
    }

    /// Reconstruct the inbox from immutable events so a late frame, a later
    /// re-delete, or restarting before the first view does not erase a notice.
    fn notifications(&self) -> BTreeSet<Revival> {
        let mut by_block = BTreeMap::<Id, Vec<Life>>::new();
        let mut inbox = BTreeSet::new();
        for (key, value) in self.store.fields() {
            if let Some(event) = key.strip_prefix("event/") {
                let id = event.split('/').next().unwrap().parse().unwrap();
                by_block
                    .entry(id)
                    .or_default()
                    .push(serde_json::from_str(&value).unwrap());
            } else if key.starts_with("notice/") {
                inbox.insert(serde_json::from_str(&value).expect("compacted revival"));
            }
        }
        for (block, events) in by_block {
            for delete in events.iter().filter(|e| e.deleted) {
                if events.iter().any(|edit| {
                    !edit.deleted && !delete.at.follows(&edit.at) && !edit.at.follows(&delete.at)
                }) {
                    inbox.insert(Revival {
                        recipient: delete.at.actor,
                        block,
                        delete_sequence: delete.at.sequence(),
                    });
                }
            }
        }
        inbox
    }
}

fn write_file(path: &Path, bytes: &[u8]) -> io::Result<()> {
    replace_file(path, bytes, || {})
}

fn replace_file(path: &Path, bytes: &[u8], published: impl FnOnce()) -> io::Result<()> {
    let dir = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let directory = File::open(dir)?;
    let mut temp = tempfile::NamedTempFile::new_in(dir)?;
    temp.write_all(bytes)?;
    temp.as_file().sync_all()?;
    temp.persist(path)?;
    published();
    directory.sync_all().map_err(|e| {
        io::Error::new(
            e.kind(),
            format!("replacement published; directory sync failed: {e}"),
        )
    })
}

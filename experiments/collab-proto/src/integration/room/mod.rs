//! A closed, centrally enrolled group of independent, offline-capable editors.
//! Only fenced packets cross this boundary; the underlying Yrs sessions stay private.
mod barrier;
pub mod delivery;
pub mod injection;
mod retention;
mod sync;
mod wire;
pub use barrier::{Activity, Metrics};
pub use retention::lock as lock_checkpoint;
pub use retention::{GenerationSizes, RecoveredGeneration};

use super::{JmdSession, MAX_EDITORS, Revival, SheetTrial, invalid};
use crate::{Attribute, Change, Id, Op, Replica, Store, YrsStore};
use office_core::{Column, snapshot::digest};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    io,
    path::Path,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Device {
    pub principal: Id,
    pub installation: Id,
}

impl Device {
    /// Persist this installation ID separately from session backups.
    pub fn new(principal: Id) -> io::Result<Self> {
        Ok(Self {
            principal,
            installation: fresh()?,
        })
    }
}

fn fresh() -> io::Result<Id> {
    Id::generate().map_err(io::Error::other)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Grant {
    pub slot: u8,
    pub device: Device,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum Format {
    Jmd,
    Sheet,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Room {
    id: Id,
    epoch: Id,
    format: Format,
    grants: BTreeMap<u8, Device>,
    active: BTreeSet<u8>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    retired_deliveries: BTreeMap<u8, BTreeSet<Revival>>,
}

impl Room {
    pub fn jmd(source: &[u8], devices: &[Device]) -> io::Result<(Self, Vec<Peer>)> {
        Self::open(Format::Jmd, devices, JmdSession::import(source)?)
    }

    pub fn jsheet(source: &[u8], table: Id, devices: &[Device]) -> io::Result<(Self, Vec<Peer>)> {
        Self::open(Format::Sheet, devices, SheetTrial::import(source, table)?)
    }

    fn open(format: Format, devices: &[Device], native: Vec<u8>) -> io::Result<(Self, Vec<Peer>)> {
        if devices.is_empty() {
            return Err(invalid("a room requires at least one device"));
        }
        let mut room = Self {
            id: fresh()?,
            epoch: fresh()?,
            format,
            grants: BTreeMap::new(),
            active: BTreeSet::new(),
            retired_deliveries: BTreeMap::new(),
        };
        for device in devices {
            room.allocate(*device)?;
        }
        let peers = room
            .active
            .iter()
            .map(|&slot| Peer::join(&room, slot, &native))
            .collect::<io::Result<_>>()?;
        Ok((room, peers))
    }

    fn allocate(&mut self, device: Device) -> io::Result<Grant> {
        if self
            .active
            .iter()
            .any(|s| self.grants[s].installation == device.installation)
        {
            return Err(invalid("installation already has an active writer"));
        }
        if self.grants.len() >= usize::from(MAX_EDITORS) {
            return Err(invalid(
                "writer slots exhausted; historical slots cannot be recycled",
            ));
        }
        let slot = self.grants.len() as u8 + 1;
        self.grants.insert(slot, device);
        self.active.insert(slot);
        Ok(Grant { slot, device })
    }

    pub fn assignment(&self, slot: u8) -> Option<Grant> {
        self.grants.get(&slot).map(|&device| Grant { slot, device })
    }

    fn verify(&self, context: Context) -> io::Result<()> {
        if self.id != context.room {
            return Err(invalid("packet belongs to a different room"));
        }
        if self.assignment(context.writer.slot) != Some(context.writer) {
            return Err(invalid(
                "actor slot belongs to another installation or principal",
            ));
        }
        if self.epoch != context.epoch || !self.active.contains(&context.writer.slot) {
            return Err(invalid("retired writer or obsolete room epoch"));
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Context {
    room: Id,
    epoch: Id,
    writer: Grant,
}

enum Document {
    Jmd(Box<JmdSession>),
    Sheet(Box<SheetTrial>),
}

impl Document {
    fn replica(&self) -> &Replica<YrsStore> {
        match self {
            Self::Jmd(s) => &s.replica,
            Self::Sheet(s) => &s.replica,
        }
    }
    fn replica_mut(&mut self) -> &mut Replica<YrsStore> {
        match self {
            Self::Jmd(s) => &mut s.replica,
            Self::Sheet(s) => &mut s.replica,
        }
    }
}

pub enum SheetEdit {
    Cell {
        row: Id,
        column: Id,
        value: Value,
    },
    Formula {
        column: Id,
        expression: String,
    },
    LayoutFormula {
        sheet: Id,
        address: String,
        expression: String,
    },
    DeleteRow(Id),
    AddColumn {
        column: Column,
        after: Option<Id>,
    },
    MoveColumn {
        column: Id,
        after: Option<Id>,
    },
    DeleteColumn(Id),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Notice {
    pub id: Revival,
    pub principal: Id,
    pub read: bool,
}

/// One device's Yrs document, per-writer revision proofs and durable local inbox.
pub struct Peer {
    room: Room,
    writer: Grant,
    doc: Document,
    chains: BTreeMap<u8, Vec<String>>,
    delivered: BTreeSet<Revival>,
}

impl Peer {
    fn join(room: &Room, slot: u8, native: &[u8]) -> io::Result<Self> {
        let writer = room
            .assignment(slot)
            .ok_or_else(|| invalid("unknown slot"))?;
        let doc = match room.format {
            Format::Jmd => Document::Jmd(Box::new(JmdSession::join(slot, native)?)),
            Format::Sheet => Document::Sheet(Box::new(SheetTrial::join(slot, native)?)),
        };
        Ok(Self {
            room: room.clone(),
            writer,
            doc,
            chains: BTreeMap::new(),
            delivered: BTreeSet::new(),
        })
    }

    pub fn writer(&self) -> Grant {
        self.writer
    }
    fn context(&self) -> Context {
        Context {
            room: self.room.id,
            epoch: self.room.epoch,
            writer: self.writer,
        }
    }
    fn record(&mut self, frame: &[u8]) {
        let chain = self.chains.entry(self.writer.slot).or_default();
        let mut bytes = Vec::with_capacity(64 + frame.len());
        if let Some(parent) = chain.last() {
            bytes.extend(parent.as_bytes());
        }
        bytes.extend(frame);
        chain.push(digest(&bytes));
    }

    pub fn edit_jmd(&mut self, op: &Op) -> io::Result<()> {
        let Document::Jmd(session) = &mut self.doc else {
            return Err(invalid("expected JMD"));
        };
        let update = session.edit(op)?;
        self.record(&update);
        Ok(())
    }

    pub fn edit_sheet(&mut self, op: SheetEdit) -> io::Result<()> {
        let Document::Sheet(s) = &mut self.doc else {
            return Err(invalid("expected JSheet"));
        };
        let update = match op {
            SheetEdit::Cell { row, column, value } => s.set(row, column, value),
            SheetEdit::Formula { column, expression } => s.set_formula(column, &expression),
            SheetEdit::LayoutFormula {
                sheet,
                address,
                expression,
            } => s.set_layout_formula(sheet, &address, &expression),
            SheetEdit::DeleteRow(id) => s.delete_row(id),
            SheetEdit::AddColumn { column, after } => s.add_column(column, after),
            SheetEdit::MoveColumn { column, after } => s.move_column(column, after),
            SheetEdit::DeleteColumn(id) => s.delete_column(id),
        }?;
        self.record(&update);
        Ok(())
    }

    pub fn snapshot(&self) -> io::Result<Vec<u8>> {
        match &self.doc {
            Document::Jmd(s) => s.snapshot(),
            Document::Sheet(s) => s.snapshot(),
        }
    }
    pub fn save(&self, path: &Path) -> io::Result<()> {
        super::write_file(path, &self.snapshot()?)
    }
    pub fn versions(&self, id: Id, key: &str) -> Vec<Attribute> {
        self.doc
            .replica()
            .view()
            .attribute_history
            .remove(&(id, key.to_owned()))
            .unwrap_or_default()
    }

    fn notice(&self, id: Revival) -> Notice {
        Notice {
            id,
            principal: self.writer.device.principal,
            read: self
                .doc
                .replica()
                .store
                .field(&notice_key("read", id))
                .is_some(),
        }
    }

    /// Dispatch only newly available notices to this installation. A late
    /// revival is inserted in deterministic deletion order in the durable inbox.
    pub fn dispatch(&mut self) -> Vec<Notice> {
        let mut new = Vec::new();
        for id in self.doc.replica().notifications() {
            if self
                .room
                .grants
                .get(&id.recipient)
                .is_some_and(|d| d.principal == self.writer.device.principal)
                && self.delivered.insert(id)
            {
                new.push(self.notice(id));
            }
        }
        sort_inbox(&mut new);
        new
    }

    pub fn inbox(&self) -> Vec<Notice> {
        let mut entries: Vec<_> = self.delivered.iter().map(|&id| self.notice(id)).collect();
        sort_inbox(&mut entries);
        entries
    }

    pub fn mark_read(&mut self, id: Revival) -> io::Result<()> {
        if !self.delivered.contains(&id) {
            return Err(invalid(
                "notice has not been delivered to this principal and device",
            ));
        }
        if !self.notice(id).read {
            let frame = self.doc.replica_mut().store.commit(Change {
                id: id.block,
                fields: vec![(notice_key("read", id), "1".into())],
                placement: None,
                text: None,
            });
            self.record(&frame);
        }
        Ok(())
    }
}

fn sort_inbox(entries: &mut [Notice]) {
    entries.sort_by_key(|n| (n.id.delete_sequence, n.id.recipient, n.id.block));
}

fn notice_key(prefix: &str, id: Revival) -> String {
    format!(
        "{prefix}/{}/{}/{}",
        id.recipient, id.delete_sequence, id.block
    )
}

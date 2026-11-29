use super::*;
use serde::de::DeserializeOwned;
use std::fs;

const MAGIC: &[u8] = b"office-room/1\n";

pub(super) fn kind(bytes: &[u8]) -> Option<u8> {
    bytes.strip_prefix(MAGIC)?.first().copied()
}

// Keep the Yrs v1 update binary. Only the short header is JSON. The checksum
// catches torn files or damaged packets; it is not a credential.
pub(super) fn pack<T: Serialize>(kind: u8, header: &T, native: &[u8]) -> io::Result<Vec<u8>> {
    let header = serde_json::to_vec(header).map_err(io::Error::other)?;
    let size = u32::try_from(header.len()).map_err(io::Error::other)?;
    let mut bytes = Vec::with_capacity(MAGIC.len() + 5 + header.len() + native.len() + 64);
    bytes.extend(MAGIC);
    bytes.push(kind);
    bytes.extend(size.to_be_bytes());
    bytes.extend(header);
    bytes.extend(native);
    bytes.extend(digest(&bytes).bytes());
    Ok(bytes)
}

pub(super) fn unpack<T: DeserializeOwned>(kind: u8, bytes: &[u8]) -> io::Result<(T, &[u8])> {
    let end = bytes
        .len()
        .checked_sub(64)
        .ok_or_else(|| invalid("short room record"))?;
    let (record, checksum) = bytes.split_at(end);
    if checksum != digest(record).as_bytes() {
        return Err(invalid("room record checksum mismatch"));
    }
    let data = record
        .strip_prefix(MAGIC)
        .and_then(|s| s.strip_prefix(&[kind]))
        .ok_or_else(|| invalid("incorrect record kind or format version"))?;
    let (size, data) = data
        .split_at_checked(4)
        .ok_or_else(|| invalid("missing header size"))?;
    let (header, native) = data
        .split_at_checked(u32::from_be_bytes(size.try_into().unwrap()) as usize)
        .ok_or_else(|| invalid("truncated room header"))?;
    Ok((
        serde_json::from_slice(header).map_err(io::Error::other)?,
        native,
    ))
}

#[derive(Serialize, Deserialize)]
struct Checkpoint {
    context: Context,
    chains: BTreeMap<u8, Vec<String>>,
    delivered: BTreeSet<Revival>,
}

#[derive(Serialize, Deserialize)]
pub(super) struct Group {
    pub room: Room,
    pub delivered: BTreeMap<u8, BTreeSet<Revival>>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub chains: BTreeMap<u8, Vec<String>>,
}

impl Peer {
    pub fn checkpoint_bytes(&mut self) -> io::Result<Vec<u8>> {
        let meta = Checkpoint {
            context: self.context(),
            chains: self.chains.clone(),
            delivered: self.delivered.clone(),
        };
        pack(b'P', &meta, &self.doc.replica_mut().save())
    }

    pub fn checkpoint(&mut self, path: &Path) -> io::Result<()> {
        super::super::write_file(path, &self.checkpoint_bytes()?)
    }

    pub(super) fn restore_inbox(&mut self, delivered: BTreeSet<Revival>) -> io::Result<()> {
        let notices = self.doc.replica().notifications();
        if delivered.iter().any(|id| {
            !notices.contains(id)
                || self
                    .room
                    .grants
                    .get(&id.recipient)
                    .is_none_or(|d| d.principal != self.writer.device.principal)
        }) {
            return Err(invalid(
                "inbox contains unknown notices or another principal's delivery",
            ));
        }
        self.delivered = delivered;
        Ok(())
    }
}

impl Room {
    pub fn checkpoint(&self, path: &Path) -> io::Result<()> {
        super::super::write_file(path, &pack(b'R', self, &[])?)
    }
    pub fn restore(path: &Path) -> io::Result<Self> {
        let bytes = fs::read(path)?;
        let (room, raw) = unpack::<Room>(b'R', &bytes)?;
        if !raw.is_empty() {
            return Err(invalid("unexpected roster payload"));
        }
        room.validate()?;
        Ok(room)
    }

    fn validate(&self) -> io::Result<()> {
        let n = self.grants.len();
        let mut installations = BTreeSet::new();
        if n > usize::from(MAX_EDITORS)
            || self.active.is_empty()
            || !self.grants.keys().copied().eq(1..=n as u8)
            || self.active.iter().any(|s| {
                self.grants
                    .get(s)
                    .is_none_or(|d| !installations.insert(d.installation))
            })
        {
            return Err(invalid("inconsistent room roster"));
        }
        for (slot, inbox) in &self.retired_deliveries {
            let device = self
                .grants
                .get(slot)
                .ok_or_else(|| invalid("unknown retired installation"))?;
            if self.active.contains(slot)
                || inbox.iter().any(|n| {
                    self.grants
                        .get(&n.recipient)
                        .is_none_or(|recipient| recipient.principal != device.principal)
                })
            {
                return Err(invalid("retired inbox belongs to another principal"));
            }
        }
        Ok(())
    }

    pub fn resume(&self, device: Device, path: &Path) -> io::Result<Peer> {
        self.resume_bytes(device, &fs::read(path)?)
    }

    pub(super) fn resume_bytes(&self, device: Device, bytes: &[u8]) -> io::Result<Peer> {
        let (meta, native) = unpack::<Checkpoint>(b'P', bytes)?;
        self.verify(meta.context)?;
        if meta.context.writer.device != device {
            return Err(invalid(
                "checkpoint belongs to a different installation or principal",
            ));
        }
        if meta
            .chains
            .iter()
            .any(|(s, v)| !self.active.contains(s) || v.is_empty())
        {
            return Err(invalid("unexpected writer in revision chain"));
        }
        let mut peer = Peer::join(self, meta.context.writer.slot, native)?;
        peer.chains = meta.chains;
        peer.restore_inbox(meta.delivered)?;
        Ok(peer)
    }

    /// Recover every member of a completed epoch transition from one atomic
    /// replacement. Current same-epoch device checkpoints can then catch up.
    pub fn restore_group(path: &Path) -> io::Result<(Self, Vec<Peer>)> {
        let bytes = fs::read(path)?;
        Self::decode_group(super::retention::current(&bytes)?)
    }

    pub(super) fn decode_group(bytes: &[u8]) -> io::Result<(Self, Vec<Peer>)> {
        let (
            Group {
                room,
                mut delivered,
                chains,
            },
            native,
        ) = unpack(b'G', bytes)?;
        room.validate()?;
        if !delivered.keys().eq(room.active.iter())
            || chains
                .iter()
                .any(|(s, v)| !room.active.contains(s) || v.is_empty())
        {
            return Err(invalid("incomplete room checkpoint"));
        }
        let mut peers = Vec::new();
        for &slot in &room.active {
            let mut peer = Peer::join(&room, slot, native)?;
            peer.chains.clone_from(&chains);
            peer.restore_inbox(delivered.remove(&slot).unwrap())?;
            peers.push(peer);
        }
        Ok((room, peers))
    }
}

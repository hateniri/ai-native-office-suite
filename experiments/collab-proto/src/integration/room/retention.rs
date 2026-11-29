use super::{wire, *};
use std::fs::{self, File};

// The archive contains two plain group records plus the previous canonical
// file. Never put a bundle inside a bundle when rotating the one history slot.
#[derive(Serialize, Deserialize)]
struct Lengths {
    current: usize,
    previous: usize,
}

struct Parts<'a> {
    current: &'a [u8],
    previous: &'a [u8],
    canonical: &'a [u8],
}

fn parts(bytes: &[u8]) -> io::Result<Parts<'_>> {
    let (len, payload) = wire::unpack::<Lengths>(b'H', bytes)?;
    let (current, tail) = payload
        .split_at_checked(len.current)
        .ok_or_else(|| invalid("incomplete current generation"))?;
    let (previous, canonical) = tail
        .split_at_checked(len.previous)
        .ok_or_else(|| invalid("incomplete previous generation"))?;
    Ok(Parts {
        current,
        previous,
        canonical,
    })
}

pub(super) fn current(bytes: &[u8]) -> io::Result<&[u8]> {
    if wire::kind(bytes) == Some(b'H') {
        Ok(parts(bytes)?.current)
    } else {
        Ok(bytes) // A batch 16 group is still a valid current checkpoint.
    }
}

pub(super) fn bundle(current: &[u8], previous: &[u8], canonical: &[u8]) -> io::Result<Vec<u8>> {
    let lengths = Lengths {
        current: current.len(),
        previous: previous.len(),
    };
    wire::pack(b'H', &lengths, &[current, previous, canonical].concat())
}

/// Lock a stable sibling inode. The actual checkpoint is replaced by rename.
pub fn lock(path: &Path) -> io::Result<File> {
    let mut name = path.as_os_str().to_owned();
    name.push(".lock");
    let file = File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(name)?;
    file.try_lock().map_err(io::Error::from)?;
    Ok(file)
}

pub(super) fn previous_at(
    path: &Path,
    expected: &Room,
    carry: bool,
) -> io::Result<Option<(Vec<u8>, Vec<u8>)>> {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    let old = match wire::kind(&bytes) {
        Some(b'H') => Some(parts(&bytes)?),
        Some(b'G') => None,
        Some(_) => return Err(invalid("expected a generation checkpoint")),
        None if bytes.is_empty() => return Ok(None),
        None => {
            return Err(invalid(
                "unrecognized generation file; preserve it for recovery",
            ));
        }
    };
    let bytes = old.as_ref().map(|p| p.current).unwrap_or(&bytes);
    let (group, _) = wire::unpack::<wire::Group>(b'G', bytes)?;
    if group.room != *expected {
        return Err(invalid(
            "generation file belongs to a different or superseded room epoch",
        ));
    }
    Ok(old
        .filter(|_| carry)
        .map(|p| (p.previous.to_vec(), p.canonical.to_vec())))
}

pub struct RecoveredGeneration {
    pub room: Room,
    pub peers: Vec<Peer>,
    pub canonical: Vec<u8>,
}

#[derive(Debug, Serialize)]
pub struct GenerationSizes {
    pub current: usize,
    pub previous: usize,
    pub canonical: usize,
    pub total: usize,
}

impl Room {
    pub fn epoch(&self) -> Id {
        self.epoch
    }

    pub fn id(&self) -> Id {
        self.id
    }

    /// Discover the retained generation after a cold restart with only the
    /// group file. Legacy files containing the current group have no history.
    pub fn previous_epoch(path: &Path) -> io::Result<Option<Id>> {
        let bytes = fs::read(path)?;
        if wire::kind(&bytes) == Some(b'G') {
            wire::unpack::<wire::Group>(b'G', &bytes)?;
            return Ok(None);
        }
        let (previous, _) = wire::unpack::<wire::Group>(b'G', parts(&bytes)?.previous)?;
        Ok(Some(previous.room.epoch))
    }

    pub fn generation_sizes(path: &Path) -> io::Result<GenerationSizes> {
        let bytes = fs::read(path)?;
        if wire::kind(&bytes) == Some(b'G') {
            wire::unpack::<wire::Group>(b'G', &bytes)?;
            return Ok(GenerationSizes {
                current: bytes.len(),
                previous: 0,
                canonical: 0,
                total: bytes.len(),
            });
        }
        let p = parts(&bytes)?;
        Ok(GenerationSizes {
            current: p.current.len(),
            previous: p.previous.len(),
            canonical: p.canonical.len(),
            total: bytes.len(),
        })
    }

    /// Open the exact pre-compaction generation in isolation. Its old writers
    /// cannot sync into the live epoch or publish over the live group file.
    pub fn recover_previous(path: &Path, expected_epoch: Id) -> io::Result<RecoveredGeneration> {
        let bytes = fs::read(path)?;
        let p = parts(&bytes)?;
        let (room, peers) = Self::decode_group(p.previous)?;
        let (live, _) = wire::unpack::<wire::Group>(b'G', p.current)?;
        if room.id != live.room.id || room.epoch == live.room.epoch || room.epoch != expected_epoch
        {
            return Err(invalid("requested epoch is not the retained generation"));
        }
        for peer in &peers {
            if peer.snapshot()? != p.canonical {
                return Err(invalid(
                    "archived canonical document differs from the restored state",
                ));
            }
        }
        Ok(RecoveredGeneration {
            room,
            peers,
            canonical: p.canonical.to_vec(),
        })
    }
}

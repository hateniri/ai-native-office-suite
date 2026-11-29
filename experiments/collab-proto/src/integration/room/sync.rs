use super::{
    wire::{pack, unpack},
    *,
};
use yrs::{StateVector, updates::decoder::Decode};

#[derive(Serialize, Deserialize)]
struct Tip {
    len: usize,
    hash: String,
}

impl Tip {
    fn at(chain: &[String], len: usize) -> Self {
        Self {
            len,
            hash: chain[..len].last().cloned().unwrap_or_default(),
        }
    }
    fn matches(&self, chain: &[String]) -> bool {
        self.len <= chain.len() && Self::at(chain, self.len).hash == self.hash
    }
}

#[derive(Serialize, Deserialize)]
struct Cursor {
    context: Context,
    tips: BTreeMap<u8, Tip>,
}

#[derive(Serialize, Deserialize)]
struct Suffix {
    base: Tip,
    hashes: Vec<String>,
}

#[derive(Serialize, Deserialize)]
struct Delta {
    context: Context,
    required_vector: Vec<u8>,
    proofs: BTreeMap<u8, Suffix>,
}

fn fork() -> io::Error {
    invalid("conflicting revisions issued by the same writer; keep both checkpoints")
}

impl Peer {
    pub fn cursor(&self) -> io::Result<Vec<u8>> {
        let tips = self
            .chains
            .iter()
            .map(|(&id, v)| (id, Tip::at(v, v.len())))
            .collect();
        pack(
            b'V',
            &Cursor {
                context: self.context(),
                tips,
            },
            &self.doc.replica().store.state_vector(),
        )
    }

    /// Produce a native diff plus the chain suffixes that prove its ancestry.
    /// Even for an empty diff a common head must match: Yrs vectors alone
    /// cannot distinguish two offline writers using the same client and clock.
    pub fn delta_for(&self, remote: &[u8]) -> io::Result<Vec<u8>> {
        self.delta_from(remote, None)
    }

    pub(super) fn delta_from(
        &self,
        remote: &[u8],
        expected: Option<Context>,
    ) -> io::Result<Vec<u8>> {
        let (cursor, vector) = unpack::<Cursor>(b'V', remote)?;
        self.room.verify(cursor.context)?;
        if expected.is_some_and(|ctx| ctx != cursor.context) {
            return Err(invalid(
                "cursor writer differs from the enrolled transport endpoint",
            ));
        }
        let mut proofs = BTreeMap::new();
        for (&id, chain) in &self.chains {
            let start = if let Some(tip) = cursor.tips.get(&id) {
                if tip.len <= chain.len() && !tip.matches(chain) {
                    return Err(fork());
                }
                tip.len.min(chain.len())
            } else {
                0
            };
            proofs.insert(
                id,
                Suffix {
                    base: Tip::at(chain, start),
                    hashes: chain[start..].to_vec(),
                },
            );
        }
        let native = self.doc.replica().store.diff(vector)?;
        pack(
            b'U',
            &Delta {
                context: self.context(),
                required_vector: vector.into(),
                proofs,
            },
            &native,
        )
    }

    /// Verify all authors before touching Yrs, including authors relayed by a
    /// third device. A delta for a newer base can be requested again at the
    /// receiver's current cursor.
    pub fn receive(&mut self, packet: &[u8]) -> io::Result<Vec<Notice>> {
        self.receive_from(packet, None)
    }

    pub(super) fn receive_from(
        &mut self,
        packet: &[u8],
        expected: Option<Context>,
    ) -> io::Result<Vec<Notice>> {
        let (delta, native) = unpack::<Delta>(b'U', packet)?;
        self.room.verify(delta.context)?;
        if expected.is_some_and(|ctx| ctx != delta.context) {
            return Err(invalid(
                "delta writer differs from the enrolled transport endpoint",
            ));
        }
        let required = StateVector::decode_v1(&delta.required_vector).map_err(io::Error::other)?;
        let current = StateVector::decode_v1(&self.doc.replica().store.state_vector())
            .map_err(io::Error::other)?;
        if !required
            .iter()
            .all(|(client, clock)| current.get(client) >= *clock)
        {
            return Err(invalid(
                "missing native base; request a diff from the current cursor",
            ));
        }
        for (id, suffix) in &delta.proofs {
            if !self.room.active.contains(id) {
                return Err(invalid("unknown proof author"));
            }
            let known = self.chains.get(id).map(Vec::as_slice).unwrap_or_default();
            if suffix.base.len > known.len() {
                return Err(invalid("missing revision prefix; request a new diff"));
            }
            if !suffix.base.matches(known)
                || known[suffix.base.len..]
                    .iter()
                    .zip(&suffix.hashes)
                    .any(|(a, b)| a != b)
            {
                return Err(fork());
            }
        }
        self.doc.replica_mut().store.apply_bytes(native)?;
        for (id, suffix) in delta.proofs {
            let known = self.chains.entry(id).or_default();
            let shared = known.len() - suffix.base.len;
            known.extend(suffix.hashes.into_iter().skip(shared));
        }
        Ok(self.dispatch())
    }
}

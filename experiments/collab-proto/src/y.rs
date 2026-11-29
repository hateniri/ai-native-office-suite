use crate::{Change, Id, Placement, Store, TextChange};
use yrs::{
    Any, Array, ArrayRef, Doc, GetString, Map, MapRef, Out, ReadTxn, StateVector, Text, Transact,
    Update, WriteTxn,
    updates::{decoder::Decode, encoder::Encode},
};

pub struct YrsStore {
    doc: Doc,
    order: ArrayRef,
    fields: MapRef,
}

impl YrsStore {
    pub(crate) fn snapshot_marker(&self) -> std::io::Result<yrs::Snapshot> {
        let txn = self.doc.transact();
        if txn.store().pending_update().is_some() || txn.store().pending_ds().is_some() {
            return Err(std::io::Error::other("unintegrated Yrs updates or deletes"));
        }
        Ok(txn.snapshot())
    }

    /// Rebuild only at a fenced epoch boundary. The caller has already
    /// materialized the notice history and selected the surviving placements.
    pub(crate) fn repack(
        &self,
        fields: std::collections::BTreeMap<String, String>,
        placements: &[Placement],
    ) -> Vec<u8> {
        let mut base = Self::empty(0);
        let mut names: Vec<String> = self
            .doc
            .transact()
            .root_refs()
            .map(|(name, _)| name.to_owned())
            .filter(|name| name.starts_with("text/") || name.starts_with("run/"))
            .collect();
        names.sort();
        {
            let mut txn = base.doc.transact_mut();
            for (key, value) in fields {
                base.fields.insert(&mut txn, key, value);
            }
            for (i, placement) in placements.iter().enumerate() {
                base.order.insert(
                    &mut txn,
                    i as u32,
                    serde_json::to_string(placement).unwrap(),
                );
            }
            for name in names {
                let value = self.named_text(&name);
                if !value.is_empty() {
                    let target = txn.get_or_insert_text(name);
                    target.insert(&mut txn, 0, &value);
                }
            }
        }
        base.save()
    }
    pub(crate) fn state_vector(&self) -> Vec<u8> {
        self.doc.transact().state_vector().encode_v1()
    }

    pub(crate) fn diff(&self, remote_vector: &[u8]) -> std::io::Result<Vec<u8>> {
        let vector = StateVector::decode_v1(remote_vector).map_err(std::io::Error::other)?;
        Ok(self.doc.transact().encode_diff_v1(&vector))
    }

    pub(crate) fn apply_bytes(&mut self, data: &[u8]) -> std::io::Result<()> {
        let update = Update::decode_v1(data).map_err(std::io::Error::other)?;
        self.doc
            .transact_mut()
            .apply_update(update)
            .map_err(std::io::Error::other)
    }
}

fn string(value: Out) -> String {
    let Out::Any(Any::String(s)) = value else {
        panic!("expected a string")
    };
    s.to_string()
}

impl Store for YrsStore {
    fn empty(actor: u8) -> Self {
        // Rust Yrs uses UTF-8 byte offsets by default.
        let doc = Doc::with_client_id(1 + u64::from(actor));
        let order = doc.get_or_insert_array("order");
        let fields = doc.get_or_insert_map("fields");
        Self { doc, order, fields }
    }

    fn load(actor: u8, state: &[u8]) -> Self {
        let mut store = Self::empty(actor);
        store.receive(state);
        store
    }

    fn field(&self, key: &str) -> Option<String> {
        self.fields.get(&self.doc.transact(), key).map(string)
    }

    fn fields(&self) -> Vec<(String, String)> {
        self.fields
            .iter(&self.doc.transact())
            .map(|(k, v)| (k.to_string(), string(v)))
            .collect()
    }

    fn order(&self) -> Vec<Placement> {
        self.order
            .iter(&self.doc.transact())
            .map(|v| serde_json::from_str(&string(v)).unwrap())
            .collect()
    }

    fn text(&self, id: Id) -> String {
        let text = self.doc.get_or_insert_text(format!("text/{id}"));
        text.get_string(&self.doc.transact())
    }

    fn commit(&mut self, change: Change) -> Vec<u8> {
        self.commit_texts(change, Vec::new())
    }

    fn receive(&mut self, update: &[u8]) {
        self.apply_bytes(update).unwrap();
    }

    fn save(&mut self) -> Vec<u8> {
        self.doc
            .transact()
            .encode_state_as_update_v1(&StateVector::default())
    }
}

impl YrsStore {
    pub(crate) fn named_text(&self, name: &str) -> String {
        let text = self.doc.get_or_insert_text(name.to_owned());
        text.get_string(&self.doc.transact())
    }

    pub(crate) fn commit_texts(
        &mut self,
        change: Change,
        mut edits: Vec<(String, TextChange)>,
    ) -> Vec<u8> {
        if let Some(edit) = change.text {
            edits.push((format!("text/{}", change.id), edit));
        }
        let texts: Vec<_> = edits
            .into_iter()
            .map(|(name, edit)| (self.doc.get_or_insert_text(name), edit))
            .collect();
        let mut txn = self.doc.transact_mut();
        for (key, value) in change.fields {
            self.fields.insert(&mut txn, key, value);
        }
        if let Some((index, p)) = change.placement {
            self.order
                .insert(&mut txn, index as u32, serde_json::to_string(&p).unwrap());
        }
        for (target, edit) in texts {
            match edit {
                TextChange::Create(s) => target.insert(&mut txn, 0, &s),
                TextChange::Splice {
                    byte,
                    remove_bytes,
                    insert,
                } => {
                    if remove_bytes > 0 {
                        target.remove_range(&mut txn, byte as u32, remove_bytes as u32);
                    }
                    if !insert.is_empty() {
                        target.insert(&mut txn, byte as u32, &insert);
                    }
                }
            }
        }
        txn.encode_update_v1()
    }
}

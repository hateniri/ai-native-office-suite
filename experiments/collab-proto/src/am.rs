use crate::{Change, Id, Placement, Store, TextChange};
use automerge::{
    ActorId, AutoCommit, ObjId, ObjType, ROOT, ReadDoc, TextEncoding, transaction::Transactable,
};

pub struct AutomergeStore {
    doc: AutoCommit,
    order: ObjId,
    fields: ObjId,
    texts: ObjId,
}

fn document(actor: u8) -> AutoCommit {
    AutoCommit::new_with_encoding(TextEncoding::Utf8CodeUnit)
        .with_actor(ActorId::from(vec![actor + 1]))
}

fn object(doc: &AutoCommit, parent: &ObjId, key: &str) -> ObjId {
    doc.get(parent, key).unwrap().expect("known object").1
}

impl Store for AutomergeStore {
    fn empty(actor: u8) -> Self {
        let mut doc = document(actor);
        // Shared objects are created once by the importer, then replicated.
        let order = doc.put_object(ROOT, "order", ObjType::List).unwrap();
        let fields = doc.put_object(ROOT, "fields", ObjType::Map).unwrap();
        let texts = doc.put_object(ROOT, "texts", ObjType::Map).unwrap();
        doc.commit();
        Self {
            doc,
            order,
            fields,
            texts,
        }
    }

    fn load(actor: u8, state: &[u8]) -> Self {
        let mut doc = document(actor);
        doc.load_incremental(state).unwrap();
        let order = object(&doc, &ROOT, "order");
        let fields = object(&doc, &ROOT, "fields");
        let texts = object(&doc, &ROOT, "texts");
        Self {
            doc,
            order,
            fields,
            texts,
        }
    }

    fn field(&self, key: &str) -> Option<String> {
        self.doc
            .get(&self.fields, key)
            .unwrap()
            .map(|(v, _)| v.to_str().unwrap().to_owned())
    }

    fn fields(&self) -> Vec<(String, String)> {
        self.doc
            .map_range(&self.fields, ..)
            .map(|item| {
                (
                    item.key.to_string(),
                    item.value.into_value().into_string().unwrap(),
                )
            })
            .collect()
    }

    fn order(&self) -> Vec<Placement> {
        self.doc
            .list_range(&self.order, ..)
            .map(|item| serde_json::from_str(item.value.into_value().to_str().unwrap()).unwrap())
            .collect()
    }

    fn text(&self, id: Id) -> String {
        self.doc
            .text(object(&self.doc, &self.texts, &id.to_string()))
            .unwrap()
    }

    fn commit(&mut self, change: Change) -> Vec<u8> {
        for (key, value) in change.fields {
            self.doc.put(&self.fields, key, value).unwrap();
        }
        if let Some((index, p)) = change.placement {
            self.doc
                .insert(&self.order, index, serde_json::to_string(&p).unwrap())
                .unwrap();
        }
        match change.text {
            Some(TextChange::Create(text)) => {
                let target = self
                    .doc
                    .put_object(&self.texts, change.id.to_string(), ObjType::Text)
                    .unwrap();
                self.doc.splice_text(&target, 0, 0, &text).unwrap();
            }
            Some(TextChange::Splice {
                byte,
                remove_bytes,
                insert,
            }) => {
                let target = object(&self.doc, &self.texts, &change.id.to_string());
                self.doc
                    .splice_text(&target, byte, remove_bytes as isize, &insert)
                    .unwrap();
            }
            None => {}
        }
        self.doc.commit();
        self.doc
            .get_last_local_change()
            .unwrap()
            .bytes()
            .into_owned()
    }

    fn receive(&mut self, update: &[u8]) {
        let change = automerge::Change::from_bytes(update.to_vec()).unwrap();
        self.doc.apply_changes([change]).unwrap();
    }

    fn save(&mut self) -> Vec<u8> {
        self.doc.save()
    }
}

use super::{
    Result, Time, db_error,
    model::{Envelope, Progress},
    new_id, store,
};
use crate::actor::Actor;
use office_core::Id;
use rusqlite::{Connection, params};
use serde::Serialize;
use serde_json::json;

#[derive(Serialize)]
pub(super) struct Material<'a> {
    signature_id: Id,
    actor: &'a str,
    level: &'a str,
    backend: &'a str,
    auth_method: &'a str,
    before_hash: &'a str,
    after_hash: &'a str,
    certificate: Option<&'a str>,
    timestamp_token: Option<&'a str>,
}
pub(super) trait SigningBackend {
    fn execute<'a>(&self, actor: &'a Actor, document_hash: &'a str) -> Result<Material<'a>>;
}
pub(super) struct BuiltinL1;
impl SigningBackend for BuiltinL1 {
    fn execute<'a>(&self, actor: &'a Actor, document_hash: &'a str) -> Result<Material<'a>> {
        Ok(Material {
            signature_id: new_id()?,
            actor: &actor.id,
            level: "L1",
            backend: "builtin",
            auth_method: actor.auth_method(),
            before_hash: document_hash,
            after_hash: document_hash,
            certificate: None,
            timestamp_token: None,
        })
    }
}
/// A backend result is accepted only inside the transaction that binds the ID,
/// signer, PDF digest and verification material to the evidence event.
pub fn execute_and_record(
    backend: &dyn SigningBackend,
    db: &Connection,
    e: &mut Envelope,
    index: usize,
    actor: &Actor,
    at: Time,
) -> Result<()> {
    let hash = e.target.document_hash.clone();
    let material = backend.execute(actor, &hash)?;
    if material.actor != actor.id
        || material.level != e.signers[index].level
        || material.auth_method != actor.auth_method()
        || material.backend != "builtin"
        || material.certificate.is_some()
        || material.timestamp_token.is_some()
        || material.before_hash != hash
        || material.after_hash != hash
    {
        return Err(db_error(
            "署名バックエンドの検証材料が L1 依頼と一致しません。",
        ));
    }
    db.execute(
        "INSERT INTO signing_signatures(id,signing_id,actor) VALUES(?1,?2,?3)",
        params![
            material.signature_id.to_string(),
            e.signing_id.to_string(),
            actor.id
        ],
    )
    .map_err(db_error)?;
    let signer = &mut e.signers[index];
    signer.status = Progress::Signed;
    signer.signature_id = Some(material.signature_id);
    signer.signed_at = Some(at);
    store::append(
        db,
        e,
        at,
        &actor.id,
        actor.auth_method(),
        "signed",
        json!(material),
    )
}

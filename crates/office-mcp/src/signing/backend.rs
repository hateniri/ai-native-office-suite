use super::{
    Result, Time, db_error,
    model::{Envelope, Progress},
    new_id, sha, store, unsupported_level,
};
use crate::actor::Actor;
use office_core::Id;
use rusqlite::{Connection, params};
use serde::Serialize;
use serde_json::json;

/// A provider receives exactly the bytes displayed to this signer. The envelope
/// carries the finalized ID, frozen hash and requested level; credentials stay with the transport.
pub(super) struct SigningInput<'a> {
    pub envelope: &'a Envelope,
    pub actor: &'a Actor,
    pub at: Time,
    pub pdf: &'a [u8],
}
#[derive(Serialize)]
pub(super) struct Material {
    pub signature_id: Id,
    pub signing_id: Id,
    pub finalized_id: Id,
    pub signed_at: Time,
    pub actor: String,
    pub level: String,
    pub backend: String,
    pub auth_method: String,
    pub before_hash: String,
    pub after_hash: String,
    pub certificate: Option<String>,
    pub timestamp_token: Option<String>,
}
pub(super) trait SigningBackend {
    fn name(&self) -> &str;
    fn execute(&self, input: &SigningInput<'_>) -> Result<Material>;
}
struct BuiltinL1;
impl SigningBackend for BuiltinL1 {
    fn name(&self) -> &str {
        "builtin"
    }
    fn execute(&self, input: &SigningInput<'_>) -> Result<Material> {
        let hash = sha(input.pdf);
        Ok(Material {
            signature_id: new_id()?,
            signing_id: input.envelope.signing_id,
            finalized_id: input.envelope.target.finalized_id,
            signed_at: input.at,
            actor: input.actor.id.clone(),
            level: "L1".into(),
            backend: self.name().into(),
            auth_method: input.actor.auth_method().into(),
            before_hash: hash.clone(),
            after_hash: hash,
            certificate: None,
            timestamp_token: None,
        })
    }
}
pub(super) fn for_level(level: &str) -> Result<&'static dyn SigningBackend> {
    match level {
        "L1" => Ok(&BuiltinL1),
        other => Err(unsupported_level(other)),
    }
}
impl Material {
    fn matches_l1(&self, input: &SigningInput<'_>, provider: &str) -> bool {
        self.signing_id == input.envelope.signing_id
            && self.finalized_id == input.envelope.target.finalized_id
            && self.signed_at == input.at
            && self.actor == input.actor.id
            && self.auth_method == input.actor.auth_method()
            && self.level == "L1"
            && !provider.is_empty()
            && self.backend == provider
            && self.before_hash == input.envelope.target.document_hash
            && self.after_hash == self.before_hash
            && self.certificate.is_none()
            && self.timestamp_token.is_none()
    }
}
/// The caller owns the envelope transaction. A provider cannot publish a
/// signature without a unique ID and an evidence event in that same transaction.
pub fn execute_and_record(
    backend: &dyn SigningBackend,
    db: &Connection,
    e: &mut Envelope,
    index: usize,
    actor: &Actor,
    at: Time,
    pdf: &[u8],
) -> Result<()> {
    let input = SigningInput {
        envelope: e,
        actor,
        at,
        pdf,
    };
    let material = backend.execute(&input)?;
    if e.signers[index].level != "L1" || !material.matches_l1(&input, backend.name()) {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::signing::{now, source::Target};
    #[test]
    fn provider_output_is_bound_to_the_bytes_actor_envelope_time_and_l1_method() {
        let actor: Actor = serde_json::from_value(json!({"id":"user:alice"})).unwrap();
        let bytes = b"%PDF-reviewed";
        let target = Target {
            document_id: new_id().unwrap(),
            finalized_id: new_id().unwrap(),
            revision: 3,
            document_hash: sha(bytes),
            pages: 1,
            pdf_ref: "final.pdf".into(),
            source_name: "weekly.jmd".into(),
        };
        let at = now();
        let envelope = Envelope::prepare(
            target,
            &crate::signing::Plan::parse(&json!({"signers":[{"actor":actor.id}]})).unwrap(),
            &actor.id,
            at,
            None,
        )
        .unwrap();
        let input = SigningInput {
            envelope: &envelope,
            actor: &actor,
            at,
            pdf: bytes,
        };
        let provider = for_level("L1").unwrap();
        let mut m = provider.execute(&input).unwrap();
        assert!(m.matches_l1(&input, provider.name()));
        let changed = SigningInput {
            pdf: b"%PDF-other",
            ..input
        };
        assert!(
            !provider
                .execute(&changed)
                .unwrap()
                .matches_l1(&input, provider.name())
        );
        m.auth_method = "oidc".into();
        assert!(!m.matches_l1(&input, provider.name()));
        m.auth_method = actor.auth_method().into();
        m.timestamp_token = Some("unexpected".into());
        assert!(!m.matches_l1(&input, provider.name()));
        m.timestamp_token = None;
        m.certificate = Some("unexpected".into());
        assert!(!m.matches_l1(&input, provider.name()));
        m.certificate = None;
        m.signing_id = new_id().unwrap();
        assert!(!m.matches_l1(&input, provider.name()));
    }
}

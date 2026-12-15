//! Authenticate restoration data with a key that lasts for this process only.
use crate::SaveError;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use hmac::{Hmac, Mac};
use serde::Serialize;
use sha2::Sha256;
use std::sync::OnceLock;

fn mac(domain: &str, value: &impl Serialize) -> Result<Hmac<Sha256>, SaveError> {
    static KEY: OnceLock<Result<[u8; 32], String>> = OnceLock::new();
    let key = KEY
        .get_or_init(|| {
            let mut bytes = [0; 32];
            getrandom::fill(&mut bytes).map_err(|e| e.to_string())?;
            Ok(bytes)
        })
        .as_ref()
        .map_err(|reason| SaveError(reason.clone()))?;
    let mut mac = Hmac::<Sha256>::new_from_slice(key).expect("fixed length HMAC key");
    mac.update(domain.as_bytes());
    mac.update(&[0]);
    mac.update(&serde_json::to_vec(value).map_err(|e| SaveError(e.to_string()))?);
    Ok(mac)
}
pub(super) fn issue(domain: &str, value: &impl Serialize) -> Result<String, SaveError> {
    Ok(URL_SAFE_NO_PAD.encode(mac(domain, value)?.finalize().into_bytes()))
}
pub(super) fn valid(
    domain: &str,
    value: &impl Serialize,
    seal: Option<&str>,
) -> Result<bool, SaveError> {
    let Some(bytes) = seal.and_then(|s| URL_SAFE_NO_PAD.decode(s).ok()) else {
        return Ok(false);
    };
    Ok(mac(domain, value)?.verify_slice(&bytes).is_ok())
}

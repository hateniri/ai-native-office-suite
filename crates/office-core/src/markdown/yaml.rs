use super::FrontMatter;
use crate::{SaveError, json::Members};
use serde::{
    Serialize, Serializer,
    ser::{Error, SerializeMap},
};
use serde_json::{
    Value,
    value::{RawValue, to_raw_value},
};

/// Preserve struct field order, emitting JSON extension values as YAML scalars.
/// In particular, serde_json's arbitrary-precision Number has a JSON-specific
/// Serialize implementation which other formats would interpret as a mapping.
pub(super) fn encode(front: &FrontMatter) -> Result<String, SaveError> {
    let raw = to_raw_value(front).map_err(|e| SaveError(e.to_string()))?;
    serde_yaml_ng::to_string(&Yaml(&raw)).map_err(|e| SaveError(e.to_string()))
}

struct Yaml<'a>(&'a RawValue);

impl Serialize for Yaml<'_> {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let raw = self.0.get();
        match raw.as_bytes()[0] {
            b'{' => {
                let Members(fields) = serde_json::from_str(raw).map_err(S::Error::custom)?;
                let mut map = s.serialize_map(Some(fields.len()))?;
                for (key, value) in fields {
                    map.serialize_entry(&key, &Yaml(value))?;
                }
                map.end()
            }
            b'[' => {
                let values: Vec<&RawValue> = serde_json::from_str(raw).map_err(S::Error::custom)?;
                s.collect_seq(values.into_iter().map(Yaml))
            }
            _ => {
                let value: Value = serde_json::from_str(raw).map_err(S::Error::custom)?;
                let Value::Number(n) = value else {
                    return value.serialize(s);
                };
                if let Some(v) = n.as_u128() {
                    s.serialize_u128(v)
                } else if let Some(v) = n.as_i128() {
                    s.serialize_i128(v)
                } else if let Some(v) = n
                    .as_f64()
                    .filter(|f| serde_json::Number::from_f64(*f).as_ref() == Some(&n))
                {
                    s.serialize_f64(v)
                } else {
                    Err(S::Error::custom(format!(
                        "number outside lossless YAML scalar range: {n}"
                    )))
                }
            }
        }
    }
}

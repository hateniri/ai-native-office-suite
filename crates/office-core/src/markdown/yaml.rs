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

/// Revisit only the path that failed schema/model validation. The YAML
/// deserializer attaches its source mark to a visitor error at the target.
pub(super) fn error(yaml: &str, path: &str, message: String) -> crate::LoadError {
    use serde::de::{
        DeserializeSeed, Deserializer, Error, IgnoredAny, MapAccess, SeqAccess, Visitor,
    };
    struct Locate<'a>(&'a [String]);

    impl<'de> DeserializeSeed<'de> for Locate<'_> {
        type Value = ();
        fn deserialize<D: Deserializer<'de>>(self, d: D) -> Result<(), D::Error> {
            d.deserialize_any(self)
        }
    }
    impl<'de> Visitor<'de> for Locate<'_> {
        type Value = ();
        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("the requested YAML value")
        }
        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<(), A::Error> {
            if let Some((target, tail)) = self.0.split_first() {
                while let Some(key) = map.next_key::<String>()? {
                    if &key == target {
                        return map.next_value_seed(Locate(tail));
                    }
                    map.next_value::<IgnoredAny>()?;
                }
            }
            Err(A::Error::custom("source location"))
        }
        fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<(), A::Error> {
            if let Some((index, tail)) = self.0.split_first()
                && let Ok(count) = index.parse::<usize>()
            {
                for _ in 0..count {
                    if seq.next_element::<IgnoredAny>()?.is_none() {
                        break;
                    }
                }
                seq.next_element_seed(Locate(tail))?;
            }
            Err(A::Error::custom("source location"))
        }
    }
    let segments: Vec<_> = path
        .split('/')
        .skip(1)
        .map(|s| s.replace("~1", "/").replace("~0", "~"))
        .collect();
    let mark = Locate(&segments)
        .deserialize(serde_yaml_ng::Deserializer::from_str(yaml))
        .err()
        .and_then(|e| e.location());
    crate::LoadError::new(
        mark.as_ref().map_or(2, |p| p.line() + 1),
        mark.as_ref().map_or(1, |p| p.column()),
        if path.is_empty() { "/" } else { path },
        message,
    )
}

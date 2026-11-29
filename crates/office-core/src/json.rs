use crate::{Document, Format, LoadError, Version};
use serde::{
    Deserialize, Deserializer,
    de::{MapAccess, Visitor},
};
use serde_json::{Value, value::RawValue};
use std::{collections::BTreeMap, sync::LazyLock};

static SCHEMA: LazyLock<jsonschema::Validator> = LazyLock::new(|| {
    let schema: Value =
        serde_json::from_str(include_str!("../../../docs/schemas/office-file.json"))
            .expect("bundled schema is JSON");
    jsonschema::options()
        .with_draft(jsonschema::Draft::Draft202012)
        .should_validate_formats(true)
        .build(&schema)
        .expect("bundled schema is valid")
});

/// Keep source order and every occurrence of a key, borrowing each value verbatim.
pub(crate) struct Members<'a>(pub Vec<(String, &'a RawValue)>);

impl<'de> Deserialize<'de> for Members<'de> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Object;
        impl<'de> Visitor<'de> for Object {
            type Value = Members<'de>;

            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("a JSON object")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                let mut entries = Vec::new();
                while let Some(entry) = map.next_entry()? {
                    entries.push(entry);
                }
                Ok(Members(entries))
            }
        }
        d.deserialize_map(Object)
    }
}

/// Locate the value at a JSON pointer in the original input (also handles repeated keys
/// in different objects). For a missing member, report its containing object.
pub(crate) fn error(text: &str, path: &str, message: impl std::fmt::Display) -> LoadError {
    let mut raw = text.trim_start();
    for segment in path.split('/').skip(1) {
        let key = segment.replace("~1", "/").replace("~0", "~");
        let next = match raw.as_bytes().first() {
            Some(b'{') => serde_json::from_str::<BTreeMap<String, &RawValue>>(raw)
                .ok()
                .and_then(|m| m.get(&key).copied()),
            Some(b'[') => serde_json::from_str::<Vec<&RawValue>>(raw)
                .ok()
                .and_then(|a| a.get(key.parse::<usize>().ok()?).copied()),
            _ => None,
        };
        match next {
            Some(next) => raw = next.get(),
            None => break,
        }
    }
    LoadError::at(
        text,
        raw.as_ptr() as usize - text.as_ptr() as usize,
        path,
        message,
    )
}

pub(crate) fn parse(text: &str) -> Result<Value, LoadError> {
    serde_json::from_str(text).map_err(|e| LoadError::new(e.line(), e.column(), "/", e))
}

/// serde's flatten buffer cannot visit a u128 from a Value deserializer. The
/// JSON deserializer supplies the arbitrary-precision representation instead.
pub(crate) fn typed<T: serde::de::DeserializeOwned>(value: &Value) -> serde_json::Result<T> {
    serde_json::from_slice(&serde_json::to_vec(value)?)
}

pub(crate) fn check_structure(value: &Value) -> Result<(), (String, String)> {
    SCHEMA
        .validate(value)
        .map_err(|e| (e.instance_path.to_string(), e.to_string()))
}

pub(crate) fn decode(text: &str, value: Value) -> Result<Document, LoadError> {
    let format: Format =
        serde_json::from_value(value["format"].clone()).map_err(|e| error(text, "/format", e))?;
    if format == Format::Jmd {
        return Err(error(
            text,
            "/format",
            "jmd requires YAML front matter and a Markdown body",
        ));
    }
    serde_json::from_value::<Version>(value["format_version"].clone())
        .map_err(|e| error(text, "/format_version", e))?;
    check_structure(&value).map_err(|(path, msg)| error(text, &path, msg))?;
    match format {
        Format::Jsheet => typed(&value).map(Document::Sheet),
        Format::Jslide => typed(&value).map(Document::Slides),
        Format::Jmd => unreachable!(),
    }
    .map_err(|e| error(text, "", e))
}

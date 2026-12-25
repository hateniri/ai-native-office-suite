use crate::{Document, Format, LoadError, Version};
use serde::{
    Deserialize, Deserializer,
    de::{MapAccess, Visitor},
};
use serde_json::{Value, value::RawValue};
use std::{
    collections::{BTreeMap, HashSet},
    sync::LazyLock,
};

static FILE_SCHEMA: LazyLock<Value> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../docs/schemas/office-file.json"))
        .expect("bundled schema is JSON")
});

const MISSING_EXTENSION_NAME: &str =
    "extension block type needs a name after its prefix (at least one letter or number)";

fn block_type_schema() -> &'static Value {
    &FILE_SCHEMA["$defs"]["block"]["properties"]["type"]
}

pub(crate) fn check_block_type_name(name: &str) -> Result<(), &'static str> {
    static BLOCK_TYPE: LazyLock<jsonschema::Validator> = LazyLock::new(|| {
        jsonschema::draft202012::new(block_type_schema())
            .expect("bundled block type schema is valid")
    });
    if (name.starts_with("plugin.") || name.starts_with("x-"))
        && !BLOCK_TYPE.is_valid(&Value::from(name))
    {
        return Err(MISSING_EXTENSION_NAME);
    }
    Ok(())
}

pub(crate) fn is_opaque_embed(attrs: Option<&Value>) -> bool {
    static CORE_ASSET_ATTRS: LazyLock<jsonschema::Validator> = LazyLock::new(|| {
        // KnownBlock omits explicit empty content and children on save. Keep the
        // original block when a plugin supplies attributes alongside the asset.
        let mut schema = FILE_SCHEMA["$defs"]["assetEmbedAttrs"].clone();
        schema.as_object_mut().unwrap().remove("patternProperties");
        jsonschema::draft202012::new(&schema).expect("bundled asset embed schema is valid")
    });
    !attrs.is_some_and(|attrs| CORE_ASSET_ATTRS.is_valid(attrs))
}

static SCHEMA: LazyLock<jsonschema::Validator> = LazyLock::new(|| {
    // The published schema describes current blocks. On read and write-back,
    // opaque blocks still need a valid ID and type. The shared type constraint
    // still requires a letter or number after an extension prefix.
    let mut schema = FILE_SCHEMA.clone();
    let block = &mut schema["$defs"]["block"];
    block["else"] = Value::Bool(true);
    // Validate the fields of current assets even when the decoder preserves an
    // extended asset verbatim. Older embed shapes still own their whole payload.
    block["if"]["if"] = serde_json::json!({"properties": {"type": {"const": "embed"}}});
    block["if"]["then"] = serde_json::json!({
        "required": ["attrs"],
        "properties": {"attrs": {"$ref": "#/$defs/assetEmbedAttrs"}}
    });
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
    let syntax = |e: serde_json::Error| LoadError::new(e.line(), e.column(), "/", e);
    let value = serde_json::from_str(text).map_err(syntax)?;
    reject_duplicate_keys(text, text.trim_start(), "")?;
    Ok(value)
}

// Raw slices keep the second spelling's source position, including when an
// escaped key and an unescaped key decode to the same string.
fn reject_duplicate_keys(text: &str, raw: &str, path: &str) -> Result<(), LoadError> {
    let invalid = |e| error(text, path, e);
    match raw.as_bytes().first() {
        Some(b'{') => {
            let Members(fields) = serde_json::from_str(raw).map_err(invalid)?;
            let mut seen = HashSet::new();
            let mut after_previous = 1;
            for (key, value) in fields {
                let child = format!("{path}/{}", escape_pointer(&key));
                if !seen.insert(key) {
                    let quote = raw[after_previous..]
                        .find('"')
                        .expect("validated member name");
                    let offset =
                        raw.as_ptr() as usize - text.as_ptr() as usize + after_previous + quote;
                    return Err(LoadError::at(text, offset, &child, "duplicate JSON key"));
                }
                let value = value.get();
                reject_duplicate_keys(text, value, &child)?;
                after_previous = value.as_ptr() as usize - raw.as_ptr() as usize + value.len();
            }
        }
        Some(b'[') => {
            let values: Vec<&RawValue> = serde_json::from_str(raw).map_err(invalid)?;
            for (i, value) in values.into_iter().enumerate() {
                reject_duplicate_keys(text, value.get(), &format!("{path}/{i}"))?;
            }
        }
        _ => {}
    }
    Ok(())
}

pub(crate) fn escape_pointer(key: &str) -> String {
    key.replace('~', "~0").replace('/', "~1")
}

/// serde's flatten buffer cannot visit a u128 from a Value deserializer. The
/// JSON deserializer supplies the arbitrary-precision representation instead.
pub(crate) fn typed<T: serde::de::DeserializeOwned>(value: &Value) -> serde_json::Result<T> {
    serde_json::from_slice(&serde_json::to_vec(value)?)
}

/// Conversion diagnostics use the original document's pointer. Compact JSON
/// here is only a serde transport and its line/column are not source positions.
pub(crate) fn typed_at<T: serde::de::DeserializeOwned>(
    value: &Value,
) -> Result<T, (String, String)> {
    use serde_path_to_error::Segment;
    let bytes = serde_json::to_vec(value).map_err(|e| (String::new(), e.to_string()))?;
    serde_path_to_error::deserialize(&mut serde_json::Deserializer::from_slice(&bytes)).map_err(
        |e| {
            let mut path = String::new();
            for segment in e.path() {
                let key = match segment {
                    Segment::Map { key } => escape_pointer(key),
                    Segment::Seq { index } => index.to_string(),
                    Segment::Enum { variant } => escape_pointer(variant),
                    Segment::Unknown => continue,
                };
                path.push('/');
                path.push_str(&key);
            }
            let e = e.into_inner();
            let message = e.to_string();
            let suffix = format!(" at line {} column {}", e.line(), e.column());
            (
                path,
                message.strip_suffix(&suffix).unwrap_or(&message).to_owned(),
            )
        },
    )
}

pub(crate) fn check_structure(value: &Value) -> Result<(), (String, String)> {
    SCHEMA.validate(value).map_err(|e| {
        let message = match &e.kind {
            jsonschema::error::ValidationErrorKind::Not { schema }
                if schema == &block_type_schema()["not"] =>
            {
                MISSING_EXTENSION_NAME.to_owned()
            }
            _ => e.to_string(),
        };
        (e.instance_path.to_string(), message)
    })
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
    crate::resource_limits::structure(text, format, &value)?;
    check_structure(&value).map_err(|(path, msg)| error(text, &path, msg))?;
    match format {
        Format::Jsheet => typed_at(&value).map(Document::Sheet),
        Format::Jslide => typed_at(&value).map(Document::Slides),
        Format::Jmd => unreachable!(),
    }
    .map_err(|(mut path, mut message)| {
        // Sheet selects its model by kind after buffering the object. Continue
        // tracking inside that serde boundary when a layout/table field failed.
        if let Some(sheet) = path
            .strip_prefix("/sheets/")
            .and_then(|n| n.parse::<usize>().ok())
            .and_then(|i| value["sheets"].get(i))
            && let Some(detail) = match sheet["kind"].as_str() {
                Some("layout") => typed_at::<crate::LayoutSheet>(sheet).err(),
                Some("table") => typed_at::<crate::TableSheet>(sheet).err(),
                _ => None,
            }
        {
            path.push_str(&detail.0);
            message = detail.1;
        }
        error(text, if path.is_empty() { "/" } else { &path }, message)
    })
}

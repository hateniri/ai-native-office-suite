use super::{Extra, Id};
use serde::{Deserialize, Deserializer, Serialize, de};
use serde_json::Value;

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Block {
    Known(KnownBlock),
    /// The complete JSON value. JMD's opaque source is stored in the markdown field.
    Unknown {
        #[serde(flatten)]
        raw: Extra,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BlockKind {
    Heading,
    Paragraph,
    List,
    ListItem,
    Quote,
    Table,
    TableRow,
    TableCell,
    Image,
    Code,
    Divider,
    Callout,
    // Keep the old JMD container's child IDs when re-saving its Markdown.
    // JSON columns blocks use the opaque representation.
    #[serde(skip_deserializing)]
    Columns,
    Embed,
    Footnote,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct KnownBlock {
    pub id: Id,
    #[serde(rename = "type")]
    pub kind: BlockKind,
    #[serde(default, skip_serializing_if = "Extra::is_empty")]
    pub attrs: Extra,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub content: Vec<Inline>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<Block>,
    #[serde(flatten)]
    pub extra: Extra,
}

impl KnownBlock {
    pub fn new(id: Id, kind: BlockKind) -> Self {
        Self {
            id,
            kind,
            attrs: Extra::new(),
            content: Vec::new(),
            children: Vec::new(),
            extra: Extra::new(),
        }
    }
}

impl<'de> Deserialize<'de> for Block {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let raw = Extra::deserialize(d)?;
        let kind = raw
            .get("type")
            .and_then(Value::as_str)
            .ok_or_else(|| de::Error::custom("block needs a type string"))?;
        Self::check_type_name(kind).map_err(de::Error::custom)?;
        let opaque_embed = kind == "embed" && crate::json::is_opaque_embed(raw.get("attrs"));
        if !opaque_embed && BlockKind::deserialize(Value::String(kind.into())).is_ok() {
            return crate::json::typed::<KnownBlock>(&Value::Object(raw))
                .map(Self::Known)
                .map_err(de::Error::custom);
        }
        raw.get("id")
            .and_then(Value::as_str)
            .ok_or_else(|| de::Error::missing_field("id"))?
            .parse::<Id>()
            .map_err(de::Error::custom)?;
        Ok(Self::Unknown { raw })
    }
}

impl Block {
    pub(crate) fn check_type_name(name: &str) -> Result<(), &'static str> {
        match name {
            "plugin." | "x-" => Err("extension block type needs a name after its prefix"),
            _ => Ok(()),
        }
    }

    pub fn id(&self) -> Option<Id> {
        match self {
            Self::Known(b) => Some(b.id),
            Self::Unknown { raw } => raw.get("id")?.as_str()?.parse().ok(),
        }
    }
    pub fn children(&self) -> &[Block] {
        match self {
            Self::Known(b) => &b.children,
            Self::Unknown { .. } => &[],
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Inline {
    #[serde(flatten)]
    pub kind: InlineKind,
    #[serde(flatten)]
    pub extra: Extra,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(untagged)]
pub enum InlineKind {
    Known(InlineValue),
    Unknown {
        #[serde(rename = "t")]
        name: String,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "lowercase")]
pub enum InlineValue {
    Text {
        text: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        marks: Vec<String>,
    },
    Ruby {
        base: String,
        ruby: String,
    },
    Link {
        href: String,
        content: Vec<Inline>,
    },
    Image {
        src: String,
        alt: String,
    },
    Ref {
        target: String,
        kind: String,
    },
    Break,
    Field {
        name: String,
    },
    Footnote {
        name: String,
    },
}

impl Inline {
    pub fn new(kind: InlineValue) -> Self {
        Self {
            kind: InlineKind::Known(kind),
            extra: Extra::new(),
        }
    }
    pub fn text(text: impl Into<String>) -> Self {
        Self::new(InlineValue::Text {
            text: text.into(),
            marks: Vec::new(),
        })
    }
}

impl<'de> Deserialize<'de> for Inline {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let mut extra = Extra::deserialize(d)?;
        let name = extra
            .get("t")
            .and_then(Value::as_str)
            .ok_or_else(|| de::Error::custom("inline needs a t string"))?;
        let keys: &[&str] = match name {
            "text" => &["text", "marks"],
            "ruby" => &["base", "ruby"],
            "link" => &["href", "content"],
            "image" => &["src", "alt"],
            "ref" => &["target", "kind"],
            "break" => &[],
            "field" | "footnote" => &["name"],
            _ => {
                let kind = InlineKind::Unknown {
                    name: name.to_owned(),
                };
                extra.remove("t");
                return Ok(Self { kind, extra });
            }
        };
        let mut fields = Extra::from_iter([("t".to_owned(), Value::String(name.to_owned()))]);
        extra.remove("t");
        for &key in keys {
            if let Some(value) = extra.remove(key) {
                fields.insert(key.to_owned(), value);
            }
        }
        let kind = InlineValue::deserialize(Value::Object(fields)).map_err(de::Error::custom)?;
        Ok(Self {
            kind: InlineKind::Known(kind),
            extra,
        })
    }
}

//! The model is shared by the file formats. Struct declaration order is wire order.
mod block;
mod sheets;
mod slides;

pub use block::*;
use chrono::{DateTime, FixedOffset};
use serde::{Deserialize, Deserializer, Serialize, Serializer, de};
use serde_json::{Map, Value};
pub use sheets::*;
pub use slides::*;
use std::{
    collections::BTreeMap,
    fmt,
    str::FromStr,
    sync::{Arc, LazyLock, Mutex},
};
use ulid::{Generator, Ulid};

pub type Extra = Map<String, Value>;
pub const CURRENT_VERSION: &str = "1.0";

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Id(pub Ulid);

impl Id {
    /// Generate a new persistent ID, monotonically across callers in this process.
    pub fn generate() -> Result<Self, ulid::MonotonicError> {
        static IDS: LazyLock<Mutex<Generator>> = LazyLock::new(|| Mutex::new(Generator::new()));
        IDS.lock()
            .unwrap_or_else(|e| e.into_inner())
            .generate()
            .map(Self)
    }
}

impl fmt::Display for Id {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl FromStr for Id {
    type Err = &'static str;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let invalid = "expected a 26-character uppercase ULID";
        let value = Ulid::from_string(s).map_err(|_| invalid)?;
        // Reject aliases, lower case and overflow of the leading two bits.
        if value.to_string() != s {
            return Err(invalid);
        }
        Ok(Self(value))
    }
}

impl Serialize for Id {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Id {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        String::deserialize(d)?.parse().map_err(de::Error::custom)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Version(String);

impl Version {
    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub(crate) fn major(&self) -> u64 {
        self.0
            .split_once('.')
            .unwrap()
            .0
            .parse()
            .expect("validated major")
    }
}

impl FromStr for Version {
    type Err = &'static str;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let valid_number = |part: &str| {
            !part.is_empty()
                && part.bytes().all(|b| b.is_ascii_digit())
                && (part.len() == 1 || !part.starts_with('0'))
        };
        let (major, minor) = s.split_once('.').ok_or("expected major.minor")?;
        if !valid_number(major) || !valid_number(minor) {
            return Err("expected nonnegative major.minor");
        }
        let current: u64 = CURRENT_VERSION
            .split_once('.')
            .expect("major.minor")
            .0
            .parse()
            .expect("valid major");
        if !major
            .parse::<u64>()
            .is_ok_and(|v| v == current || current.checked_sub(1) == Some(v))
        {
            return Err("unsupported major version (expected current or previous major)");
        }
        Ok(Self(s.to_owned()))
    }
}

impl Serialize for Version {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(CURRENT_VERSION)
    }
}
impl<'de> Deserialize<'de> for Version {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        String::deserialize(d)?.parse().map_err(de::Error::custom)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Jmd,
    Jsheet,
    Jslide,
}

impl Format {
    pub fn from_extension(extension: &str) -> Option<Self> {
        [Self::Jmd, Self::Jsheet, Self::Jslide]
            .into_iter()
            .find(|format| extension.eq_ignore_ascii_case(format.name()))
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Jmd => "jmd",
            Self::Jsheet => "jsheet",
            Self::Jslide => "jslide",
        }
    }
    pub(crate) fn main_file(self) -> &'static str {
        match self {
            Self::Jmd => "document.jmd",
            Self::Jsheet => "sheet.jsheet",
            Self::Jslide => "slides.jslide",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Meta {
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ai_notes: Option<String>,
    pub language: String,
    pub created_at: DateTime<FixedOffset>,
    pub updated_at: DateTime<FixedOffset>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub created_by: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub updated_by: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<Extra>,
    #[serde(flatten)]
    pub extra: Extra,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WritingMode {
    Horizontal,
    Vertical,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Page {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub orientation: Option<String>,
    #[serde(flatten)]
    pub extra: Extra,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DocHeader {
    pub format: Format,
    pub format_version: Version,
    pub id: Id,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub writing_mode: Option<WritingMode>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page: Option<Page>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub theme: Option<String>,
    // Meta owns all remaining front matter, including extension keys.
    #[serde(flatten)]
    pub meta: Meta,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DocFile {
    pub header: DocHeader,
    pub blocks: Vec<Block>,
    pub warnings: Vec<crate::Issue>,
    pub package: Option<PackageContents>,
}

/// Sidecars keyed by their exact ZIP path. Cloning a document for an edit
/// shares the immutable bytes, including files no block currently references.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PackageContents {
    pub files: BTreeMap<String, Arc<[u8]>>,
    pub(crate) manifest_extra: Extra,
    pub(crate) member_extra: BTreeMap<String, Extra>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Document {
    Doc(DocFile),
    Sheet(SheetFile),
    Slides(SlidesFile),
}

impl Document {
    pub fn package(&self) -> Option<&PackageContents> {
        match self {
            Self::Doc(d) => d.package.as_ref(),
            Self::Sheet(s) => s.package.as_ref(),
            Self::Slides(s) => s.package.as_ref(),
        }
    }

    pub(crate) fn package_slot(&mut self) -> &mut Option<PackageContents> {
        match self {
            Self::Doc(d) => &mut d.package,
            Self::Sheet(s) => &mut s.package,
            Self::Slides(s) => &mut s.package,
        }
    }

    /// Attach, replace or remove sidecars, preparing a text document for Package saving.
    pub fn package_mut(&mut self) -> &mut PackageContents {
        self.package_slot()
            .get_or_insert_with(PackageContents::default)
    }

    /// Preserve the source container when editing in place, including an empty Package.
    pub fn save_mode(&self) -> crate::SaveMode {
        if self.package().is_some() {
            crate::SaveMode::Package
        } else {
            crate::SaveMode::SingleText
        }
    }

    pub fn format(&self) -> Format {
        match self {
            Self::Doc(_) => Format::Jmd,
            Self::Sheet(_) => Format::Jsheet,
            Self::Slides(_) => Format::Jslide,
        }
    }
    pub fn id(&self) -> Id {
        match self {
            Self::Doc(d) => d.header.id,
            Self::Sheet(s) => s.id,
            Self::Slides(s) => s.id,
        }
    }
    pub fn meta(&self) -> &Meta {
        match self {
            Self::Doc(d) => &d.header.meta,
            Self::Sheet(s) => &s.meta,
            Self::Slides(s) => &s.meta,
        }
    }
    pub fn meta_mut(&mut self) -> &mut Meta {
        match self {
            Self::Doc(d) => &mut d.header.meta,
            Self::Sheet(s) => &mut s.meta,
            Self::Slides(s) => &mut s.meta,
        }
    }
    pub fn version(&self) -> &Version {
        match self {
            Self::Doc(d) => &d.header.format_version,
            Self::Sheet(s) => &s.format_version,
            Self::Slides(s) => &s.format_version,
        }
    }
    pub(crate) fn version_mut(&mut self) -> &mut Version {
        match self {
            Self::Doc(d) => &mut d.header.format_version,
            Self::Sheet(s) => &mut s.format_version,
            Self::Slides(s) => &mut s.format_version,
        }
    }
    pub(crate) fn warnings_mut(&mut self) -> &mut Vec<crate::Issue> {
        match self {
            Self::Doc(d) => &mut d.warnings,
            Self::Sheet(s) => &mut s.warnings,
            Self::Slides(s) => &mut s.warnings,
        }
    }
    pub fn warnings(&self) -> &[crate::Issue] {
        match self {
            Self::Doc(d) => &d.warnings,
            Self::Sheet(s) => &s.warnings,
            Self::Slides(s) => &s.warnings,
        }
    }
}

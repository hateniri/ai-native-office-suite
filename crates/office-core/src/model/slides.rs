use super::{Block, Extra, Format, Id, Meta, Version};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct SlidesFile {
    pub format: Format,
    pub format_version: Version,
    pub id: Id,
    pub meta: Meta,
    pub size: SlideSize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub theme: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub layouts: Vec<Layout>,
    pub slides: Vec<Slide>,
    #[serde(flatten)]
    pub extra: Extra,
    #[serde(skip)]
    pub warnings: Vec<crate::Issue>,
    #[serde(skip)]
    pub package: Option<super::PackageContents>,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct SlideSize {
    pub width: u32,
    pub height: u32,
    #[serde(flatten)]
    pub extra: Extra,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Layout {
    pub name: String,
    pub placeholders: Vec<Placeholder>,
    #[serde(flatten)]
    pub extra: Extra,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Placeholder {
    pub role: String,
    #[serde(rename = "box")]
    pub bounds: Bounds,
    #[serde(flatten)]
    pub extra: Extra,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Bounds {
    pub x: serde_json::Number,
    pub y: serde_json::Number,
    pub w: serde_json::Number,
    pub h: serde_json::Number,
    #[serde(flatten)]
    pub extra: Extra,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Slide {
    pub id: Id,
    pub layout: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub blocks: Vec<RoleBlocks>,
    pub notes: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes_blocks: Vec<Block>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hidden: Option<bool>,
    #[serde(flatten)]
    pub extra: Extra,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct RoleBlocks {
    pub role: String,
    pub items: Vec<Block>,
    #[serde(flatten)]
    pub extra: Extra,
}

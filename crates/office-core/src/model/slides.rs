use super::{Block, Extra, Format, Id, Meta, Version};
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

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

/// Shared typography in slide-local CSS pixels. Box coordinates use layout_reference().
#[derive(Clone, Copy, Debug, Serialize)]
pub struct SlideTypography {
    pub title: f32,
    pub cover_title: f32,
    pub body: f32,
    pub cover_body: f32,
    pub title_leading: f32,
    pub body_leading: f32,
    pub paragraph_gap: f32,
    pub list_indent: f32,
    pub item_gap: f32,
    pub flow_inset: f32,
    pub table_size: f32,
    pub cell_inline: f32,
    pub cell_block: f32,
    pub table_gap: f32,
}

pub const SLIDE_TYPE: SlideTypography = SlideTypography {
    title: 64.,
    cover_title: 96.,
    body: 44.,
    cover_body: 48.,
    title_leading: 1.3,
    body_leading: 1.6,
    paragraph_gap: 0.45,
    list_indent: 1.3,
    item_gap: 0.2,
    flow_inset: 0.04,
    table_size: 0.91,
    cell_inline: 0.5,
    cell_block: 0.25,
    table_gap: 0.3,
};

/// Results for the saved deck, in file order (one-based, including hidden pages).
#[derive(Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlidePdfCheck {
    pub overflow_slides: Vec<usize>,
    pub unplaced_content_slides: Vec<usize>,
}

/// Number of complete lines, table rows or images within a placeholder.
/// Both the preflight and the PDF compositor consume this result.
pub fn fitting_slide_items(bottoms: &[f32], height: f32) -> usize {
    bottoms.partition_point(|bottom| *bottom <= height)
}

/// Locate an image in this deck's validated package without opening external paths.
impl SlidesFile {
    pub fn image_asset<'a>(
        &'a self,
        block: &'a Block,
    ) -> Option<(&'a str, &'static str, &'a [u8])> {
        let Block::Known(b) = block else { return None };
        if b.kind != super::BlockKind::Image {
            return None;
        }
        let src = b.attrs.get("src")?.as_str()?;
        if !src.starts_with("assets/") {
            return None;
        }
        let data = self.package.as_ref()?.files.get(src)?;
        let media = match src.rsplit_once('.')?.1.to_ascii_lowercase().as_str() {
            "png" => "image/png",
            "jpg" | "jpeg" => "image/jpeg",
            "gif" => "image/gif",
            "webp" => "image/webp",
            _ => return None,
        };
        Some((src, media, data))
    }
}

impl SlideSize {
    /// Logical coordinate space of layout boxes (FORMAT_SPEC 5.2).
    pub fn layout_reference() -> Self {
        Self {
            width: 1920,
            height: 1080,
            extra: Extra::new(),
        }
    }
}

fn placeholder(role: &str, x: u32, y: u32, w: u32, h: u32) -> Placeholder {
    Placeholder {
        role: role.into(),
        bounds: Bounds {
            x: x.into(),
            y: y.into(),
            w: w.into(),
            h: h.into(),
            extra: Extra::new(),
        },
        extra: Extra::new(),
    }
}

/// Built-in layout boxes in the reference coordinate space. They never enter
/// the serialized deck, including when a file explicitly has an empty layouts list.
static STANDARD_LAYOUTS: LazyLock<Vec<Layout>> = LazyLock::new(|| {
    let heading = || placeholder("title", 96, 56, 1728, 152);
    [
        (
            "title",
            vec![
                placeholder("title", 160, 300, 1600, 260),
                placeholder("body", 160, 620, 1600, 300),
            ],
        ),
        (
            "title-and-body",
            vec![heading(), placeholder("body", 96, 248, 1728, 768)],
        ),
        (
            "two-column",
            vec![
                heading(),
                placeholder("left", 96, 248, 840, 768),
                placeholder("right", 984, 248, 840, 768),
            ],
        ),
        ("image-full", vec![placeholder("image", 0, 0, 1920, 1080)]),
        ("section", vec![placeholder("title", 160, 400, 1600, 280)]),
        ("blank", vec![]),
    ]
    .into_iter()
    .map(|(name, placeholders)| Layout {
        name: name.into(),
        placeholders,
        extra: Extra::new(),
    })
    .collect()
});

impl SlidesFile {
    /// A file's named layouts take precedence. An empty or omitted list uses
    /// all standard layouts; a named layout may itself have no placeholders.
    pub fn resolved_layouts(&self) -> impl Iterator<Item = &Layout> {
        self.layouts
            .iter()
            .chain(STANDARD_LAYOUTS.iter().filter(|standard| {
                !self
                    .layouts
                    .iter()
                    .any(|layout| layout.name == standard.name)
            }))
    }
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

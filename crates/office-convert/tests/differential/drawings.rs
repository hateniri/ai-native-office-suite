//! Resolve each embedded image through its containing drawing and worksheet.
use super::package::Package;
use super::{Element, Ns, Result, Sheet, Warning, a1, warning};
use office_convert::ir::{Anchor, Image, Marker};

fn marker(node: &Element) -> Result<Marker> {
    let number = |name| {
        node.child(name)
            .map(|e| e.text.trim().parse::<i64>())
            .transpose()
    };
    let col = number("col")?
        .filter(|n| (0..16_384).contains(n))
        .ok_or("invalid marker column")?;
    let row = number("row")?
        .filter(|n| (0..1_048_576).contains(n))
        .ok_or("invalid marker row")?;
    Ok(Marker {
        cell: a1(col as i32 + 1, row as i32 + 1),
        column_offset: number("colOff")?.unwrap_or_default(),
        row_offset: number("rowOff")?.unwrap_or_default(),
    })
}

fn pair(node: &Element, x: &str, y: &str) -> Result<[i64; 2]> {
    Ok([
        node.required(x)?.trim().parse()?,
        node.required(y)?.trim().parse()?,
    ])
}

fn embeds<'a>(node: &'a Element, ids: &mut Vec<&'a str>) {
    if node.ns == Ns::Art
        && node.name == "blip"
        && let Some(id) = &node.embed
    {
        ids.push(id);
    }
    for child in &node.children {
        embeds(child, ids);
    }
}

pub(super) fn read(
    pkg: &mut Package<'_>,
    worksheet: &Element,
    part: &str,
    sheet: &mut Sheet,
    warnings: &mut Vec<Warning>,
) -> Result<()> {
    for reference in worksheet.named("drawing") {
        let drawing = pkg.relation(
            part,
            reference.rel_id.as_deref().ok_or("missing drawing id")?,
        )?;
        if drawing.external || drawing.role() != Some("drawing") {
            return Err(format!("{part}: expected an internal drawing").into());
        }
        let root = pkg.xml(&drawing.target, Ns::Drawing, "wsDr")?;
        warnings.push(warning(
            "drawing",
            &drawing.target,
            "drawing geometry is not rendered",
        ));
        for node in root.children.iter().filter(|c| {
            c.ns == Ns::Drawing
                && matches!(
                    c.name.as_str(),
                    "oneCellAnchor" | "twoCellAnchor" | "absoluteAnchor"
                )
        }) {
            let anchor = Anchor {
                kind: node.name.clone(),
                from: node.child("from").map(marker).transpose()?,
                to: node.child("to").map(marker).transpose()?,
                position: node.child("pos").map(|p| pair(p, "x", "y")).transpose()?,
                extent: node.child("ext").map(|p| pair(p, "cx", "cy")).transpose()?,
            };
            let mut ids = Vec::new();
            embeds(node, &mut ids);
            for id in ids {
                let rel = pkg.relation(&drawing.target, id)?;
                if rel.external {
                    continue;
                }
                if rel.role() != Some("image") {
                    return Err(format!("{}#{id}: expected image", drawing.target).into());
                }
                sheet.images.push(Image {
                    sha256: pkg.image_hash(&rel.target)?,
                    part: rel.target,
                    anchor: anchor.clone(),
                });
            }
        }
    }
    Ok(())
}

use crate::ir::{Anchor, Image, Marker, Warning};
use crate::package::Package;
use crate::xml::{Event, Ns};
use crate::{Error, Result, sheet, uint};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::io::{self, Read, Seek};

#[derive(Default)]
struct Coordinates {
    col: Option<u32>,
    row: Option<u32>,
    col_off: i64,
    row_off: i64,
}

impl Coordinates {
    fn marker(&self) -> Result<Marker> {
        let col = self
            .col
            .ok_or_else(|| Error::new("drawing marker missing column"))?;
        let row = self
            .row
            .ok_or_else(|| Error::new("drawing marker missing row"))?;
        Ok(Marker {
            cell: sheet::marker(col, row)?,
            column_offset: self.col_off,
            row_offset: self.row_off,
        })
    }
}

fn emu(s: &str) -> Result<i64> {
    s.trim()
        .parse()
        .map_err(|_| Error::new("invalid drawing coordinate"))
}

pub(crate) fn images<R: Read + Seek>(
    pkg: &mut Package<R>,
    part: &str,
    hashes: &mut BTreeMap<String, String>,
    warnings: &mut Vec<Warning>,
) -> Result<Vec<Image>> {
    let mut anchor = Anchor::default();
    let mut point = Coordinates::default();
    let mut text = String::new();
    let mut embeds = Vec::new();
    let mut pictures = Vec::new();
    warnings.push(Warning::new(
        "drawing",
        part,
        "drawing geometry is not rendered",
    ));
    pkg.xml(part, |p, e| {
        p.root(Ns::Drawing, "wsDr")?;
        let leaf = p.leaf();
        let is_anchor = matches!(leaf, "twoCellAnchor" | "oneCellAnchor" | "absoluteAnchor")
            && p.is(Ns::Drawing, &["wsDr", leaf]);
        let direct = |name| p.is(Ns::Drawing, &["wsDr", &anchor.kind, name]);
        let coordinate = matches!(leaf, "row" | "col" | "rowOff" | "colOff")
            && ["from", "to"]
                .iter()
                .any(|side| p.is(Ns::Drawing, &["wsDr", &anchor.kind, side, leaf]));
        match e {
            Event::Start(_) if is_anchor => {
                anchor = Anchor {
                    kind: leaf.to_owned(),
                    ..Default::default()
                }
            }
            Event::Start(_) if direct("from") || direct("to") => point = Coordinates::default(),
            Event::Start(_) if coordinate => text.clear(),
            Event::Text(s) if coordinate => text.push_str(&s),
            Event::End if coordinate => match leaf {
                "row" => point.row = Some(uint(&text)?),
                "col" => point.col = Some(uint(&text)?),
                "rowOff" => point.row_off = emu(&text)?,
                "colOff" => point.col_off = emu(&text)?,
                _ => (),
            },
            Event::End if direct("from") => anchor.from = Some(point.marker()?),
            Event::End if direct("to") => anchor.to = Some(point.marker()?),
            Event::Start(a) if direct("ext") => {
                anchor.extent = Some([emu(a.req("cx")?)?, emu(a.req("cy")?)?])
            }
            Event::Start(a) if direct("pos") => {
                anchor.position = Some([emu(a.req("x")?)?, emu(a.req("y")?)?])
            }
            Event::Start(a) if p.ends(Ns::Art, &["blip"]) && !anchor.kind.is_empty() => {
                if let Some(id) = a.attr(Ns::Rel, "embed") {
                    embeds.push(id.to_owned());
                }
            }
            Event::End if is_anchor => {
                pictures.extend(embeds.drain(..).map(|id| (id, anchor.clone())));
                anchor = Anchor::default();
            }
            _ => (),
        }
        Ok(())
    })?;
    let mut images = Vec::new();
    for (id, anchor) in pictures {
        let rel = pkg.target(part, &id)?;
        if rel.external {
            continue;
        }
        if !rel.is("image") {
            return Err(Error::new("blip references a non-image").at(part));
        }
        let target = rel.target.clone();
        let sha256 = match hashes.get(&target) {
            Some(hash) => hash.clone(),
            None => {
                let hash = pkg.part(&target, |input| {
                    let mut digest = Sha256::new();
                    io::copy(input, &mut digest)?;
                    Ok(format!("{:x}", digest.finalize()))
                })?;
                hashes.insert(target.clone(), hash.clone());
                hash
            }
        };
        images.push(Image {
            part: target,
            sha256,
            anchor,
        });
    }
    Ok(images)
}

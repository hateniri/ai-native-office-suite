//! Resolve cell and base XFs against the component tables in this workbook.
use super::{Element, Ns, Result, Warning, flag, warning, xstring};
use office_convert::ir::{
    Alignment, CellFormat as Format, DiagonalDirection, Fill, Font, FontAttributes, Style,
};
use std::{collections::BTreeMap, rc::Rc};

fn selected(node: &Element, names: &[&str]) -> BTreeMap<String, String> {
    names
        .iter()
        .filter_map(|&k| node.attr(k).map(|v| (k.to_string(), v.to_string())))
        .collect()
}

fn color(node: &Element) -> BTreeMap<String, String> {
    selected(node, &["auto", "indexed", "rgb", "theme", "tint"])
}

fn font(node: &Element) -> Result<Font> {
    let value = |name| node.child(name).map(|e| e.required("val")).transpose();
    let on = |name| {
        node.child(name)
            .map_or(Ok(false), |e| flag(e.attr("val").unwrap_or("1")))
    };
    Ok(Font {
        name: value("name")?.map(xstring),
        size: value("sz")?.map(|s| s.trim().parse()).transpose()?,
        bold: on("b")?,
        italic: on("i")?,
        attributes: FontAttributes {
            color: node.child("color").map(color),
            underline: node
                .child("u")
                .map(|u| u.attr("val").unwrap_or("single").to_owned()),
            strike: node
                .child("strike")
                .map(|e| flag(e.attr("val").unwrap_or("1")))
                .transpose()?,
            family: value("family")?.map(|v| v.trim().parse()).transpose()?,
            charset: value("charset")?.map(|v| v.trim().parse()).transpose()?,
            scheme: value("scheme")?.map(str::to_owned),
        },
    })
}

fn fill(node: &Element) -> Fill {
    if let Some(p) = node.child("patternFill") {
        Fill {
            pattern: p.attr("patternType").map(str::to_owned),
            foreground: p.child("fgColor").map(color).unwrap_or_default(),
            background: p.child("bgColor").map(color).unwrap_or_default(),
        }
    } else {
        Fill {
            pattern: node
                .child("gradientFill")
                .map(|g| g.attr("type").unwrap_or("linear").into()),
            ..Fill::default()
        }
    }
}

fn alignment(node: &Element) -> Result<Alignment> {
    Ok(Alignment {
        horizontal: node.attr("horizontal").map(str::to_owned),
        wrap_text: flag(node.attr("wrapText").unwrap_or("0"))?,
        vertical: node.attr("vertical").map(str::to_owned),
        indent: node.parsed("indent")?,
    })
}

fn indexed<T: Default + Clone>(table: &[T], id: u32, name: &str) -> Result<T> {
    if table.is_empty() && id == 0 {
        return Ok(T::default());
    }
    table
        .get(id as usize)
        .cloned()
        .ok_or_else(|| format!("undefined {name} {id}").into())
}

pub(super) fn read(root: &Element, part: &str, warnings: &mut Vec<Warning>) -> Result<Vec<Format>> {
    // ISO/IEC 29500-1 §18.8.30, Japanese for locale-dependent IDs. Explicit codes take precedence.
    let mut codes = BTreeMap::new();
    for line in include_str!("builtin-formats.tsv").lines() {
        let (id, code) = line.split_once('\t').ok_or("bad built-in format table")?;
        codes.insert(id.parse::<u32>()?, Rc::<str>::from(code));
    }
    for fmt in root.group("numFmts", "numFmt") {
        codes.insert(
            fmt.required("numFmtId")?.trim().parse()?,
            xstring(fmt.required("formatCode")?).into(),
        );
    }
    let fonts = root
        .group("fonts", "font")
        .map(font)
        .collect::<Result<Vec<_>>>()?;
    let fills: Vec<_> = root.group("fills", "fill").map(fill).collect();
    let mut borders = Vec::new();
    for b in root.group("borders", "border") {
        let edges: BTreeMap<_, _> = b
            .children
            .iter()
            .filter(|e| e.ns == Ns::Sheet)
            .filter_map(|e| Some((e.name.clone(), e.attr("style")?.to_owned())))
            .collect();
        let direction = match (
            flag(b.attr("diagonalUp").unwrap_or("0"))?,
            flag(b.attr("diagonalDown").unwrap_or("0"))?,
        ) {
            (true, true) => Some(DiagonalDirection::Both),
            (true, false) => Some(DiagonalDirection::Up),
            (false, true) => Some(DiagonalDirection::Down),
            (false, false) => None,
        };
        borders.push((edges, direction));
    }
    let bases: Vec<_> = root.group("cellStyleXfs", "xf").collect();
    let mut formats = Vec::new();
    for (i, xf) in root.group("cellXfs", "xf").enumerate() {
        let base = xf
            .parsed::<usize>("xfId")?
            .and_then(|id| bases.get(id).copied());
        let records = std::iter::once(xf).chain(base);
        let component = |id: &str, apply: &str| -> Result<u32> {
            for record in records.clone() {
                if let Some(value) = record.attr(id)
                    && flag(record.attr(apply).unwrap_or("true"))?
                {
                    return Ok(value.trim().parse()?);
                }
            }
            Ok(0)
        };
        let child = |name, apply| -> Result<Option<&Element>> {
            for record in records.clone() {
                if let Some(node) = record.child(name)
                    && flag(record.attr(apply).unwrap_or("true"))?
                {
                    return Ok(Some(node));
                }
            }
            Ok(None)
        };
        let placement = child("alignment", "applyAlignment")?;
        let (borders, diagonal_direction) =
            indexed(&borders, component("borderId", "applyBorder")?, "border")?;
        let num = component("numFmtId", "applyNumberFormat")?;
        let number_format = codes.get(&num).cloned().unwrap_or_else(|| {
            warnings.push(warning(
                "unknown_number_format",
                format!("{part}#cellXfs/{i}"),
                format!("unknown numFmtId {num}"),
            ));
            "General".into()
        });
        formats.push(Format {
            style: Rc::new(Style {
                borders,
                diagonal_direction,
                alignment: placement.map(alignment).transpose()?.unwrap_or_default(),
                font: indexed(&fonts, component("fontId", "applyFont")?, "font")?,
                fill: indexed(&fills, component("fillId", "applyFill")?, "fill")?,
            }),
            number_format,
            additional_alignment: placement
                .map(|a| selected(a, &["shrinkToFit", "textRotation"]))
                .unwrap_or_default(),
            protection: child("protection", "applyProtection")?
                .map(|p| selected(p, &["hidden", "locked"])),
        });
    }
    if formats.is_empty() {
        formats.push(Format::default());
    }
    Ok(formats)
}

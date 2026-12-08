use crate::ir::{Alignment, CellFormat, DiagonalDirection, Fill, Font, Style, Warning};
use crate::xml::{Attrs, Event, Ns, Path};
use crate::{Error, Result, number, strings, uint};
use std::{collections::BTreeMap, rc::Rc};

fn attributes(a: &Attrs, keys: &[&str]) -> BTreeMap<String, String> {
    keys.iter()
        .filter_map(|&k| Some((k.to_owned(), a.get(k)?.to_owned())))
        .collect()
}

const COLOR_KEYS: &[&str] = &["rgb", "theme", "indexed", "auto", "tint"];

#[derive(Default)]
struct Xf {
    parent: Option<u32>,
    num: Option<u32>,
    font: Option<u32>,
    fill: Option<u32>,
    border: Option<u32>,
    alignment: Option<Alignment>,
    apply_alignment: bool,
    additional_alignment: BTreeMap<String, String>,
    protection: Option<BTreeMap<String, String>>,
    apply_protection: bool,
}

impl Xf {
    fn read(a: &Attrs) -> Result<Self> {
        let id = |name: &str| a.get(name).map(uint).transpose();
        let applied = |flag, name| {
            if a.flag(flag, true)? {
                id(name)
            } else {
                Ok(None)
            }
        };
        Ok(Self {
            parent: id("xfId")?,
            num: applied("applyNumberFormat", "numFmtId")?,
            font: applied("applyFont", "fontId")?,
            fill: applied("applyFill", "fillId")?,
            border: applied("applyBorder", "borderId")?,
            apply_alignment: a.flag("applyAlignment", true)?,
            apply_protection: a.flag("applyProtection", true)?,
            ..Default::default()
        })
    }
}

#[derive(Default)]
pub(crate) struct Styles {
    formats: BTreeMap<u32, String>,
    fonts: Vec<Font>,
    fills: Vec<Fill>,
    borders: Vec<Border>,
    bases: Vec<Xf>,
    cells: Vec<Xf>,
}

#[derive(Clone, Default)]
struct Border {
    edges: BTreeMap<String, String>,
    diagonal_direction: Option<DiagonalDirection>,
}

impl Styles {
    pub fn visit(&mut self, p: &Path, event: Event) -> Result<()> {
        p.root(Ns::Sheet, "styleSheet")?;
        let Event::Start(a) = event else {
            return Ok(());
        };
        let leaf = p.leaf();
        if p.is(Ns::Sheet, &["styleSheet", "numFmts", "numFmt"]) {
            self.formats.insert(
                uint(a.req("numFmtId")?)?,
                strings::unescape(a.req("formatCode")?),
            );
        } else if p.is(Ns::Sheet, &["styleSheet", "fonts", "font"]) {
            self.fonts.push(Font::default());
        } else if p.is(Ns::Sheet, &["styleSheet", "fonts", "font", leaf]) {
            let font = self
                .fonts
                .last_mut()
                .ok_or_else(|| Error::new("missing font"))?;
            match leaf {
                "name" => font.name = Some(strings::unescape(a.req("val")?)),
                "sz" => font.size = Some(number(a.req("val")?)?),
                "b" => font.bold = a.flag("val", true)?,
                "i" => font.italic = a.flag("val", true)?,
                "color" => font.attributes.color = Some(attributes(&a, COLOR_KEYS)),
                "u" => font.attributes.underline = Some(a.get("val").unwrap_or("single").into()),
                "strike" => font.attributes.strike = Some(a.flag("val", true)?),
                "family" => font.attributes.family = Some(uint(a.req("val")?)?),
                "charset" => font.attributes.charset = Some(uint(a.req("val")?)?),
                "scheme" => font.attributes.scheme = Some(a.req("val")?.into()),
                _ => (),
            }
        } else if p.is(Ns::Sheet, &["styleSheet", "fills", "fill"]) {
            self.fills.push(Fill::default());
        } else if p.is(Ns::Sheet, &["styleSheet", "fills", "fill", "patternFill"]) {
            if let Some(fill) = self.fills.last_mut() {
                fill.pattern = a.get("patternType").map(String::from);
            }
        } else if p.is(Ns::Sheet, &["styleSheet", "fills", "fill", "gradientFill"]) {
            if let Some(fill) = self.fills.last_mut() {
                fill.pattern = Some(a.get("type").unwrap_or("linear").into());
            }
        } else if p.is(
            Ns::Sheet,
            &["styleSheet", "fills", "fill", "patternFill", leaf],
        ) {
            let fill = self
                .fills
                .last_mut()
                .ok_or_else(|| Error::new("missing fill"))?;
            let color = match leaf {
                "fgColor" => &mut fill.foreground,
                "bgColor" => &mut fill.background,
                _ => return Ok(()),
            };
            color.extend(attributes(&a, COLOR_KEYS));
        } else if p.is(Ns::Sheet, &["styleSheet", "borders", "border"]) {
            let diagonal_direction =
                match (a.flag("diagonalUp", false)?, a.flag("diagonalDown", false)?) {
                    (true, true) => Some(DiagonalDirection::Both),
                    (true, false) => Some(DiagonalDirection::Up),
                    (false, true) => Some(DiagonalDirection::Down),
                    (false, false) => None,
                };
            self.borders.push(Border {
                diagonal_direction,
                ..Default::default()
            });
        } else if p.is(Ns::Sheet, &["styleSheet", "borders", "border", leaf]) {
            if let Some(line) = a.get("style")
                && let Some(border) = self.borders.last_mut()
            {
                border.edges.insert(leaf.to_owned(), line.to_owned());
            }
        } else {
            for (group, xfs) in [
                ("cellXfs", &mut self.cells),
                ("cellStyleXfs", &mut self.bases),
            ] {
                if p.is(Ns::Sheet, &["styleSheet", group, "xf"]) {
                    xfs.push(Xf::read(&a)?);
                } else if p.is(Ns::Sheet, &["styleSheet", group, "xf", "alignment"])
                    && let Some(xf) = xfs.last_mut().filter(|x| x.apply_alignment)
                {
                    xf.alignment = Some(Alignment {
                        horizontal: a.get("horizontal").map(String::from),
                        wrap_text: a.flag("wrapText", false)?,
                        vertical: a.get("vertical").map(String::from),
                        indent: a.get("indent").map(uint).transpose()?,
                    });
                    xf.additional_alignment = attributes(&a, &["textRotation", "shrinkToFit"]);
                } else if p.is(Ns::Sheet, &["styleSheet", group, "xf", "protection"])
                    && let Some(xf) = xfs.last_mut().filter(|x| x.apply_protection)
                {
                    xf.protection = Some(attributes(&a, &["locked", "hidden"]));
                }
            }
        }
        Ok(())
    }

    pub fn finish(self, part: &str, warnings: &mut Vec<Warning>) -> Result<Vec<CellFormat>> {
        fn component<T: Default + Clone>(items: &[T], id: Option<u32>, group: &str) -> Result<T> {
            let id = id.unwrap_or(0);
            if id == 0 && items.is_empty() {
                return Ok(T::default());
            }
            items
                .get(id as usize)
                .cloned()
                .ok_or_else(|| Error::new(format!("undefined {group} {id}")))
        }
        let mut result = Vec::new();
        for (i, xf) in self.cells.iter().enumerate() {
            let base = match xf.parent {
                Some(id) if id != 0 || !self.bases.is_empty() => Some(
                    self.bases
                        .get(id as usize)
                        .ok_or_else(|| Error::new(format!("undefined base xf {id}")))?,
                ),
                _ => None,
            };
            let id = xf.num.or_else(|| base.and_then(|b| b.num)).unwrap_or(0);
            let code = self
                .formats
                .get(&id)
                .map(String::as_str)
                .or_else(|| builtin(id))
                .unwrap_or_else(|| {
                    warnings.push(Warning::new(
                        "unknown_number_format",
                        &format!("{part}#cellXfs/{i}"),
                        format!("unknown numFmtId {id}"),
                    ));
                    "General"
                });
            let border = component(
                &self.borders,
                xf.border.or_else(|| base.and_then(|b| b.border)),
                "border",
            )?;
            let alignment_xf = Some(xf).filter(|x| x.alignment.is_some()).or(base);
            result.push(CellFormat {
                number_format: code.into(),
                additional_alignment: alignment_xf
                    .map(|x| x.additional_alignment.clone())
                    .unwrap_or_default(),
                protection: xf
                    .protection
                    .as_ref()
                    .or_else(|| base.and_then(|x| x.protection.as_ref()))
                    .cloned(),
                style: Rc::new(Style {
                    font: component(
                        &self.fonts,
                        xf.font.or_else(|| base.and_then(|b| b.font)),
                        "font",
                    )?,
                    fill: component(
                        &self.fills,
                        xf.fill.or_else(|| base.and_then(|b| b.fill)),
                        "fill",
                    )?,
                    borders: border.edges,
                    diagonal_direction: border.diagonal_direction,
                    alignment: alignment_xf
                        .and_then(|x| x.alignment.clone())
                        .unwrap_or_default(),
                }),
            });
        }
        if result.is_empty() {
            result.push(CellFormat::default());
        }
        Ok(result)
    }
}

// Locale-dependent East Asian built-ins use Japanese spellings for this converter.
fn builtin(id: u32) -> Option<&'static str> {
    Some(match id {
        0 => "General",
        1 => "0",
        2 => "0.00",
        3 => "#,##0",
        4 => "#,##0.00",
        5 => r##""$"#,##0_);("$"#,##0)"##,
        6 => r##""$"#,##0_);[Red]("$"#,##0)"##,
        7 => r##""$"#,##0.00_);("$"#,##0.00)"##,
        8 => r##""$"#,##0.00_);[Red]("$"#,##0.00)"##,
        9 => "0%",
        10 => "0.00%",
        11 => "0.00E+00",
        12 => "# ?/?",
        13 => "# ??/??",
        14 => "mm-dd-yy",
        15 => "d-mmm-yy",
        16 => "d-mmm",
        17 => "mmm-yy",
        18 => "h:mm AM/PM",
        19 => "h:mm:ss AM/PM",
        20 => "h:mm",
        21 => "h:mm:ss",
        22 => "m/d/yy h:mm",
        27 | 36 | 50 | 57 => "[$-411]ge.m.d",
        28 | 29 | 51 | 54 | 58 => r#"[$-411]ggge"年"m"月"d"日""#,
        30 => "m/d/yy",
        31 => r#"yyyy"年"m"月"d"日""#,
        32 => r#"h"時"mm"分""#,
        33 => r#"h"時"mm"分"ss"秒""#,
        34 | 52 | 55 => r#"yyyy"年"m"月""#,
        35 | 53 | 56 => r#"m"月"d"日""#,
        37 => "#,##0 ;(#,##0)",
        38 => "#,##0 ;[Red](#,##0)",
        39 => "#,##0.00;(#,##0.00)",
        40 => "#,##0.00;[Red](#,##0.00)",
        41 => r#"_(* #,##0_);_(* (#,##0);_(* "-"_);_(@_)"#,
        42 => r#"_("$"* #,##0_);_("$"* (#,##0);_("$"* "-"_);_(@_)"#,
        43 => r#"_(* #,##0.00_);_(* (#,##0.00);_(* "-"??_);_(@_)"#,
        44 => r#"_("$"* #,##0.00_);_("$"* (#,##0.00);_("$"* "-"??_);_(@_)"#,
        45 => "mm:ss",
        46 => "[h]:mm:ss",
        47 => "mmss.0",
        48 => "##0.0E+0",
        49 => "@",
        _ => return None,
    })
}

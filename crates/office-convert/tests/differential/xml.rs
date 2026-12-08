//! A quick-xml tree for one pinned test part at a time. All OOXML lookups use expanded names.
use super::Result;
use quick_xml::events::Event;
use quick_xml::name::{Namespace, ResolveResult};
use quick_xml::{NsReader, XmlVersion};
use std::collections::BTreeMap;
use std::io::BufRead;

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Ns {
    Sheet,
    Package,
    Types,
    OfficeRel,
    Drawing,
    Art,
    Other,
}

fn namespace(resolved: ResolveResult<'_>) -> Result<Ns> {
    let uri = Option::<Namespace>::try_from(resolved)?;
    Ok(match uri.as_ref().map(|ns| ns.as_ref()) {
        Some(
            b"http://schemas.openxmlformats.org/spreadsheetml/2006/main"
            | b"http://purl.oclc.org/ooxml/spreadsheetml/main",
        ) => Ns::Sheet,
        Some(
            b"http://schemas.openxmlformats.org/package/2006/relationships"
            | b"http://purl.oclc.org/ooxml/package/relationships",
        ) => Ns::Package,
        Some(
            b"http://schemas.openxmlformats.org/package/2006/content-types"
            | b"http://purl.oclc.org/ooxml/package/content-types",
        ) => Ns::Types,
        Some(
            b"http://schemas.openxmlformats.org/officeDocument/2006/relationships"
            | b"http://purl.oclc.org/ooxml/officeDocument/relationships",
        ) => Ns::OfficeRel,
        Some(
            b"http://schemas.openxmlformats.org/drawingml/2006/spreadsheetDrawing"
            | b"http://purl.oclc.org/ooxml/drawingml/spreadsheetDrawing",
        ) => Ns::Drawing,
        Some(
            b"http://schemas.openxmlformats.org/drawingml/2006/main"
            | b"http://purl.oclc.org/ooxml/drawingml/main",
        ) => Ns::Art,
        _ => Ns::Other,
    })
}

pub struct Element {
    pub ns: Ns,
    pub name: String,
    attrs: BTreeMap<String, String>,
    pub rel_id: Option<String>,
    pub embed: Option<String>,
    pub children: Vec<Element>,
    pub text: String,
}

impl Element {
    pub fn attr(&self, name: &str) -> Option<&str> {
        self.attrs.get(name).map(String::as_str)
    }

    pub fn parsed<T: std::str::FromStr>(&self, name: &str) -> Result<Option<T>>
    where
        T::Err: std::fmt::Display,
    {
        self.attr(name)
            .map(|raw| {
                raw.trim()
                    .parse()
                    .map_err(|e| format!("{}@{name}={raw:?}: {e}", self.name).into())
            })
            .transpose()
    }

    pub fn required(&self, name: &str) -> Result<&str> {
        self.attr(name)
            .ok_or_else(|| format!("missing {}@{name}", self.name).into())
    }

    pub fn named(&self, name: &str) -> impl Iterator<Item = &Element> {
        self.children
            .iter()
            .filter(move |e| e.ns == self.ns && e.name == name)
    }

    pub fn child(&self, name: &str) -> Option<&Element> {
        self.named(name).next()
    }

    pub fn group(&self, group: &str, name: &str) -> impl Iterator<Item = &Element> {
        self.named(group).flat_map(move |parent| parent.named(name))
    }
}

pub fn parse(input: impl BufRead) -> Result<Element> {
    let mut reader = NsReader::from_reader(input);
    reader.config_mut().expand_empty_elements = true;
    let mut stack: Vec<Element> = Vec::new();
    let mut root = None;
    let mut buf = Vec::new();
    loop {
        match reader.read_event_into(&mut buf)? {
            Event::Start(start) => {
                let (ns, local) = reader.resolver().resolve_element(start.name());
                let mut node = Element {
                    ns: namespace(ns)?,
                    name: std::str::from_utf8(local.as_ref())?.into(),
                    attrs: BTreeMap::new(),
                    rel_id: None,
                    embed: None,
                    children: Vec::new(),
                    text: String::new(),
                };
                for item in start.attributes() {
                    let a = item?;
                    let (ns, key) = reader.resolver().resolve_attribute(a.key);
                    if ns == ResolveResult::Unbound {
                        node.attrs.insert(
                            std::str::from_utf8(key.as_ref())?.into(),
                            a.normalized_value(XmlVersion::Implicit1_0)?.into_owned(),
                        );
                    } else if namespace(ns)? == Ns::OfficeRel {
                        let attr = match key.as_ref() {
                            b"id" => &mut node.rel_id,
                            b"embed" => &mut node.embed,
                            _ => continue,
                        };
                        *attr = Some(a.normalized_value(XmlVersion::Implicit1_0)?.into_owned());
                    }
                }
                stack.push(node);
            }
            Event::End(_) => {
                let node = stack.pop().ok_or("unexpected end tag")?;
                if let Some(parent) = stack.last_mut() {
                    parent.children.push(node);
                } else if root.replace(node).is_some() {
                    return Err("multiple XML roots".into());
                }
            }
            Event::Text(t) => {
                if let Some(node) = stack.last_mut() {
                    node.text.push_str(&t.xml10_content()?);
                }
            }
            Event::CData(t) => stack
                .last_mut()
                .ok_or("CDATA outside root")?
                .text
                .push_str(&t.xml10_content()?),
            Event::GeneralRef(r) => {
                let text = &mut stack.last_mut().ok_or("reference outside root")?.text;
                if let Some(c) = r.resolve_char_ref()? {
                    text.push(c);
                } else {
                    text.push_str(
                        quick_xml::escape::resolve_predefined_entity(&r.decode()?)
                            .ok_or("unknown XML entity")?,
                    );
                }
            }
            Event::DocType(_) => return Err("DTD is unsupported".into()),
            Event::Decl(d) => {
                if let Some(enc) = d.encoding().transpose()?
                    && !enc.eq_ignore_ascii_case(b"UTF-8")
                {
                    return Err("expected UTF-8 XML".into());
                }
            }
            Event::Eof if stack.is_empty() => return root.ok_or_else(|| "missing XML root".into()),
            Event::Eof => return Err("unclosed XML element".into()),
            _ => {}
        }
        buf.clear();
    }
}

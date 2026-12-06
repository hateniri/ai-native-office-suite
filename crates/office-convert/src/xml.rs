//! Small namespace-aware SAX reader. Only the open element stack and one token are retained.
use crate::{Error, Result, boolean, ir::Warning};
use std::collections::BTreeSet;
use std::io::{BufRead, BufReader, Read};
use std::rc::Rc;

const TOKEN_LIMIT: usize = 8 * 1024 * 1024;
const MAX_DEPTH: usize = 256;
const XML_URI: &str = "http://www.w3.org/XML/1998/namespace";
const XMLNS_URI: &str = "http://www.w3.org/2000/xmlns/";

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) enum Ns {
    None,
    Sheet,
    Rel,
    PackageRel,
    Types,
    Drawing,
    Art,
    Xml,
    Other(Rc<str>),
}

impl Ns {
    fn uri(uri: &str) -> Self {
        match uri {
            "" => Self::None,
            XML_URI => Self::Xml,
            "http://schemas.openxmlformats.org/spreadsheetml/2006/main"
            | "http://purl.oclc.org/ooxml/spreadsheetml/main" => Self::Sheet,
            "http://schemas.openxmlformats.org/officeDocument/2006/relationships"
            | "http://purl.oclc.org/ooxml/officeDocument/relationships" => Self::Rel,
            "http://schemas.openxmlformats.org/package/2006/relationships"
            | "http://purl.oclc.org/ooxml/package/relationships" => Self::PackageRel,
            "http://schemas.openxmlformats.org/package/2006/content-types"
            | "http://purl.oclc.org/ooxml/package/content-types" => Self::Types,
            "http://schemas.openxmlformats.org/drawingml/2006/spreadsheetDrawing"
            | "http://purl.oclc.org/ooxml/drawingml/spreadsheetDrawing" => Self::Drawing,
            "http://schemas.openxmlformats.org/drawingml/2006/main"
            | "http://purl.oclc.org/ooxml/drawingml/main" => Self::Art,
            _ => Self::Other(uri.into()),
        }
    }
}

struct Element {
    raw: String,
    ns: Ns,
    binding_start: usize,
}

impl Element {
    fn local(&self) -> &str {
        self.raw.rsplit(':').next().unwrap_or_default()
    }
}

#[derive(Default)]
pub(crate) struct Path(Vec<Element>);

impl Path {
    pub fn is(&self, ns: Ns, names: &[&str]) -> bool {
        self.0.len() == names.len() && self.ends(ns, names)
    }

    pub fn ends(&self, ns: Ns, names: &[&str]) -> bool {
        self.0.len() >= names.len()
            && self
                .0
                .iter()
                .rev()
                .zip(names.iter().rev())
                .all(|(e, name)| e.ns == ns && e.local() == *name)
    }

    pub fn leaf(&self) -> &str {
        self.0.last().map_or("", Element::local)
    }

    pub fn root(&self, ns: Ns, name: &str) -> Result<()> {
        if self.0.len() == 1 && !self.is(ns, &[name]) {
            return Err(Error::new(format!("expected root element {name}")));
        }
        Ok(())
    }
}

#[derive(Default)]
pub(crate) struct Attrs(Vec<(Ns, String, String)>);

impl Attrs {
    pub fn attr(&self, ns: Ns, key: &str) -> Option<&str> {
        self.0
            .iter()
            .find(|(n, k, _)| *n == ns && k == key)
            .map(|(_, _, v)| v.as_str())
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.attr(Ns::None, key)
    }
    pub fn req(&self, key: &str) -> Result<&str> {
        self.get(key)
            .ok_or_else(|| Error::new(format!("missing attribute {key}")))
    }
    pub fn rel(&self, key: &str) -> Result<&str> {
        self.attr(Ns::Rel, key)
            .ok_or_else(|| Error::new(format!("missing relationship attribute {key}")))
    }
    pub fn flag(&self, key: &str, default: bool) -> Result<bool> {
        self.get(key).map(boolean).unwrap_or(Ok(default))
    }
}

pub(crate) enum Event {
    Start(Attrs),
    Text(String),
    End,
}

fn xml_char(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\r' | '\u{20}'..='\u{d7ff}' | '\u{e000}'..='\u{fffd}' | '\u{10000}'..='\u{10ffff}')
}

fn decode(raw: &str, attribute: bool) -> Result<String> {
    let mut out = String::new();
    let mut parts = raw.split('&');
    let literal = |s: &str| {
        if attribute {
            s.replace(['\n', '\t'], " ")
        } else {
            s.to_owned()
        }
    };
    out.push_str(&literal(parts.next().unwrap_or_default()));
    for tail in parts {
        let (entity, rest) = tail
            .split_once(';')
            .ok_or_else(|| Error::new("unterminated XML entity"))?;
        let c = match entity {
            "lt" => '<',
            "gt" => '>',
            "amp" => '&',
            "apos" => '\'',
            "quot" => '"',
            _ => {
                let (digits, base) = if let Some(n) = entity.strip_prefix("#x") {
                    (n, 16)
                } else if let Some(n) = entity.strip_prefix('#') {
                    (n, 10)
                } else {
                    return Err(Error::new("external or undeclared XML entity"));
                };
                u32::from_str_radix(digits, base)
                    .ok()
                    .and_then(char::from_u32)
                    .filter(|&c| xml_char(c))
                    .ok_or_else(|| Error::new("invalid XML character reference"))?
            }
        };
        out.push(c);
        out.push_str(&literal(rest));
    }
    Ok(out)
}

fn name_start(c: char) -> bool {
    matches!(c, '_' | 'A'..='Z' | 'a'..='z' | '\u{c0}'..='\u{d6}' | '\u{d8}'..='\u{f6}' |
        '\u{f8}'..='\u{2ff}' | '\u{370}'..='\u{37d}' | '\u{37f}'..='\u{1fff}' |
        '\u{200c}'..='\u{200d}' | '\u{2070}'..='\u{218f}' | '\u{2c00}'..='\u{2fef}' |
        '\u{3001}'..='\u{d7ff}' | '\u{f900}'..='\u{fdcf}' | '\u{fdf0}'..='\u{fffd}' | '\u{10000}'..='\u{effff}')
}

fn valid_name(name: &str) -> bool {
    let mut parts = name.split(':');
    let valid = |part: &str| {
        let mut chars = part.chars();
        chars.next().is_some_and(name_start)
            && chars.all(|c| {
                name_start(c)
                    || matches!(c,
            '0'..='9' | '-' | '.' | '\u{b7}' | '\u{300}'..='\u{36f}' | '\u{203f}'..='\u{2040}')
            })
    };
    parts.next().is_some_and(valid) && parts.next().is_none_or(valid) && parts.next().is_none()
}

fn whitespace(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\r' | '\n')
}

fn attributes(mut rest: &str) -> Result<Vec<(&str, String)>> {
    let mut attrs = Vec::new();
    let mut seen = BTreeSet::new();
    while !rest.is_empty() {
        if !rest.starts_with(whitespace) {
            return Err(Error::new("expected space before attribute"));
        }
        rest = rest.trim_start_matches(whitespace);
        if rest.is_empty() {
            break;
        }
        let end = rest
            .find(|c| c == '=' || whitespace(c))
            .ok_or_else(|| Error::new("attribute without value"))?;
        let key = &rest[..end];
        if !valid_name(key) || !seen.insert(key) {
            return Err(Error::new("invalid or duplicate XML attribute"));
        }
        rest = rest[end..]
            .trim_start_matches(whitespace)
            .strip_prefix('=')
            .ok_or_else(|| Error::new("expected '='"))?
            .trim_start_matches(whitespace);
        let quote = rest
            .chars()
            .next()
            .filter(|q| matches!(q, '\'' | '"'))
            .ok_or_else(|| Error::new("unquoted attribute"))?;
        let (value, tail) = rest[1..]
            .split_once(quote)
            .ok_or_else(|| Error::new("unclosed attribute"))?;
        if value.contains('<') {
            return Err(Error::new("unexpected '<' in attribute"));
        }
        attrs.push((key, decode(value, true)?));
        rest = tail;
    }
    Ok(attrs)
}

struct Reader<R: Read> {
    bytes: BufReader<R>,
    offset: u64,
    path: Path,
    bindings: Vec<(String, Ns)>,
}

impl<R: Read> Reader<R> {
    fn peek(&mut self) -> Result<Option<u8>> {
        Ok(self.bytes.fill_buf()?.first().copied())
    }
    fn next(&mut self) -> Result<Option<u8>> {
        let b = self.peek()?;
        if b.is_some() {
            self.bytes.consume(1);
            self.offset += 1;
        }
        Ok(b)
    }
    fn byte(&mut self) -> Result<u8> {
        self.next()?
            .ok_or_else(|| Error::new("unexpected end of XML"))
    }
    fn expect(&mut self, bytes: &[u8]) -> Result<()> {
        for &b in bytes {
            if self.byte()? != b {
                return Err(Error::new("invalid XML markup"));
            }
        }
        Ok(())
    }

    fn until(&mut self, end: &[u8]) -> Result<String> {
        let mut data = Vec::new();
        let delimiter = end[end.len() - 1];
        loop {
            let remaining = TOKEN_LIMIT + end.len() - data.len();
            let read = self
                .bytes
                .by_ref()
                .take(remaining as u64)
                .read_until(delimiter, &mut data)?;
            self.offset += read as u64;
            if data.ends_with(end) {
                data.truncate(data.len() - end.len());
                return xml_text(data);
            }
            if read == remaining {
                return Err(Error::new("XML token too large"));
            }
            if read == 0 {
                return Err(Error::new("unexpected end of XML"));
            }
        }
    }

    fn namespace(&self, raw: &str, attribute: bool) -> Result<Ns> {
        let prefix = raw.split_once(':').map(|(p, _)| p);
        if prefix == Some("xml") {
            return Ok(Ns::Xml);
        }
        if prefix.is_none() && attribute {
            return Ok(Ns::None);
        }
        let key = prefix.unwrap_or("");
        match self.bindings.iter().rev().find(|(p, _)| p == key) {
            Some((_, ns)) => Ok(ns.clone()),
            None if key.is_empty() => Ok(Ns::None),
            _ => Err(Error::new(format!("unbound namespace prefix {key}"))),
        }
    }

    fn open(&mut self, first: u8) -> Result<(Attrs, bool)> {
        let mut data = vec![first];
        let mut quote = None;
        loop {
            let b = self.byte()?;
            match b {
                b'>' if quote.is_none() => break,
                b'\'' | b'"' if quote.is_none() => quote = Some(b),
                b if quote == Some(b) => quote = None,
                _ => (),
            }
            data.push(b);
            if data.len() > TOKEN_LIMIT {
                return Err(Error::new("XML tag too large"));
            }
        }
        let tag = xml_text(data)?;
        let empty = tag.ends_with('/');
        let tag = tag.strip_suffix('/').unwrap_or(&tag);
        let cut = tag.find(whitespace).unwrap_or(tag.len());
        let raw = &tag[..cut];
        if !valid_name(raw) || self.path.0.len() >= MAX_DEPTH {
            return Err(Error::new("invalid element name or nesting depth"));
        }
        let attrs = attributes(&tag[cut..])?;
        let binding_start = self.bindings.len();
        fn prefix(key: &str) -> Option<&str> {
            if key == "xmlns" {
                Some("")
            } else {
                key.strip_prefix("xmlns:")
            }
        }
        for (key, uri) in &attrs {
            if let Some(p) = prefix(key) {
                if (p == "xml") != (uri == XML_URI)
                    || p == "xmlns"
                    || uri == XMLNS_URI
                    || (!p.is_empty() && uri.is_empty())
                {
                    return Err(Error::new("invalid namespace declaration"));
                }
                self.bindings.push((p.into(), Ns::uri(uri)));
            }
        }
        let mut expanded = Attrs::default();
        let mut names = BTreeSet::new();
        for (key, value) in attrs {
            if prefix(key).is_some() {
                continue;
            }
            let ns = self.namespace(key, true)?;
            let local = key.rsplit(':').next().unwrap_or(key);
            if !names.insert((ns.clone(), local)) {
                return Err(Error::new("duplicate namespaced attribute"));
            }
            expanded.0.push((ns, local.into(), value));
        }
        let ns = self.namespace(raw, false)?;
        self.path.0.push(Element {
            raw: raw.into(),
            ns,
            binding_start,
        });
        Ok((expanded, empty))
    }

    fn close(&mut self, raw: &str) -> Result<()> {
        let elem = self
            .path
            .0
            .last()
            .ok_or_else(|| Error::new("unexpected closing tag"))?;
        if elem.raw != raw {
            return Err(Error::new(format!(
                "unexpected </{raw}>, expected </{}>",
                elem.raw
            )));
        }
        Ok(())
    }

    fn pop(&mut self) {
        if let Some(e) = self.path.0.pop() {
            self.bindings.truncate(e.binding_start);
        }
    }

    fn document(
        &mut self,
        part: &str,
        mut visit: impl FnMut(&Path, Event) -> Result<()>,
    ) -> Result<()> {
        if matches!(self.peek()?, Some(0xef)) {
            self.expect(&[0xef, 0xbb, 0xbf])?;
        }
        if matches!(self.peek()?, Some(0xff | 0xfe | 0)) {
            return Err(encoding_error(part, "UTF-16/32"));
        }
        let mut seen_root = false;
        let mut first = true;
        while let Some(b) = self.next()? {
            if b != b'<' {
                let mut data = vec![b];
                while !matches!(self.peek()?, Some(b'<') | None) {
                    data.push(self.byte()?);
                    if data.len() > TOKEN_LIMIT {
                        return Err(Error::new("XML text too large"));
                    }
                }
                let text = xml_text(data)?;
                if self.path.0.is_empty() {
                    if !text.chars().all(whitespace) {
                        return Err(Error::new("text outside root element"));
                    }
                } else {
                    if text.contains("]]>") {
                        return Err(Error::new("unexpected CDATA terminator"));
                    }
                    visit(&self.path, Event::Text(decode(&text, false)?))?;
                }
            } else {
                match self.byte()? {
                    0 if first => return Err(encoding_error(part, "UTF-16/32")),
                    b'/' => {
                        let tag = self.until(b">")?;
                        self.close(tag.trim_end_matches(whitespace))?;
                        visit(&self.path, Event::End)?;
                        self.pop();
                    }
                    b'!' => match self.byte()? {
                        b'-' => {
                            self.expect(b"-")?;
                            let comment = self.until(b"-->")?;
                            if comment.contains("--") || comment.ends_with('-') {
                                return Err(Error::new("invalid comment"));
                            }
                        }
                        b'[' if !self.path.0.is_empty() => {
                            self.expect(b"CDATA[")?;
                            let data = self.until(b"]]>")?;
                            visit(&self.path, Event::Text(data))?;
                        }
                        _ => return Err(Error::new("DTD and entity declarations are forbidden")),
                    },
                    b'?' => {
                        let pi = self.until(b"?>")?;
                        let cut = pi.find(whitespace).unwrap_or(pi.len());
                        let target = &pi[..cut];
                        if !valid_name(target) {
                            return Err(Error::new("invalid processing instruction"));
                        }
                        if target.eq_ignore_ascii_case("xml") {
                            if !first || target != "xml" {
                                return Err(Error::new("misplaced XML declaration"));
                            }
                            let attrs = attributes(&pi[cut..])?;
                            if !matches!(attrs.first(), Some(("version", v)) if v == "1.0") {
                                return Err(Error::new("unsupported XML version"));
                            }
                            for (i, (key, val)) in attrs.into_iter().enumerate().skip(1) {
                                match key {
                                    "encoding" if i == 1 => {
                                        if !val.eq_ignore_ascii_case("UTF-8") {
                                            return Err(encoding_error(part, &val));
                                        }
                                    }
                                    "standalone" if matches!(val.as_str(), "yes" | "no") => (),
                                    _ => return Err(Error::new("invalid XML declaration")),
                                }
                            }
                        }
                    }
                    head => {
                        if self.path.0.is_empty() {
                            if seen_root {
                                return Err(Error::new("multiple XML roots"));
                            }
                            seen_root = true;
                        }
                        let (attrs, empty) = self.open(head)?;
                        visit(&self.path, Event::Start(attrs))?;
                        if empty {
                            visit(&self.path, Event::End)?;
                            self.pop();
                        }
                    }
                }
            }
            first = false;
        }
        if !seen_root || !self.path.0.is_empty() {
            return Err(Error::new("missing or unclosed XML root"));
        }
        Ok(())
    }
}

fn xml_text(bytes: Vec<u8>) -> Result<String> {
    let s = String::from_utf8(bytes).map_err(|_| Error::new("invalid UTF-8"))?;
    if !s.chars().all(xml_char) {
        return Err(Error::new("invalid XML character"));
    }
    Ok(if s.contains('\r') {
        s.replace("\r\n", "\n").replace('\r', "\n")
    } else {
        s
    })
}

fn encoding_error(part: &str, encoding: &str) -> Error {
    let mut error = Error::new(format!("unsupported XML encoding {encoding}"));
    let mut warning = Warning::new("unsupported_encoding", part, &error.message);
    warning.severity = "error";
    error.warnings.push(warning);
    error
}

pub(crate) fn read(
    reader: impl Read,
    part: &str,
    visit: impl FnMut(&Path, Event) -> Result<()>,
) -> Result<()> {
    let mut reader = Reader {
        bytes: BufReader::new(reader),
        offset: 0,
        path: Path::default(),
        bindings: Vec::new(),
    };
    reader
        .document(part, visit)
        .map_err(|e| e.at(&format!("{part} byte {}", reader.offset)))
}

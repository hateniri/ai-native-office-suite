use crate::ir::Warning;
use crate::xml::{self, Event, Ns, Path};
use crate::{Error, Result};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, Read, Seek, SeekFrom};
use zip::ZipArchive;

/// Aggregate uncompressed size, including unused parts.
pub const MAX_EXPANDED_BYTES: u64 = 256 * 1024 * 1024;
const CONTENT_TYPES: &str = "[Content_Types].xml";
const OLE_HEADER: &[u8] = b"\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1";

pub(crate) struct Package<R> {
    zip: ZipArchive<R>,
    files: BTreeMap<String, (usize, u64)>,
    visited: BTreeSet<String>,
    defaults: BTreeMap<String, String>,
    overrides: BTreeMap<String, String>,
    rels: BTreeMap<String, BTreeMap<String, Rel>>,
}

#[derive(Clone)]
pub(crate) struct Rel {
    pub kind: String,
    pub target: String,
    pub external: bool,
}

impl Rel {
    pub fn is(&self, kind: &str) -> bool {
        [
            "http://schemas.openxmlformats.org/officeDocument/2006/relationships/",
            "http://purl.oclc.org/ooxml/officeDocument/relationships/",
        ]
        .iter()
        .any(|p| self.kind.strip_prefix(p) == Some(kind))
    }
}

// Resolve OPC part URIs inside the package, never against the host filesystem.
fn resolve(source: &str, target: &str) -> Result<String> {
    let mut path = Vec::new();
    if !target.starts_with('/')
        && let Some((dir, _)) = source.rsplit_once('/')
    {
        path.extend(dir.split('/'));
    }
    if target.is_empty() || target.contains('\\') {
        return Err(Error::new("invalid part URI"));
    }
    for segment in target.split('/') {
        match segment {
            "" | "." => (),
            ".." => {
                path.pop()
                    .ok_or_else(|| Error::new("part URI outside package"))?;
            }
            value => path.push(value),
        }
    }
    if path.is_empty() {
        return Err(Error::new("empty part URI"));
    }
    Ok(path.join("/"))
}

fn relationship_source(part: &str) -> Option<String> {
    if part == "_rels/.rels" {
        return Some(String::new());
    }
    let (dir, file) = part.rsplit_once('/')?;
    let source = file.strip_suffix(".rels")?;
    if dir == "_rels" {
        return Some(source.into());
    }
    Some(format!("{}/{}", dir.strip_suffix("/_rels")?, source))
}

impl<R: Read + Seek> Package<R> {
    pub fn open(mut reader: R, warnings: &mut Vec<Warning>) -> Result<Self> {
        let mut header = [0u8; 8];
        reader.read_exact(&mut header)?;
        if header == OLE_HEADER {
            return Err(Error::new("OLE2/encrypted workbook is unsupported"));
        }
        reader.seek(SeekFrom::Start(0))?;
        let mut zip =
            ZipArchive::new(reader).map_err(|e| Error::new(format!("invalid ZIP: {e}")))?;
        let mut files = BTreeMap::new();
        let mut total = 0u64;
        for index in 0..zip.len() {
            let file = zip
                .by_index_raw(index)
                .map_err(|e| Error::new(e.to_string()))?;
            total = total
                .checked_add(file.size())
                .filter(|&n| n <= MAX_EXPANDED_BYTES)
                .ok_or_else(|| Error::new("ZIP expanded size limit exceeded"))?;
            if !file.is_dir() {
                let name = file.name();
                if resolve("", name)? != name
                    || files
                        .insert(name.to_owned(), (index, file.size()))
                        .is_some()
                {
                    return Err(Error::new("invalid or duplicate ZIP part name"));
                }
            }
        }
        let mut package = Self {
            zip,
            files,
            visited: BTreeSet::new(),
            defaults: BTreeMap::new(),
            overrides: BTreeMap::new(),
            rels: BTreeMap::new(),
        };
        package.read_types()?;
        let parts: Vec<_> = package
            .files
            .keys()
            .filter_map(|p| Some((p.clone(), relationship_source(p)?)))
            .collect();
        for (part, source) in parts {
            let mut rels = BTreeMap::new();
            package.xml(&part, |p, e| {
                p.root(Ns::PackageRel, "Relationships")?;
                if p.is(Ns::PackageRel, &["Relationships", "Relationship"])
                    && let Event::Start(a) = e
                {
                    let id = a.req("Id")?;
                    let external = a.get("TargetMode") == Some("External");
                    let target = a.req("Target")?;
                    let rel = Rel {
                        kind: a.req("Type")?.into(),
                        target: if external {
                            target.into()
                        } else {
                            resolve(&source, target)?
                        },
                        external,
                    };
                    if external {
                        warnings.push(Warning::new(
                            "external_link",
                            &format!("{part}#{id}"),
                            target,
                        ));
                    }
                    if rels.insert(id.into(), rel).is_some() {
                        return Err(Error::new("duplicate relationship ID"));
                    }
                }
                Ok(())
            })?;
            package.rels.insert(source, rels);
        }
        Ok(package)
    }

    fn read_types(&mut self) -> Result<()> {
        let mut defaults = BTreeMap::new();
        let mut overrides = BTreeMap::new();
        self.xml(CONTENT_TYPES, |p, e| {
            p.root(Ns::Types, "Types")?;
            if let Event::Start(a) = e {
                if p.is(Ns::Types, &["Types", "Default"]) {
                    defaults.insert(
                        a.req("Extension")?.to_ascii_lowercase(),
                        a.req("ContentType")?.into(),
                    );
                } else if p.is(Ns::Types, &["Types", "Override"]) {
                    overrides.insert(
                        resolve("", a.req("PartName")?)?,
                        a.req("ContentType")?.into(),
                    );
                }
            }
            Ok(())
        })?;
        self.defaults = defaults;
        self.overrides = overrides;
        Ok(())
    }

    fn content_type(&self, path: &str) -> &str {
        self.overrides
            .get(path)
            .or_else(|| {
                self.defaults
                    .get(&path.rsplit('.').next()?.to_ascii_lowercase())
            })
            .map_or("", String::as_str)
    }

    // The relationship supplies the URI. A specific content-type declaration must
    // agree with its role; generic XML declarations are checked by their root element.
    pub fn check_type(&self, path: &str, role: &str) -> Result<()> {
        let mime = self.content_type(path);
        let valid = match role {
            "officeDocument" => matches!(
                mime,
                "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"
                    | "application/vnd.openxmlformats-officedocument.spreadsheetml.template.main+xml"
                    | "application/vnd.ms-excel.sheet.macroEnabled.main+xml"
                    | "application/vnd.ms-excel.template.macroEnabled.main+xml"
                    | "application/vnd.ms-excel.addin.macroEnabled.main+xml"
            ),
            "drawing" => mime == "application/vnd.openxmlformats-officedocument.drawing+xml",
            _ => {
                mime.strip_prefix("application/vnd.openxmlformats-officedocument.spreadsheetml.")
                    .and_then(|s| s.strip_suffix("+xml"))
                    == Some(role)
            }
        };
        if valid || matches!(mime, "application/xml" | "text/xml") {
            Ok(())
        } else {
            Err(Error::new(format!("unexpected content type {mime:?} for {role}")).at(path))
        }
    }

    pub fn part<T>(
        &mut self,
        path: &str,
        read: impl FnOnce(&mut dyn Read) -> Result<T>,
    ) -> Result<T> {
        let &(index, size) = self
            .files
            .get(path)
            .ok_or_else(|| Error::new(format!("missing part {path}")))?;
        let file = self
            .zip
            .by_index(index)
            .map_err(|e| Error::new(e.to_string()).at(path))?;
        let mut bounded = file.take(size + 1);
        let result = read(&mut bounded)?;
        io::copy(&mut bounded, &mut io::sink())?;
        if bounded.limit() != 1 {
            return Err(Error::new("ZIP expanded size mismatch").at(path));
        }
        self.visited.insert(path.to_owned());
        Ok(result)
    }

    pub fn xml(&mut self, part: &str, visit: impl FnMut(&Path, Event) -> Result<()>) -> Result<()> {
        self.part(part, |input| xml::read(input, part, visit))
    }

    pub fn related(&self, source: &str, kind: &str) -> Option<&str> {
        self.rels
            .get(source)?
            .values()
            .find(|r| r.is(kind) && !r.external)
            .map(|r| r.target.as_str())
    }

    pub fn target(&self, source: &str, id: &str) -> Result<&Rel> {
        self.rels
            .get(source)
            .and_then(|set| set.get(id))
            .ok_or_else(|| Error::new(format!("missing relationship {id} in {source}")))
    }

    pub fn has(&self, part: &str) -> bool {
        self.files.contains_key(part)
    }

    pub fn finish(&mut self, warnings: &mut Vec<Warning>) -> Result<()> {
        // Custom XML data often declares just application/xml. Its internal
        // relationship identifies the part independently of its path or extension.
        let custom_xml: BTreeSet<_> = self
            .rels
            .values()
            .flat_map(|rels| rels.values())
            .filter(|r| !r.external && r.is("customXml"))
            .map(|r| r.target.clone())
            .collect();
        for path in self.files.keys().cloned().collect::<Vec<_>>() {
            let mime = self.content_type(&path);
            let parsed = self.visited.contains(&path);
            let code = if mime == "application/vnd.ms-office.vbaProject"
                || path
                    .rsplit('/')
                    .next()
                    .is_some_and(|n| n.eq_ignore_ascii_case("vbaProject.bin"))
            {
                Some("vba_project")
            } else if !parsed && mime.ends_with(".drawing+xml") {
                Some("drawing")
            } else if mime.contains("pivotTable") || mime.contains("pivotCache") {
                Some("pivot_table")
            } else if mime.contains("externalLink") {
                Some("external_link")
            } else if parsed
                || matches!(
                    mime,
                    "application/vnd.openxmlformats-package.core-properties+xml"
                        | "application/vnd.openxmlformats-officedocument.extended-properties+xml"
                        | "application/vnd.openxmlformats-officedocument.custom-properties+xml"
                        | "application/vnd.openxmlformats-officedocument.theme+xml"
                        | "application/vnd.openxmlformats-officedocument.spreadsheetml.calcChain+xml"
                )
            {
                None
            } else {
                Some(match mime {
                    "application/vnd.openxmlformats-officedocument.spreadsheetml.printerSettings" => {
                        "printer_settings"
                    }
                    "application/vnd.ms-excel.controlproperties+xml" => "form_control",
                    "application/vnd.openxmlformats-officedocument.vmlDrawing" => "vml_drawing",
                    "application/vnd.openxmlformats-officedocument.spreadsheetml.comments+xml" => {
                        "cell_comments"
                    }
                    "application/vnd.openxmlformats-officedocument.customXmlProperties+xml" => {
                        "custom_xml"
                    }
                    "application/vnd.ms-excel.featurepropertybag+xml" => "feature_property_bag",
                    _ if custom_xml.contains(&path) => "custom_xml",
                    _ => "unknown_part",
                })
            };
            if let Some(code) = code {
                warnings.push(Warning::new(
                    code,
                    &path,
                    format!("unrendered package part ({mime})"),
                ));
            }
            if !parsed {
                if mime.ends_with("+xml")
                    || mime.ends_with("/xml")
                    || path.to_ascii_lowercase().ends_with(".xml")
                {
                    self.xml(&path, |_, _| Ok(()))?;
                } else {
                    self.part(&path, |_| Ok(()))?;
                }
            }
        }
        Ok(())
    }
}

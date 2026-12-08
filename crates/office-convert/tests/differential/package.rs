//! OPC inventory for the oracle. Unconsumed parts and external targets are warning sources.
use super::{Element, Ns, Result, Warning, warning, xml};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, BufReader, Cursor};
use zip::ZipArchive;

#[derive(Clone)]
pub(super) struct Relationship {
    pub uri: String,
    pub target: String,
    pub external: bool,
}

impl Relationship {
    pub fn role(&self) -> Option<&str> {
        self.uri
            .strip_prefix("http://schemas.openxmlformats.org/officeDocument/2006/relationships/")
            .or_else(|| {
                self.uri
                    .strip_prefix("http://purl.oclc.org/ooxml/officeDocument/relationships/")
            })
    }
}

fn source(path: &str) -> Option<String> {
    let (dir, file) = path.rsplit_once("_rels/")?;
    if !(dir.is_empty() || dir.ends_with('/')) || file.contains('/') {
        return None;
    }
    Some(format!("{dir}{}", file.strip_suffix(".rels")?))
}

fn resolve(source: &str, target: &str) -> Result<String> {
    let dir = source.rsplit_once('/').map_or("", |(dir, _)| dir);
    let mut parts = Vec::new();
    if !target.starts_with('/') && !dir.is_empty() {
        parts.extend(dir.split('/'));
    }
    for segment in target.split('/') {
        match segment {
            "" | "." => (),
            ".." => {
                parts.pop().ok_or("relationship escapes package")?;
            }
            s => parts.push(s),
        }
    }
    Ok(parts.join("/"))
}

pub(super) struct Package<'a> {
    zip: ZipArchive<Cursor<&'a [u8]>>,
    remaining: BTreeSet<String>,
    rels: BTreeMap<String, BTreeMap<String, Relationship>>,
    defaults: BTreeMap<String, String>,
    overrides: BTreeMap<String, String>,
}

impl<'a> Package<'a> {
    pub fn open(bytes: &'a [u8], warnings: &mut Vec<Warning>) -> Result<Self> {
        let zip = ZipArchive::new(Cursor::new(bytes))?;
        let remaining = zip
            .file_names()
            .filter(|p| !p.ends_with('/'))
            .map(str::to_owned)
            .collect();
        let mut pkg = Self {
            zip,
            remaining,
            rels: BTreeMap::new(),
            defaults: BTreeMap::new(),
            overrides: BTreeMap::new(),
        };
        let types = pkg.xml("[Content_Types].xml", Ns::Types, "Types")?;
        for d in types.named("Default") {
            pkg.defaults.insert(
                d.required("Extension")?.to_ascii_lowercase(),
                d.required("ContentType")?.into(),
            );
        }
        for o in types.named("Override") {
            pkg.overrides.insert(
                resolve("", o.required("PartName")?)?,
                o.required("ContentType")?.into(),
            );
        }
        let paths: Vec<_> = pkg
            .remaining
            .iter()
            .filter_map(|p| Some((p.clone(), source(p)?)))
            .collect();
        for (path, owner) in paths {
            let mut entries = BTreeMap::new();
            for r in pkg
                .xml(&path, Ns::Package, "Relationships")?
                .named("Relationship")
            {
                let id = r.required("Id")?;
                let external = r.attr("TargetMode") == Some("External");
                let raw = r.required("Target")?;
                let target = if external {
                    warnings.push(warning("external_link", format!("{path}#{id}"), raw));
                    raw.to_owned()
                } else {
                    resolve(&owner, raw)?
                };
                let rel = Relationship {
                    uri: r.required("Type")?.into(),
                    target,
                    external,
                };
                if entries.insert(id.into(), rel).is_some() {
                    return Err(format!("duplicate relationship {owner}#{id}").into());
                }
            }
            pkg.rels.insert(owner, entries);
        }
        Ok(pkg)
    }

    pub fn xml(&mut self, path: &str, ns: Ns, name: &str) -> Result<Element> {
        let member = self.zip.by_name(path).map_err(|e| format!("{path}: {e}"))?;
        let root = xml::parse(BufReader::new(member)).map_err(|e| format!("{path}: {e}"))?;
        if (root.ns, root.name.as_str()) != (ns, name) {
            return Err(format!(
                "{path}: expected {ns:?} {name}, got {:?} {}",
                root.ns, root.name
            )
            .into());
        }
        self.remaining.remove(path);
        Ok(root)
    }

    pub fn related(&self, owner: &str, role: &str) -> Option<String> {
        self.rels
            .get(owner)?
            .values()
            .find(|r| !r.external && r.role() == Some(role))
            .map(|r| r.target.clone())
    }

    pub fn relation(&self, owner: &str, id: &str) -> Result<Relationship> {
        self.rels
            .get(owner)
            .and_then(|rels| rels.get(id))
            .cloned()
            .ok_or_else(|| format!("missing relationship {owner}#{id}").into())
    }

    pub fn image_hash(&mut self, path: &str) -> Result<String> {
        let mut digest = Sha256::new();
        io::copy(&mut self.zip.by_name(path)?, &mut digest)?;
        self.remaining.remove(path);
        Ok(format!("{:x}", digest.finalize()))
    }

    pub fn remaining_warnings(&self, warnings: &mut Vec<Warning>) {
        let custom: BTreeSet<_> = self
            .rels
            .values()
            .flat_map(|rels| rels.values())
            .filter(|r| !r.external && r.role() == Some("customXml"))
            .map(|r| &r.target)
            .collect();
        for path in &self.remaining {
            let mime = self
                .overrides
                .get(path)
                .or_else(|| {
                    self.defaults
                        .get(&path.rsplit('.').next()?.to_ascii_lowercase())
                })
                .map_or("", String::as_str);
            let code = match mime
                .strip_prefix("application/vnd.openxmlformats-officedocument.")
                .unwrap_or(mime)
            {
                "application/vnd.openxmlformats-package.core-properties+xml"
                | "extended-properties+xml"
                | "custom-properties+xml"
                | "theme+xml"
                | "spreadsheetml.calcChain+xml" => continue,
                "application/vnd.ms-office.vbaProject" => "vba_project",
                "drawing+xml" => "drawing",
                "vmlDrawing" => "vml_drawing",
                "spreadsheetml.pivotTable+xml"
                | "spreadsheetml.pivotCacheDefinition+xml"
                | "spreadsheetml.pivotCacheRecords+xml" => "pivot_table",
                "spreadsheetml.externalLink+xml" => "external_link",
                "spreadsheetml.printerSettings" => "printer_settings",
                "spreadsheetml.comments+xml" => "cell_comments",
                "application/vnd.ms-excel.controlproperties+xml" => "form_control",
                "application/vnd.ms-excel.featurepropertybag+xml" => "feature_property_bag",
                "customXmlProperties+xml" => "custom_xml",
                _ if custom.contains(path) => "custom_xml",
                _ if path
                    .rsplit('/')
                    .next()
                    .is_some_and(|name| name.eq_ignore_ascii_case("vbaProject.bin")) =>
                {
                    "vba_project"
                }
                _ => "unknown_part",
            };
            warnings.push(warning(
                code,
                path,
                format!("unrendered package part ({mime})"),
            ));
        }
    }
}

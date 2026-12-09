//! Validated, data-only industry packs (PACK_SPEC §§2–10).
mod archive;
mod content;
mod definitions;
mod instructions;
mod registry;
mod submission;
pub use definitions::{APPROVAL_VERSION, Bindings, Preset, Resolved};
pub use registry::{Registered, Registry};
pub use submission::validate_saved;

use crate::{Document, forms, snapshot::digest};
use serde::Serialize;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
    sync::LazyLock,
};

#[derive(Debug, Serialize)]
pub struct Error {
    pub path: String,
    pub reason: String,
    #[serde(skip)]
    pub kind: ErrorKind,
}
#[derive(Debug, PartialEq, Eq)]
pub enum ErrorKind {
    Invalid,
    NotRegistered,
}
impl Error {
    pub fn at(path: &str, reason: impl fmt::Display) -> Self {
        Self {
            path: path.into(),
            reason: reason.to_string(),
            kind: ErrorKind::Invalid,
        }
    }
    fn not_registered(id: &str) -> Self {
        Self {
            path: id.into(),
            reason: "パッケージが登録されていません。".into(),
            kind: ErrorKind::NotRegistered,
        }
    }
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.path, self.reason)
    }
}
impl std::error::Error for Error {}
pub type Result<T> = std::result::Result<T, Error>;

fn member_path(path: &str) -> Option<(&str, &str)> {
    let (dir, file) = path.split_once('/')?;
    let (key, ext) = file.rsplit_once('.')?;
    if !key.starts_with(|c: char| c.is_ascii_lowercase())
        || !key
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
    {
        return None;
    }
    matches!(
        (dir, ext),
        ("templates", "jsheet" | "jmd")
            | ("fields" | "checks" | "workflows", "json")
            | ("ai", "txt")
    )
    .then_some((dir, key))
}

fn parse_json(path: &str, bytes: &[u8]) -> Result<Value> {
    let text = std::str::from_utf8(bytes).map_err(|e| Error::at(path, e))?;
    crate::json::parse(text).map_err(|e| Error::at(&format!("{path}{}", e.location), e.message))
}

static SCHEMA: LazyLock<jsonschema::Validator> = LazyLock::new(|| {
    let schema = serde_json::from_str(include_str!("../../../../docs/schemas/pack-manifest.json"))
        .expect("published schema");
    jsonschema::draft202012::new(&schema).expect("valid pack schema")
});

pub struct Pack {
    manifest: Value,
    original_manifest: Vec<u8>,
    members: archive::Members,
    forms: BTreeMap<String, Template>,
}

pub struct Template {
    path: String,
    document: Document,
    definitions: definitions::Definitions,
    ai: Option<String>,
}

impl Pack {
    pub fn read(name: &str, bytes: &[u8]) -> Result<Self> {
        Self::from_members(archive::unpack(name, bytes, archive::LIMITS)?)
    }
    fn from_members(mut members: archive::Members) -> Result<Self> {
        let path = "manifest.json";
        let original_manifest = members
            .remove(path)
            .ok_or_else(|| Error::at(path, "目録がありません。"))?;
        let manifest = parse_json(path, &original_manifest)?;
        if manifest["kind"] != "choba-pack" {
            return Err(Error::at(
                "manifest.json/kind",
                "choba-pack の指定が必要です。",
            ));
        }
        SCHEMA
            .validate(&manifest)
            .map_err(|e| Error::at(&format!("{path}{}", e.instance_path), e))?;
        content::passive(path, &manifest)?;
        let mut listed = BTreeSet::new();
        let mut groups = BTreeMap::<&str, BTreeMap<&str, &str>>::new();
        for entry in manifest["files"].as_array().unwrap() {
            let name = entry["path"].as_str().unwrap();
            if !listed.insert(name) {
                return Err(Error::at(name, "目録のパスが重複しています。"));
            }
            let bytes = members
                .get(name)
                .ok_or_else(|| Error::at(name, "収録物がありません。"))?;
            if digest(bytes) != entry["sha256"] {
                return Err(Error::at(name, "SHA-256 が一致しません。"));
            }
            let (role, key) = member_path(name).expect("published path pattern");
            if groups.entry(key).or_default().insert(role, name).is_some() {
                return Err(Error::at(name, "同じ様式の役割が重複しています。"));
            }
        }
        if let Some(name) = members.keys().find(|k| !listed.contains(k.as_str())) {
            return Err(Error::at(name, "目録に記載されていません。"));
        }
        let mut forms = BTreeMap::new();
        for (key, group) in groups {
            let required = |role: &str| {
                group.get(role).copied().ok_or_else(|| {
                    Error::at(&format!("{role}/{key}"), "様式に必要な収録物がありません。")
                })
            };
            let path = required("templates")?;
            let (document, slots) = content::template(
                path,
                &members[path],
                manifest["schema_version"].as_str().unwrap(),
            )?;
            let json = |role: &str| -> Result<_> {
                let path = required(role)?;
                let raw = parse_json(path, &members[path])?;
                content::passive(path, &raw)?;
                Ok((path, raw))
            };
            let definitions = definitions::Definitions::read(
                json("fields")?,
                json("checks")?,
                json("workflows")?,
                &slots,
                document.format(),
            )?;
            let ai = group
                .get("ai")
                .map(|path| instructions::read(path, &members[*path]))
                .transpose()?;
            forms.insert(
                key.to_owned(),
                Template {
                    path: path.into(),
                    document,
                    definitions,
                    ai,
                },
            );
        }
        Ok(Self {
            manifest,
            original_manifest,
            members,
            forms,
        })
    }
    pub fn manifest(&self) -> &Value {
        &self.manifest
    }
    pub fn id(&self) -> &str {
        self.manifest["pack_id"].as_str().unwrap()
    }
    pub fn version(&self) -> &str {
        self.manifest["version"].as_str().unwrap()
    }

    pub fn details(&self, revision: u64) -> Value {
        let templates: Vec<_> = self.forms.iter().map(|(key, t)| json!({
            "template_id":format!("pack:{}/{key}", self.id()), "key":key, "title":t.document.meta().title,
            "format":t.document.format().name(), "revision":revision, "fields":t.definitions.fields,
            "rules":t.definitions.rules, "presets":t.definitions.presets, "ai_instructions":t.ai
        })).collect();
        json!({"pack_id":self.id(),"version":self.version(),"name":self.manifest["name"],"publisher":self.manifest["publisher"],
            "industry":self.manifest["industry"],"license":self.manifest["license"],"revision":revision,"templates":templates})
    }
    pub fn template(&self, key: &str) -> Result<&Template> {
        self.forms
            .get(key)
            .ok_or_else(|| Error::at(key, "登録された様式がありません。"))
    }
    pub fn generate(
        &self,
        key: &str,
        mut data: Value,
        title: &str,
        actor: &str,
        bindings: &Bindings,
    ) -> Result<(forms::Generated, Resolved)> {
        let t = self.template(key)?;
        let resolved = t.resolve(&data, bindings)?;
        if !data.is_object() {
            return Err(Error::at("/data", "差込データはオブジェクトです。"));
        }
        data["fields"] = Value::Object(resolved.fields.clone());
        let generated =
            forms::generate_from_template(&self.members[&t.path], &t.document, data, title, actor)
                .map_err(|e| Error::at(&e.location, e.message))?;
        if t.definitions.invoice() {
            let doc = crate::load(&generated.bytes).map_err(|e| Error::at(&t.path, e))?;
            check_invoice(&doc)?;
        }
        Ok((generated, resolved))
    }
    /// Re-emit original member bytes, including the untouched manifest.
    pub fn write(&self) -> Result<Vec<u8>> {
        archive::write(&self.original_manifest, &self.members)
    }

    /// Edit one leaf in the original JSON tree. The resulting package
    /// must pass the same import checks before it can be used or distributed.
    pub fn edit_json(&self, path: &str, pointer: &str, value: Value) -> Result<Vec<u8>> {
        if path == "manifest.json" {
            if self.manifest.pointer(pointer) == Some(&value) {
                return self.write();
            }
            if pointer.is_empty() || pointer == "/pack_version" {
                return Err(Error::at(
                    path,
                    "書き戻しでは元の配布形式の版を維持します。",
                ));
            }
            let mut manifest = self.manifest.clone();
            replace(&mut manifest, pointer, value, path)?;
            return write_checked(manifest, &self.members);
        }
        let bytes = self
            .members
            .get(path)
            .filter(|_| path.ends_with(".json") || path.ends_with(".jsheet"))
            .ok_or_else(|| Error::at(path, "JSON 収録物がありません。"))?;
        let mut tree = parse_json(path, bytes)?;
        if tree.pointer(pointer) == Some(&value) {
            return self.write();
        }
        replace(&mut tree, pointer, value, path)?;
        self.write_member(path, encoded(&tree)?)
    }
    /// Replace a UTF-8 range in the original template or AI text without
    /// re-encoding the surrounding front matter, blocks or other members.
    pub fn edit_text(
        &self,
        path: &str,
        range: std::ops::Range<usize>,
        replacement: &str,
    ) -> Result<Vec<u8>> {
        let original = self
            .members
            .get(path)
            .filter(|_| path.ends_with(".jmd") || path.ends_with(".txt"))
            .ok_or_else(|| Error::at(path, "テキスト収録物がありません。"))?;
        let mut text = String::from_utf8(original.clone()).map_err(|e| Error::at(path, e))?;
        let prior = text
            .get(range.clone())
            .ok_or_else(|| Error::at(path, "UTF-8 範囲が不正です。"))?;
        if prior == replacement {
            return self.write();
        }
        text.replace_range(range, &crate::normalize_string(replacement));
        if !text.ends_with('\n') {
            text.push('\n');
        }
        self.write_member(path, text.into_bytes())
    }
    fn write_member(&self, path: &str, bytes: Vec<u8>) -> Result<Vec<u8>> {
        let mut manifest = self.manifest.clone();
        let row = manifest["files"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|r| r["path"] == path)
            .unwrap();
        row["sha256"] = json!(digest(&bytes));
        let mut members = self.members.clone();
        members.insert(path.into(), bytes);
        write_checked(manifest, &members)
    }
}
fn write_checked(mut manifest: Value, members: &archive::Members) -> Result<Vec<u8>> {
    #[derive(Serialize)]
    struct Published {
        kind: Value,
        pack_version: Value,
        #[serde(flatten)]
        rest: Value,
    }
    let ordered = Published {
        kind: manifest["kind"].take(),
        pack_version: manifest["pack_version"].take(),
        rest: {
            let map = manifest
                .as_object_mut()
                .ok_or_else(|| Error::at("manifest.json", "invalid object"))?;
            map.remove("kind");
            map.remove("pack_version");
            manifest
        },
    };
    let bytes = archive::write(&encoded(&ordered)?, members)?;
    Pack::read("edited.choba-pack", &bytes)?;
    Ok(bytes)
}
fn encoded(value: &impl Serialize) -> Result<Vec<u8>> {
    let mut bytes = serde_json::to_vec_pretty(value).map_err(|e| Error::at("JSON", e))?;
    bytes.push(b'\n');
    Ok(bytes)
}
fn replace(tree: &mut Value, pointer: &str, value: Value, path: &str) -> Result<()> {
    let location = format!("{path}{pointer}");
    let slot = tree
        .pointer_mut(pointer)
        .ok_or_else(|| Error::at(&location, "欄がありません。"))?;
    if slot.is_array() || slot.is_object() {
        return Err(Error::at(
            &location,
            "未知の欄と配列順を保つため、編集する個別の値を指定してください。",
        ));
    }
    let mut value = value;
    crate::normalize_value(&mut value, pointer, &mut false)
        .map_err(|e| Error::at(&location, e.message))?;
    *slot = value;
    Ok(())
}
fn check_invoice(doc: &Document) -> Result<()> {
    let report =
        forms::validate_form(doc, "invoice-jp").map_err(|e| Error::at(&e.location, e.message))?;
    if let Some(issue) = report.issues.first() {
        return Err(Error::at(&issue.location, &issue.message));
    }
    Ok(())
}
impl Template {
    pub fn needs_number(&self, data: &Value) -> bool {
        self.definitions.needs_number(data)
    }
    pub fn resolve(&self, data: &Value, bindings: &Bindings) -> Result<Resolved> {
        self.definitions.resolve(data, bindings)
    }
    pub fn preset(&self, id: &str) -> Result<&Preset> {
        self.definitions
            .presets
            .iter()
            .find(|p| p.id == id)
            .ok_or_else(|| Error::at("/preset_id", "承認プリセットがありません。"))
    }
}

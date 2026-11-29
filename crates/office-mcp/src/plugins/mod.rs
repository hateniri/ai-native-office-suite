//! Workspace-local manifests select host implementations at startup.
mod manifest;

use crate::{
    registry,
    server::{problem, success},
};
use jsonschema::Validator;
use manifest::Rejection;
use office_core::{
    Document,
    operations::{Problem, count_blocks},
    snapshot::Snapshot,
};
use rmcp::model::Tool;
use serde::Serialize;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
};

enum Builtin {
    DocumentBlockCount,
}

pub struct InstalledTool {
    pub tool: Tool,
    pub plugin_id: String,
    input_validator: Validator,
    output_validator: Validator,
    builtin: Builtin,
}

impl InstalledTool {
    pub fn validate_input(&self, args: &Value) -> Result<(), Value> {
        self.input_validator.validate(args).map_err(|e| {
            problem(Problem::invalid(
                &format!("/{}", e.instance_path.as_str().trim_start_matches('/')),
                e.to_string(),
            ))
        })?;
        // The host resolves the document even if a manifest relaxes its schema.
        match args.get("document_id").or_else(|| args.get("path")) {
            Some(Value::String(s)) if !s.is_empty() => Ok(()),
            _ => Err(problem(Problem::invalid(
                "/",
                "path または document_id を指定してください。",
            ))),
        }
    }

    pub fn run(&self, snapshot: &Snapshot) -> Result<Value, Value> {
        let fields = match self.builtin {
            Builtin::DocumentBlockCount => {
                let Document::Doc(doc) = &snapshot.document else {
                    return Err(problem(Problem::unsupported(
                        "この集計は .jmd 文書が対象です。",
                    )));
                };
                json!({"block_count": count_blocks(&doc.blocks)})
            }
        };
        let result = success(snapshot, fields);
        self.output_validator
            .validate(&result)
            .map_err(|e| problem(Problem::invalid("/outputSchema", e.to_string())))?;
        Ok(result)
    }
}

#[derive(Serialize)]
pub struct PluginInfo {
    plugin_id: String,
    version: String,
    tools: Vec<String>,
}

#[derive(Default)]
pub struct Plugins {
    pub tools: BTreeMap<String, InstalledTool>,
    pub installed: Vec<PluginInfo>,
}

fn log_rejection(path: &Path, id: Option<&str>, error: Rejection) {
    eprintln!(
        "{}",
        json!({
            "event":"plugin_rejected", "manifest":path.file_name().unwrap_or_default().to_string_lossy(),
            "plugin_id":id, "tool":error.tool, "reason":error.code, "message":error.message
        })
    );
}

const MANIFEST_LIMIT: u64 = 256 * 1024;

fn read_manifest(path: &Path) -> Result<Value, Rejection> {
    let read = || -> io::Result<Vec<u8>> {
        if !path.symlink_metadata()?.is_file() {
            return Err(io::Error::other(
                "マニフェストは通常ファイルにしてください。",
            ));
        }
        let mut options = fs::OpenOptions::new();
        options.read(true);
        #[cfg(unix)]
        {
            use rustix::fs::OFlags;
            use std::os::unix::fs::OpenOptionsExt;
            options.custom_flags((OFlags::NOFOLLOW | OFlags::NONBLOCK).bits() as i32);
        }
        let file = options.open(path)?;
        if !file.metadata()?.is_file() {
            return Err(io::Error::other(
                "マニフェストは通常ファイルにしてください。",
            ));
        }
        let mut bytes = Vec::new();
        file.take(MANIFEST_LIMIT + 1).read_to_end(&mut bytes)?;
        Ok(bytes)
    };
    let bytes = read().map_err(|e| Rejection::new("manifest_read_error", e))?;
    if bytes.len() as u64 > MANIFEST_LIMIT {
        return Err(Rejection::new(
            "manifest_too_large",
            "マニフェストは256 KiBまでです。",
        ));
    }
    serde_json::from_slice(&bytes).map_err(|e| Rejection::new("invalid_json", e))
}

fn manifest_paths(dir: &Path) -> io::Result<Vec<PathBuf>> {
    match dir.symlink_metadata() {
        Ok(meta) if !meta.is_dir() => {
            return Err(io::Error::other("通常のディレクトリを指定してください。"));
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e),
        Ok(_) => {}
    }
    let mut paths = Vec::new();
    for entry in fs::read_dir(dir)? {
        match entry {
            Ok(entry) => {
                let path = entry.path();
                if path.extension().is_some_and(|ext| ext == "json") {
                    paths.push(path);
                }
            }
            Err(e) => log_rejection(dir, None, Rejection::new("manifest_read_error", e)),
        }
    }
    paths.sort();
    Ok(paths)
}

impl Plugins {
    pub fn load(root: &Path) -> Self {
        let dir = root.join(".office-plugins");
        let mut plugins = Self::default();
        let paths = match manifest_paths(&dir) {
            Ok(paths) if paths.is_empty() => return plugins,
            Ok(paths) => paths,
            Err(e) => {
                log_rejection(&dir, None, Rejection::new("plugin_directory_error", e));
                return plugins;
            }
        };
        // Include planned core names in collision checks as well as public ones.
        let core: BTreeSet<_> = registry::catalog()["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|tool| tool["name"].as_str().unwrap().to_owned())
            .collect();
        let mut groups = BTreeMap::<String, Vec<(PathBuf, Value)>>::new();
        for path in paths {
            match read_manifest(&path) {
                Ok(raw) => match raw["plugin_id"].as_str() {
                    Some(id) => groups.entry(id.to_owned()).or_default().push((path, raw)),
                    None => log_rejection(
                        &path,
                        None,
                        Rejection::new("invalid_plugin_id", "plugin_id が必要です。"),
                    ),
                },
                Err(e) => log_rejection(&path, None, e),
            }
        }
        for (id, group) in groups {
            let duplicate = group.len() > 1;
            for (path, raw) in group {
                if duplicate {
                    log_rejection(
                        &path,
                        Some(&id),
                        Rejection::new(
                            "duplicate_plugin",
                            "plugin_id が別のマニフェストと重複しています。",
                        ),
                    );
                    continue;
                }
                match manifest::compile(raw, &core) {
                    Ok((version, tools)) => {
                        plugins.installed.push(PluginInfo {
                            plugin_id: id.clone(),
                            version,
                            tools: tools.keys().cloned().collect(),
                        });
                        plugins.tools.extend(tools);
                    }
                    Err(e) => log_rejection(&path, Some(&id), e),
                }
            }
        }
        plugins
    }
}

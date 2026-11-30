use super::{Implementation, InstalledTool};
use jsonschema::Validator;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

const RESERVED: &[&str] = &[
    "office_",
    "doc_",
    "sheet_",
    "slides_",
    "file_",
    "workflow_",
    "signing_",
    "search_",
];

#[derive(Serialize)]
pub(super) struct Rejection {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool: Option<String>,
    #[serde(rename = "reason")]
    pub code: &'static str,
    pub message: String,
}

impl Rejection {
    pub fn new(code: &'static str, message: impl ToString) -> Self {
        Self {
            tool: None,
            code,
            message: message.to_string(),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    plugin_id: String,
    version: String,
    tools: Vec<Value>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Definition {
    name: String,
    description: String,
    implementation: Option<String>,
    contract: Option<Contract>,
    read_only: bool,
    destructive: bool,
    #[serde(rename = "inputSchema")]
    input: Option<Value>,
    #[serde(rename = "outputSchema")]
    output: Option<Value>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Contract {
    errors: String,
    audit: String,
    confirmation: String,
    base_revision: String,
}

fn identifier(s: &str) -> bool {
    (1..=32).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
}

fn reserved(s: &str) -> bool {
    let lower = s.to_ascii_lowercase();
    RESERVED.iter().any(|prefix| lower.starts_with(prefix))
}

// An installed manifest describes both schemas inline. No resolution of a URI
// or recursive reference is needed to register or call a bundled tool.
fn inline_schema(value: &Value) -> bool {
    match value {
        Value::Object(map) => map.iter().all(|(key, child)| match key.as_str() {
            "$ref" | "$dynamicRef" | "$recursiveRef" => false,
            "$schema" => child == "https://json-schema.org/draft/2020-12/schema",
            _ => inline_schema(child),
        }),
        Value::Array(items) => items.iter().all(inline_schema),
        _ => true,
    }
}

fn compile_schema(schema: &Value, field: &str) -> Result<Validator, Rejection> {
    let invalid = |reason: &str| Rejection::new("invalid_schema", format!("{field}: {reason}"));
    if schema["type"] != "object" {
        return Err(invalid("ルートに type: object が必要です。"));
    }
    if !inline_schema(schema) {
        return Err(invalid(
            "Draft 2020-12 のインライン定義を指定してください。参照は使えません。",
        ));
    }
    jsonschema::draft202012::new(schema).map_err(|e| invalid(&e.to_string()))
}

fn validate_contract(d: &Definition, bundled: bool) -> Result<Implementation, Rejection> {
    if let Some(c) = &d.contract {
        if c.errors != "mcp" || c.audit != "host" {
            return Err(Rejection::new(
                "invalid_contract",
                "共通エラー形式とホストの監査記録が必要です。",
            ));
        }
        if c.confirmation != (if d.destructive { "two_step" } else { "none" }) {
            return Err(Rejection::new(
                "invalid_confirmation",
                "操作の種別と確認プロトコルが一致しません。",
            ));
        }
        if c.base_revision != (if d.read_only { "none" } else { "required" }) {
            return Err(Rejection::new(
                "invalid_base_revision",
                "変更系には base_revision の束縛が必要です。",
            ));
        }
    } else if !bundled {
        return Err(Rejection::new(
            "missing_contract",
            "共通規約の contract が必要です。",
        ));
    }
    if d.destructive {
        return Err(Rejection::new(
            "confirmation_unavailable",
            "権限仕様によりプラグインへの破壊的操作の付与はできません。",
        ));
    }
    if bundled && !d.read_only {
        return Err(Rejection::new(
            "unsupported_access",
            "この同梱実装は読み取り専用です。",
        ));
    }
    match (bundled, d.implementation.as_deref()) {
        (true, Some("document_block_count")) => Ok(Implementation::DocumentBlockCount),
        (false, None | Some("definition_only")) => Ok(Implementation::DefinitionOnly),
        _ => Err(Rejection::new(
            "unknown_implementation",
            "この登録経路で利用できない実装です。",
        )),
    }
}

fn compile_tool(
    id: &str,
    raw: Value,
    core: &BTreeSet<String>,
    bundled: bool,
) -> Result<InstalledTool, Rejection> {
    let d: Definition =
        serde_json::from_value(raw).map_err(|e| Rejection::new("invalid_tool", e))?;
    if core.contains(&d.name) {
        return Err(Rejection::new(
            "core_collision",
            "コアの既存ツール名と衝突します。",
        ));
    }
    let mut parts = d.name.split('.');
    let (prefix, owner, local) = (parts.next(), parts.next(), parts.next().unwrap_or(""));
    if reserved(&d.name) || reserved(local) {
        return Err(Rejection::new(
            "reserved_namespace",
            "コアの予約名前空間です。",
        ));
    }
    if prefix != Some("plugin") || owner != Some(id) || !identifier(local) || parts.next().is_some()
    {
        return Err(Rejection::new(
            "invalid_tool_name",
            "plugin.<plugin_id>.<tool_name> の形式で指定してください。",
        ));
    }
    if d.description.trim().is_empty() {
        return Err(Rejection::new("invalid_tool", "description が空です。"));
    }
    let implementation = validate_contract(&d, bundled)?;
    let input = d
        .input
        .ok_or_else(|| Rejection::new("missing_input_schema", "inputSchema が必要です。"))?;
    let output = d
        .output
        .ok_or_else(|| Rejection::new("missing_output_schema", "outputSchema が必要です。"))?;
    let input_validator = compile_schema(&input, "inputSchema")?;
    let output_validator = compile_schema(&output, "outputSchema")?;
    let requires_revision = input["required"]
        .as_array()
        .is_some_and(|required| required.iter().any(|v| v == "base_revision"));
    if !bundled && d.read_only && requires_revision {
        return Err(Rejection::new(
            "invalid_base_revision",
            "読み取り宣言で base_revision を必須にすることはできません。",
        ));
    }
    if !d.read_only {
        let rev = &input["properties"]["base_revision"];
        if !requires_revision
            || rev["type"] != "integer"
            || !rev["minimum"].as_u64().is_some_and(|n| n >= 1)
        {
            return Err(Rejection::new(
                "invalid_base_revision",
                "入力に1以上の整数 base_revision を必須指定してください。",
            ));
        }
    }
    let tool = serde_json::from_value(json!({
        "name":d.name, "description": d.description, "inputSchema":input, "outputSchema":output,
        "annotations":{"readOnlyHint":d.read_only,"destructiveHint":false,"idempotentHint":d.read_only,"openWorldHint":false}
    })).map_err(|e| Rejection::new("invalid_tool", e))?;
    Ok(InstalledTool {
        tool,
        plugin_id: id.to_owned(),
        input_validator,
        output_validator,
        implementation,
    })
}

pub(super) struct CompiledManifest {
    pub id: String,
    pub version: String,
    pub tools: BTreeMap<String, InstalledTool>,
}

/// Validate the entire manifest before exposing any of its tools.
pub(super) fn compile(
    raw: Value,
    core: &BTreeSet<String>,
    bundled: bool,
) -> Result<CompiledManifest, Rejection> {
    let manifest: Manifest =
        serde_json::from_value(raw).map_err(|e| Rejection::new("invalid_manifest", e))?;
    let id = &manifest.plugin_id;
    if !identifier(id) || reserved(id) {
        return Err(Rejection::new(
            "invalid_plugin_id",
            "plugin_id には予約接頭辞を避け、1〜32文字の半角英数字・ハイフン・アンダースコアを指定してください。",
        ));
    }
    if manifest.version.trim().is_empty() || manifest.tools.is_empty() {
        return Err(Rejection::new(
            "invalid_manifest",
            "version と1件以上のツールが必要です。",
        ));
    }
    let mut tools = BTreeMap::new();
    let mut names = BTreeSet::new();
    for raw in manifest.tools {
        let name = raw["name"].as_str().map(str::to_owned);
        let tool =
            compile_tool(id, raw, core, bundled).map_err(|e| Rejection { tool: name, ..e })?;
        let name = tool.tool.name.to_string();
        if !names.insert(name.to_ascii_lowercase()) {
            return Err(Rejection {
                tool: Some(name),
                ..Rejection::new(
                    "duplicate_tool",
                    "マニフェスト内でツール名が重複しています（英字の大小は区別しません）。",
                )
            });
        }
        tools.insert(name, tool);
    }
    Ok(CompiledManifest {
        id: manifest.plugin_id,
        version: manifest.version,
        tools,
    })
}

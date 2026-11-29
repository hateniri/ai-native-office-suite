use jsonschema::Validator;
use rmcp::model::Tool;
use serde_json::{Map, Value, json};
use std::{collections::BTreeMap, sync::LazyLock};

pub const PAGE: usize = 50;
pub const MAX_PAGE: usize = 200;
pub const TEXT_LIMIT: usize = 64 * 1024;
pub const VERSION: &str = "0.1";
pub struct Entry {
    pub tool: Tool,
    pub validator: Validator,
    pub access: String,
}
pub static TOOLS: LazyLock<BTreeMap<String, Entry>> = LazyLock::new(|| {
    catalog()["tools"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|t| t["x_implemented"] == true)
        .map(|t| {
            let tool: Tool = serde_json::from_value(t.clone()).expect("valid MCP tool");
            let validator =
                jsonschema::validator_for(&t["inputSchema"]).expect("valid input schema");
            let access = if t["x_destructive"] == true {
                "confirm"
            } else if t["annotations"]["readOnlyHint"] == true {
                "read"
            } else {
                "write"
            };
            (
                tool.name.to_string(),
                Entry {
                    tool,
                    validator,
                    access: access.into(),
                },
            )
        })
        .collect()
});

/// The same definition table drives discovery, argument validation and the
/// published JSON catalog. Planned tools appear only in the latter.
pub fn catalog() -> Value {
    let definitions: Vec<Value> = serde_json::from_str(include_str!("catalog.json")).unwrap();
    let mut tools = Vec::new();
    for def in definitions {
        let available = def["available"] == true;
        let read = def["access"] == "read";
        let destructive = def["access"] == "confirm";
        let mut properties = Map::new();
        let mut required = vec![];
        for (name, ty) in def["inputs"].as_object().unwrap() {
            let key = name.trim_end_matches('?');
            properties.insert(
                key.into(),
                if ty.is_string() {
                    json!({"type":ty})
                } else {
                    ty.clone()
                },
            );
            if key == name {
                required.push(key);
            }
        }
        if available && !read {
            properties.insert(
                "base_revision".into(),
                json!({"type":"integer","minimum":1}),
            );
            required.push("base_revision");
            properties.insert(
                "idempotency_key".into(),
                json!({"type":"string","minLength":1,"maxLength":256}),
            );
            if destructive {
                properties.insert(
                    "confirmation_token".into(),
                    json!({"type":"string","minLength":1}),
                );
            }
        }
        if def["paged"] == true {
            properties.insert(
                "limit".into(),
                json!({"type":"integer","minimum":1,"maximum":MAX_PAGE,"default":PAGE}),
            );
            properties.insert("cursor".into(), json!({"type":"string"}));
        }
        let scoped = def["document"] == true;
        if scoped {
            for key in ["document_id", "path"] {
                properties.insert(key.into(), json!({"type":"string","minLength":1}));
            }
        }
        let mut schema = json!({"type":"object","properties":properties,"required":required,"additionalProperties":false});
        if scoped {
            schema["anyOf"] = json!([{"required":["document_id"]},{"required":["path"]}]);
        }
        tools.push(json!({"name":def["name"],"description":def["description"],"inputSchema":schema,
            "annotations":{"readOnlyHint":read,"destructiveHint":destructive,"idempotentHint":true,"openWorldHint":false},
            "x_destructive":destructive,"x_implemented":available}));
    }
    json!({"version":VERSION,"generated_from":"office-mcp/src/catalog.json + MCP_SPEC.md §§2–4",
        "common":{"error_codes":["not_found","revision_conflict","validation_failed","confirmation_required","confirmation_mismatch","permission_denied","unsupported","formula_error","rate_limited"]},"tools":tools})
}

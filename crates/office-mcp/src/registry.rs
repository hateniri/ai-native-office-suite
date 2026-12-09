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

fn input_schema(definition: &Value) -> Value {
    let id = json!({"type":"string","minLength":1});
    match definition.as_str() {
        Some("master_rows") => {
            let row = json!({"type":"object","required":["sheet","row_id"],"oneOf":[{"required":["path"]},{"required":["document_id"]}],
                "properties":{"path":id,"document_id":id,"sheet":id,"row_id":id},"additionalProperties":false});
            json!({"type":"object","properties":{"company":row,"partner":row},"additionalProperties":false})
        }
        Some("block_range") => json!({"oneOf":[
            {"type":"object","properties":{"block_id":id},"required":["block_id"],"additionalProperties":false},
            {"type":"object","properties":{"heading_id":id},"required":["heading_id"],"additionalProperties":false},
            {"type":"object","properties":{"start_block_id":id,"end_block_id":id},"additionalProperties":false}
        ]}),
        Some("block_position") => json!({"oneOf":[
            {"type":"object","properties":{"before_block_id":id},"required":["before_block_id"],"additionalProperties":false},
            {"type":"object","properties":{"after_block_id":id},"required":["after_block_id"],"additionalProperties":false},
            {"type":"object","properties":{"parent_block_id":id,"index":{"type":"integer","minimum":0}},"additionalProperties":false}
        ]}),
        Some("block") => json!({"type":"object","required":["type"],"properties":{
            "id":id, "type":{"type":"string"}, "attrs":{"type":"object"},
            "content":{"type":"array"}, "children":{"type":"array"}},
            "description":"別紙1のブロック。挿入時に省略した ID はコアが発行します。"}),
        Some(ty) => json!({"type":ty}),
        None => definition.clone(),
    }
}

/// The same definition table drives discovery, argument validation and the
/// published JSON catalog. Planned tools appear only in the latter.
pub fn catalog() -> Value {
    let definitions: Vec<Value> = serde_json::from_str(include_str!("catalog.json")).unwrap();
    let prepare = definitions
        .iter()
        .find(|d| d["name"] == "signing_prepare")
        .unwrap();
    let mut plan = Map::new();
    for (name, ty) in prepare["inputs"].as_object().unwrap() {
        if name != "document_id?" {
            plan.insert(name.trim_end_matches('?').into(), input_schema(ty));
        }
    }
    let signing_plan = json!({"type":"object","required":["signers"],"additionalProperties":false,"properties":plan});
    let mut tools = Vec::new();
    for def in definitions {
        let available = def["available"] == true;
        let read = def["access"] == "read";
        let destructive = def["access"] == "confirm";
        let mut properties = Map::new();
        let mut required = vec![];
        for (name, ty) in def["inputs"].as_object().unwrap() {
            let key = name.trim_end_matches('?');
            properties.insert(key.into(), input_schema(ty));
            if def["name"] == "workflow_start" && key == "params" {
                let mut signing = signing_plan.clone();
                let options = signing["properties"].as_object_mut().unwrap();
                options.remove("finalized_id");
                let mut flat = ty.clone();
                flat["properties"]
                    .as_object_mut()
                    .unwrap()
                    .extend(options.clone());
                flat["required"]
                    .as_array_mut()
                    .unwrap()
                    .push(json!("signers"));
                let mut nested = ty.clone();
                nested["properties"]["signing"] = signing;
                nested["required"]
                    .as_array_mut()
                    .unwrap()
                    .push(json!("signing"));
                let preset = json!({"type":"object","required":["template_id","preset_id","roles"],"additionalProperties":false,
                    "properties":{"template_id":{"type":"string","pattern":"^pack:"},"preset_id":{"type":"string","minLength":1},
                                  "roles":{"type":"object","additionalProperties":{"type":"string"}}}});
                properties.insert(
                    key.into(),
                    json!({"oneOf":[ty,signing_plan,flat,nested,preset]}),
                );
            }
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
            if def["requires_idempotency_key"] == true {
                required.push("idempotency_key");
            }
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
            if def["name"] == "validate_form" {
                schema["oneOf"] = json!([
                    {"required":["template_id","data"],"properties":{"rule_set":{"const":"pack"},"path":false,"document_id":false}},
                    {"anyOf":[{"required":["document_id"]},{"required":["path"]}],"properties":{"template_id":false,"data":false,"masters":false}}
                ]);
                schema.as_object_mut().unwrap().remove("anyOf");
            }
        } else if let Some(selectors) = def["selectors"].as_array() {
            schema["oneOf"] = json!(
                selectors
                    .iter()
                    .map(|s| json!({"required":[s]}))
                    .collect::<Vec<_>>()
            );
        }
        tools.push(json!({"name":def["name"],"description":def["description"],"inputSchema":schema,
            "annotations":{"readOnlyHint":read,"destructiveHint":destructive,"idempotentHint":def["idempotent"].as_bool().unwrap_or(true),"openWorldHint":false},
            "x_destructive":destructive,"x_implemented":available}));
    }
    json!({"version":VERSION,"generated_from":"office-mcp/src/catalog.json + MCP_SPEC.md §§2–4",
        "common":{"error_codes":["not_found","revision_conflict","validation_failed","confirmation_required","confirmation_mismatch","permission_denied","unsupported","formula_error","rate_limited","pdf_generation_failed"]},"tools":tools})
}

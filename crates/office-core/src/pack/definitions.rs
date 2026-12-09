use super::{Error, Result};
use crate::{Extra, Format};
use chrono::{DateTime, NaiveDate, TimeDelta, Utc};
use serde::{Deserialize, Deserializer, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

pub const APPROVAL_VERSION: &str = "1";

#[derive(Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "lowercase")]
enum FieldType {
    Text,
    Date,
    Integer,
    Boolean,
}
impl FieldType {
    fn accepts(&self, value: &Value) -> bool {
        match self {
            Self::Text => value.is_string(),
            Self::Boolean => value.is_boolean(),
            Self::Integer => value
                .as_number()
                .is_some_and(|n| !n.to_string().contains(['.', 'e', 'E'])),
            Self::Date => value.as_str().is_some_and(|s| {
                s.len() == 10
                    && s.as_bytes()[4] == b'-'
                    && s.as_bytes()[7] == b'-'
                    && NaiveDate::parse_from_str(s, "%Y-%m-%d").is_ok()
            }),
        }
    }
}

fn present<'de, T: Deserialize<'de>, D: Deserializer<'de>>(
    d: D,
) -> std::result::Result<Option<T>, D::Error> {
    T::deserialize(d).map(Some)
}
#[derive(Deserialize, Serialize)]
pub(super) struct Field {
    pub(super) name: String,
    #[serde(rename = "type")]
    ty: FieldType,
    required: bool,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    default: Option<Value>,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    master: Option<Master>,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    fill: Option<Fill>,
}
impl Field {
    pub(super) fn displayed(&self, value: &str) -> Value {
        match self.ty {
            FieldType::Integer | FieldType::Boolean => {
                serde_json::from_str(value).unwrap_or_else(|_| json!(value))
            }
            _ => json!(value),
        }
    }
}
#[derive(Deserialize, Serialize)]
struct Master {
    source: String,
    property: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Fill {
    Today,
    DocumentNumber,
}

#[derive(Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub(super) enum Severity {
    Warning,
    Error,
}
#[derive(Deserialize, Serialize)]
#[serde(tag = "kind")]
pub(super) enum Rule {
    #[serde(rename = "max_length")]
    Length {
        field: String,
        limit: u64,
        message: String,
        severity: Severity,
    },
    #[serde(rename = "invoice-jp")]
    Invoice { severity: Severity },
}
#[derive(Deserialize, Serialize)]
pub struct Preset {
    pub id: String,
    graph_id: String,
    graph_version: String,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    deadline_after_hours: Option<i64>,
    steps: Vec<Step>,
}
#[derive(Deserialize, Serialize)]
struct Step {
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    kind: Option<String>,
    step_id: String,
    title: String,
    assignees: Vec<String>,
    mode: String,
    quorum: String,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    deadline_after_hours: Option<i64>,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    remind_on_deadline: Option<bool>,
}
fn deadline(at: DateTime<Utc>, hours: Option<i64>, path: &str) -> Result<Option<DateTime<Utc>>> {
    hours
        .map(|h| {
            h.checked_mul(3600)
                .filter(|s| *s > 0)
                .and_then(TimeDelta::try_seconds)
                .and_then(|d| at.checked_add_signed(d))
                .ok_or_else(|| Error::at(path, "期限は表現可能な正の時間数です。"))
        })
        .transpose()
}
impl Preset {
    fn validate(&self, path: &str) -> Result<()> {
        if self.graph_id != "approval" || self.graph_version != APPROVAL_VERSION {
            return Err(Error::at(path, "未対応のグラフまたはグラフ版です。"));
        }
        deadline(Utc::now(), self.deadline_after_hours, path)?;
        if self.steps.is_empty() || self.steps.len() > 100 {
            return Err(Error::at(path, "承認手順は1〜100件です。"));
        }
        let mut ids = BTreeSet::new();
        for (i, s) in self.steps.iter().enumerate() {
            let path = format!("{path}/steps/{i}");
            let roles: BTreeSet<_> = s.assignees.iter().collect();
            if s.kind.as_deref().is_some_and(|k| k != "approval") {
                return Err(Error::at(&path, "承認以外の手順は登録できません。"));
            }
            if s.step_id.trim().is_empty()
                || !ids.insert(&s.step_id)
                || s.title.trim().is_empty()
                || roles.is_empty()
                || roles.len() > 1000
                || roles.len() != s.assignees.len()
                || roles.iter().any(|r| r.trim().is_empty())
            {
                return Err(Error::at(
                    &path,
                    "手順 ID、表示名、重複のない役割名が必要です。",
                ));
            }
            if !matches!(
                (s.mode.as_str(), s.quorum.as_str()),
                ("sequential", "all") | ("parallel", "all" | "any" | "majority")
            ) {
                return Err(Error::at(&path, "承認の順序・定足数が不正です。"));
            }
            deadline(Utc::now(), s.deadline_after_hours, &path)?;
            if s.remind_on_deadline
                .is_some_and(|v| v != s.deadline_after_hours.is_some())
            {
                return Err(Error::at(&path, "催促と手順期限が一致しません。"));
            }
        }
        Ok(())
    }
    /// Only these built-in graph parameters cross into the workflow engine.
    pub fn bind(
        &self,
        roles: &BTreeMap<String, String>,
        at: DateTime<Utc>,
        allowed: impl Fn(&str) -> bool,
    ) -> Result<Value> {
        let expected: BTreeSet<_> = self.steps.iter().flat_map(|s| s.assignees.iter()).collect();
        let distinct: BTreeSet<_> = roles.values().collect();
        if expected != roles.keys().collect()
            || distinct.len() != roles.len()
            || !distinct
                .iter()
                .all(|actor| crate::auth::human_id(actor) && allowed(actor))
        {
            return Err(Error::at(
                "/roles",
                "各役割に、承認権限のある相異なる本人を指定してください。",
            ));
        }
        let mut steps = Vec::new();
        for s in &self.steps {
            let actors: Vec<_> = s.assignees.iter().map(|r| &roles[r]).collect();
            steps.push(json!({"step_id":s.step_id,"title":s.title,"assignees":actors,"mode":s.mode,"quorum":s.quorum,
                "deadline":deadline(at,s.deadline_after_hours,&s.step_id)?}));
        }
        Ok(
            json!({"steps":steps,"deadline":deadline(at,self.deadline_after_hours,"/deadline_after_hours")?}),
        )
    }
}
pub(super) struct Definitions {
    pub fields: Vec<Field>,
    pub rules: Vec<Rule>,
    pub presets: Vec<Preset>,
}
fn array<T: DeserializeOwned>((path, value): (&str, Value), key: &str) -> Result<Vec<T>> {
    let path = format!("{path}/{key}");
    let rows = value
        .get(key)
        .and_then(Value::as_array)
        .ok_or_else(|| Error::at(&path, "配列が必要です。"))?;
    rows.iter()
        .enumerate()
        .map(|(i, v)| {
            serde_path_to_error::deserialize(v.clone())
                .map_err(|e| Error::at(&format!("{path}/{i}/{}", e.path()), e.inner()))
        })
        .collect()
}
impl Definitions {
    pub fn read(
        fields: (&str, Value),
        checks: (&str, Value),
        workflows: (&str, Value),
        slots: &BTreeSet<String>,
        format: Format,
    ) -> Result<Self> {
        let (fp, cp, wp) = (fields.0, checks.0, workflows.0);
        let fields: Vec<Field> = array(fields, "fields")?;
        let rules: Vec<Rule> = array(checks, "rules")?;
        let presets: Vec<Preset> = array(workflows, "presets")?;
        let mut names = BTreeSet::new();
        for (i, f) in fields.iter().enumerate() {
            let path = format!("{fp}/fields/{i}");
            if f.name.trim().is_empty() || !names.insert(f.name.clone()) {
                return Err(Error::at(&path, "空または重複した欄名です。"));
            }
            if f.default.as_ref().is_some_and(|v| !f.ty.accepts(v)) {
                return Err(Error::at(&path, "既定値の型が一致しません。"));
            }
            if let Some(m) = &f.master
                && (f.fill.is_some()
                    || f.ty != FieldType::Text
                    || !matches!(
                        (m.source.as_str(), m.property.as_str()),
                        ("company" | "partner", "name") | ("company", "representative_name")
                    ))
            {
                return Err(Error::at(&path, "マスタの型・属性・補完指定が不正です。"));
            }
            if matches!(f.fill, Some(Fill::Today)) && f.ty != FieldType::Date
                || matches!(f.fill, Some(Fill::DocumentNumber)) && f.ty != FieldType::Text
            {
                return Err(Error::at(&path, "補完指定と型が一致しません。"));
            }
        }
        if let Some(name) = names.symmetric_difference(slots).next() {
            return Err(Error::at(
                fp,
                format!("テンプレートと欄の定義が一致しません ({name})"),
            ));
        }
        for (i, r) in rules.iter().enumerate() {
            let valid = match r {
                Rule::Length {
                    field,
                    limit,
                    message,
                    ..
                } => {
                    *limit > 0
                        && !message.trim().is_empty()
                        && fields
                            .iter()
                            .any(|f| f.name == *field && f.ty == FieldType::Text)
                }
                Rule::Invoice { severity } => {
                    *severity == Severity::Error && format == Format::Jsheet
                }
            };
            if !valid {
                return Err(Error::at(
                    &format!("{cp}/rules/{i}"),
                    "チェック規則の引数が不正です。",
                ));
            }
        }
        let mut ids = BTreeSet::new();
        for (i, p) in presets.iter().enumerate() {
            let path = format!("{wp}/presets/{i}");
            if p.id.trim().is_empty() || !ids.insert(&p.id) {
                return Err(Error::at(&path, "空または重複したプリセット ID です。"));
            }
            p.validate(&path)?;
        }
        Ok(Self {
            fields,
            rules,
            presets,
        })
    }
    pub fn needs_number(&self, data: &Value) -> bool {
        self.fields.iter().any(|f| {
            matches!(f.fill, Some(Fill::DocumentNumber)) && data["fields"].get(&f.name).is_none()
        })
    }
    pub fn invoice(&self) -> bool {
        self.rules.iter().any(|r| matches!(r, Rule::Invoice { .. }))
    }

    pub fn resolve(&self, data: &Value, bindings: &Bindings) -> Result<Resolved> {
        let empty = Extra::new();
        let input = data
            .get("fields")
            .map(|v| {
                v.as_object()
                    .ok_or_else(|| Error::at("/data/fields", "オブジェクトが必要です。"))
            })
            .transpose()?
            .unwrap_or(&empty);
        if let Some(key) = input
            .keys()
            .find(|k| !self.fields.iter().any(|f| &f.name == *k))
        {
            return Err(Error::at(
                &format!("/data/fields/{key}"),
                "未定義の欄です。",
            ));
        }
        let mut fields = Extra::new();
        let mut warnings = Vec::new();
        for f in &self.fields {
            let value = input
                .get(&f.name)
                .cloned()
                .or_else(|| {
                    if let Some(m) = &f.master {
                        let master = if m.source == "company" {
                            &bindings.company
                        } else {
                            &bindings.partner
                        };
                        master.get(&m.property).cloned()
                    } else {
                        match f.fill {
                            Some(Fill::Today) => Some(json!(bindings.today)),
                            Some(Fill::DocumentNumber) => {
                                bindings.document_number.as_ref().map(|n| json!(n))
                            }
                            None => None,
                        }
                    }
                })
                .or_else(|| f.default.clone())
                .unwrap_or(Value::Null);
            let path = format!("/data/fields/{}", f.name);
            if value.is_null() || value.as_str().is_some_and(|s| s.trim().is_empty()) {
                if f.required {
                    return Err(Error::at(&path, "必須欄が未入力です。"));
                }
                fields.insert(f.name.clone(), json!(""));
            } else if !f.ty.accepts(&value) {
                return Err(Error::at(&path, "欄の型または日付が不正です。"));
            } else {
                fields.insert(f.name.clone(), value);
            }
        }
        for r in &self.rules {
            if let Rule::Length {
                field,
                limit,
                message,
                severity,
            } = r
                && fields[field]
                    .as_str()
                    .is_some_and(|s| s.chars().count() as u64 > *limit)
            {
                let issue = Error::at(&format!("/data/fields/{field}"), message);
                if *severity == Severity::Error {
                    return Err(issue);
                }
                warnings.push(issue);
            }
        }
        Ok(Resolved { fields, warnings })
    }
}

pub struct Bindings {
    pub company: Extra,
    pub partner: Extra,
    pub today: NaiveDate,
    pub document_number: Option<String>,
}
impl Default for Bindings {
    fn default() -> Self {
        Self {
            company: Extra::new(),
            partner: Extra::new(),
            today: chrono::Local::now().date_naive(),
            document_number: None,
        }
    }
}
#[derive(Serialize)]
pub struct Resolved {
    pub fields: Extra,
    pub warnings: Vec<Error>,
}

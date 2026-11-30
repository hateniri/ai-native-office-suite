use super::{QuarantinedPlugin, Rejection};
use office_core::snapshot::digest;
use rusqlite::{Row, types::ValueRef};
use serde_json::json;

pub(super) const SELECT: &str = "SELECT rowid,id,generation,source,manifest FROM plugins";

/// Read SQLite's native values first. TEXT may contain bytes that are not UTF-8.
pub(super) struct StoredRow<'a> {
    pub rowid: i64,
    pub id: ValueRef<'a>,
    generation: ValueRef<'a>,
    pub source: ValueRef<'a>,
    manifest: ValueRef<'a>,
}

pub(super) struct Fields<'a> {
    pub id: &'a str,
    pub generation: &'a str,
    pub source: Option<&'a str>,
    pub manifest: Option<&'a [u8]>,
}

pub(super) struct ColumnError {
    name: &'static str,
    rejection: Rejection,
}

impl ColumnError {
    fn new(name: &'static str, value: ValueRef<'_>, expected: &str) -> Self {
        let kind = value.data_type();
        Self {
            name,
            rejection: Rejection::new(
                "unreadable_column",
                format!("保存列 {name} には {expected} が必要です（SQLite型 {kind}）。"),
            ),
        }
    }
}

impl<'a> StoredRow<'a> {
    pub fn read(row: &'a Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            rowid: row.get(0)?,
            id: row.get_ref(1)?,
            generation: row.get_ref(2)?,
            source: row.get_ref(3)?,
            manifest: row.get_ref(4)?,
        })
    }

    pub fn decode(&self) -> Result<Fields<'a>, ColumnError> {
        let text = |name, v: ValueRef<'a>| {
            v.as_str()
                .map_err(|_| ColumnError::new(name, v, "UTF-8 の TEXT"))
        };
        Ok(Fields {
            id: text("id", self.id)?,
            generation: text("generation", self.generation)?,
            source: self.source.as_str_or_null().map_err(|_| {
                ColumnError::new("source", self.source, "UTF-8 の TEXT または NULL")
            })?,
            manifest: self.manifest.as_bytes_or_null().map_err(|_| {
                ColumnError::new("manifest", self.manifest, "TEXT・BLOB または NULL")
            })?,
        })
    }

    pub fn removed(&self) -> bool {
        self.manifest == ValueRef::Null
    }

    pub fn quarantine(&self, error: ColumnError) -> QuarantinedPlugin {
        // Tag each digest with its SQLite storage class so TEXT and BLOB with
        // identical bytes are distinct. A reused rowid alone cannot match.
        let cells = [self.id, self.generation, self.source, self.manifest].map(|value| {
            let hash = match value {
                ValueRef::Null => digest(&[]),
                ValueRef::Integer(n) => digest(&n.to_be_bytes()),
                ValueRef::Real(n) => digest(&n.to_bits().to_be_bytes()),
                ValueRef::Text(bytes) | ValueRef::Blob(bytes) => digest(bytes),
            };
            (value.data_type().to_string(), hash)
        });
        let fingerprint = digest(json!(cells).to_string().as_bytes());
        QuarantinedPlugin {
            plugin_id: self.id.as_str().ok().map(str::to_owned),
            row_ref: Some(format!("{}:{fingerprint}", self.rowid)),
            column: Some(error.name),
            rejection: error.rejection,
            conflicts_with: None,
        }
    }
}

use crate::{Block, BlockKind, Document, Id, Issue, IssueTarget, Sheet, TableSheet};
use chrono::{DateTime, NaiveDate};
use serde_json::Value;
use std::collections::{HashMap, HashSet};

/// Inspect a document without changing it. Broken references remain editable.
pub fn validate(doc: &Document) -> Vec<Issue> {
    let mut check = Check {
        issues: doc.warnings().to_vec(),
        ids: HashMap::new(),
    };
    let document = IssueTarget::Document(doc.id());
    check.id(doc.id(), "/id", document.clone());
    check.required(&doc.meta().title, "/meta/title", document.clone());
    check.required(&doc.meta().language, "/meta/language", document.clone());
    match doc {
        Document::Doc(d) => check.blocks(&d.blocks, "/blocks"),
        Document::Sheet(book) => {
            if book.sheets.is_empty() {
                check.issue(
                    "required",
                    "/sheets",
                    "at least one sheet is required",
                    Some(document),
                )
            }
            let mut names = HashSet::new();
            for (i, sheet) in book.sheets.iter().enumerate() {
                let path = format!("/sheets/{i}");
                let (id, name) = match sheet {
                    Sheet::Table(t) => {
                        check.table(t, &path);
                        (t.id, t.name.as_str())
                    }
                    Sheet::Layout(l) => {
                        let mut refs = HashSet::new();
                        for (j, cell) in l.cells.iter().enumerate() {
                            if !refs.insert(&cell.reference) {
                                check.issue(
                                    "duplicate_cell",
                                    &format!("{path}/cells/{j}/ref"),
                                    "duplicate layout cell reference",
                                    Some(IssueTarget::LayoutCell {
                                        sheet: l.id,
                                        reference: cell.reference.clone(),
                                    }),
                                );
                            }
                        }
                        (l.id, l.name.as_str())
                    }
                    Sheet::Unknown { raw } => {
                        if let Some(id) = raw
                            .get("id")
                            .and_then(Value::as_str)
                            .and_then(|s| s.parse().ok())
                        {
                            check.id(id, &path, IssueTarget::Sheet(id))
                        }
                        if let Some(name) = raw.get("name").and_then(Value::as_str) {
                            names.insert(name);
                        }
                        continue;
                    }
                };
                check.id(id, &path, IssueTarget::Sheet(id));
                check.required(name, &format!("{path}/name"), IssueTarget::Sheet(id));
                if !names.insert(name) {
                    check.issue(
                        "duplicate_name",
                        &path,
                        "duplicate sheet name",
                        Some(IssueTarget::Sheet(id)),
                    )
                }
            }
            let mut ranges = HashSet::new();
            for (i, r) in book.named_ranges.iter().enumerate() {
                let path = format!("/named_ranges/{i}");
                if !ranges.insert(&r.name) {
                    check.issue(
                        "duplicate_name",
                        &path,
                        "duplicate range name",
                        Some(IssueTarget::NamedRange(r.name.clone())),
                    )
                }
                if let Some(t) = &r.target
                    && !names.contains(t.sheet.as_str())
                {
                    check.issue(
                        "missing_sheet",
                        &path,
                        &t.sheet,
                        Some(IssueTarget::NamedRange(r.name.clone())),
                    )
                }
            }
        }
        Document::Slides(deck) => {
            let mut layouts: HashSet<_> = [
                "title",
                "title-and-body",
                "two-column",
                "image-full",
                "section",
                "blank",
            ]
            .into_iter()
            .collect();
            layouts.extend(deck.layouts.iter().map(|l| l.name.as_str()));
            for (i, slide) in deck.slides.iter().enumerate() {
                let path = format!("/slides/{i}");
                check.id(slide.id, &path, IssueTarget::Slide(slide.id));
                if !layouts.contains(slide.layout.as_str()) {
                    check.issue(
                        "missing_layout",
                        &format!("{path}/layout"),
                        &slide.layout,
                        Some(IssueTarget::Slide(slide.id)),
                    )
                }
                for (j, group) in slide.blocks.iter().enumerate() {
                    check.blocks(&group.items, &format!("{path}/blocks/{j}/items"))
                }
                check.blocks(&slide.notes_blocks, &format!("{path}/notes_blocks"));
            }
        }
    }
    if let Some(contents) = doc.package() {
        check
            .issues
            .extend(crate::package::missing_assets(doc, contents));
    }
    check.issues
}

struct Check {
    issues: Vec<Issue>,
    ids: HashMap<Id, String>,
}
impl Check {
    fn issue(&mut self, code: &'static str, path: &str, reason: &str, target: Option<IssueTarget>) {
        let mut issue = Issue::new(code, path, reason);
        issue.target = target;
        self.issues.push(issue)
    }
    fn required(&mut self, s: &str, path: &str, target: IssueTarget) {
        if s.is_empty() {
            self.issue("required", path, "empty required field", Some(target))
        }
    }
    fn id(&mut self, id: Id, path: &str, target: IssueTarget) {
        if let Some(previous) = self.ids.get(&id) {
            self.issue(
                "duplicate_id",
                path,
                &format!("{id} also at {previous}"),
                Some(target),
            )
        } else {
            self.ids.insert(id, path.to_owned());
        }
    }
    fn blocks(&mut self, blocks: &[Block], parent: &str) {
        for (i, b) in blocks.iter().enumerate() {
            let path = format!("{parent}/{i}");
            if let Some(id) = b.id() {
                self.id(id, &path, IssueTarget::Block(id))
            } else {
                self.issue("invalid_id", &path, "invalid block ID", None)
            }
            if let Block::Known(block) = b
                && block.kind == BlockKind::Heading
                && !block.attrs.is_empty()
                && !block
                    .attrs
                    .get("level")
                    .and_then(Value::as_u64)
                    .is_some_and(|n| (1..=6).contains(&n))
            {
                self.issue(
                    "heading_level",
                    &path,
                    "heading level must be 1 through 6",
                    Some(IssueTarget::Block(block.id)),
                )
            }
            self.blocks(b.children(), &format!("{path}/children"));
        }
    }
    fn table(&mut self, t: &TableSheet, path: &str) {
        let mut names = HashSet::new();
        let mut columns = HashMap::new();
        for (i, col) in t.columns.iter().enumerate() {
            let p = format!("{path}/columns/{i}");
            self.id(col.id, &p, IssueTarget::Column(col.id));
            self.required(&col.name, &format!("{p}/name"), IssueTarget::Column(col.id));
            if !names.insert(&col.name) {
                self.issue(
                    "duplicate_name",
                    &p,
                    "duplicate column name",
                    Some(IssueTarget::Column(col.id)),
                )
            }
            columns.insert(col.id.to_string(), col);
        }
        for (i, row) in t.rows.iter().enumerate() {
            let p = format!("{path}/rows/{i}");
            self.id(row.id, &p, IssueTarget::Row(row.id));
            let target = |column: &str| {
                Some(IssueTarget::TableCell {
                    row: row.id,
                    column: column.into(),
                })
            };
            for col in &t.columns {
                let key = col.id.to_string();
                let cell = format!("{p}/cells/{key}");
                match row.cells.get(&key) {
                    None => self.issue(
                        "missing_cell",
                        &cell,
                        "use explicit null for an empty cell",
                        target(&key),
                    ),
                    Some(v) if !valid_cell(col, v) => self.issue(
                        "cell_type",
                        &cell,
                        &format!("invalid value for {}", col.name),
                        target(&key),
                    ),
                    _ => {}
                }
            }
            for key in row.cells.keys().filter(|k| !columns.contains_key(*k)) {
                self.issue(
                    "unknown_column",
                    &format!("{p}/cells/{key}"),
                    "no corresponding column",
                    target(key),
                )
            }
        }
    }
}

pub(crate) fn valid_cell(col: &crate::Column, v: &Value) -> bool {
    if v.is_null() {
        return true;
    }
    if col.is_computed() {
        return false;
    }
    match col.column_type.as_str() {
        "number" => v.is_number(),
        "currency" => v.is_i64() || v.is_u64(),
        "bool" => v.is_boolean(),
        "text" => {
            v.is_string()
                || (v.is_array()
                    && (crate::json::typed::<Vec<crate::Inline>>(v).is_ok()
                        || crate::json::typed::<Vec<Block>>(v).is_ok()))
        }
        "link" | "attachment" => v.is_string(),
        "date" => v
            .as_str()
            .is_some_and(|s| s.len() == 10 && NaiveDate::parse_from_str(s, "%Y-%m-%d").is_ok()),
        "datetime" => v
            .as_str()
            .is_some_and(|s| DateTime::parse_from_rfc3339(s).is_ok()),
        "enum" => v.as_str().is_some_and(|s| {
            col.values
                .as_ref()
                .is_some_and(|values| values.iter().any(|e| e == s))
        }),
        _ => true, // A future column type owns its value representation.
    }
}

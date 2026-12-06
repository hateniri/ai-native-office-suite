use crate::{
    Block, BlockKind, Document, Inline, InlineKind, InlineValue, Issue, IssueTarget,
    PackageContents, Sheet,
};
use serde_json::Value;

pub(crate) fn missing_assets(doc: &Document, contents: &PackageContents) -> Vec<Issue> {
    let mut check = References {
        contents,
        issues: Vec::new(),
    };
    match doc {
        Document::Doc(d) => check.blocks(&d.blocks, "/blocks"),
        Document::Slides(deck) => {
            for (i, slide) in deck.slides.iter().enumerate() {
                for (j, group) in slide.blocks.iter().enumerate() {
                    check.blocks(&group.items, &format!("/slides/{i}/blocks/{j}/items"));
                }
                check.blocks(&slide.notes_blocks, &format!("/slides/{i}/notes_blocks"));
            }
        }
        Document::Sheet(book) => {
            for (i, sheet) in book.sheets.iter().enumerate() {
                match sheet {
                    Sheet::Table(table) => {
                        for col in &table.columns {
                            let key = col.id.to_string();
                            for (j, row) in table.rows.iter().enumerate() {
                                let Some(v) = row.cells.get(&key) else {
                                    continue;
                                };
                                let path = format!("/sheets/{i}/rows/{j}/cells/{key}");
                                let target = IssueTarget::TableCell {
                                    row: row.id,
                                    column: key.clone(),
                                };
                                match col.column_type.as_str() {
                                    "attachment" | "link" => {
                                        check.reference(v.as_str(), &path, &target)
                                    }
                                    "text" => check.rich_cell(v, &path, &target),
                                    _ => {}
                                }
                            }
                        }
                    }
                    Sheet::Layout(layout) => {
                        for (j, cell) in layout.cells.iter().enumerate() {
                            check.rich_cell(
                                &cell.value,
                                &format!("/sheets/{i}/cells/{j}/value"),
                                &IssueTarget::LayoutCell {
                                    sheet: layout.id,
                                    reference: cell.reference.clone(),
                                },
                            );
                        }
                    }
                    Sheet::Unknown { .. } => {}
                }
            }
        }
    }
    check.issues
}

struct References<'a> {
    contents: &'a PackageContents,
    issues: Vec<Issue>,
}

impl References<'_> {
    fn reference(&mut self, value: Option<&str>, path: &str, target: &IssueTarget) {
        if let Some(src) = value
            && src.starts_with("assets/")
            && !self.contents.files.contains_key(src)
        {
            let mut issue = Issue::new(
                "missing_asset",
                path,
                format!("missing package asset: {src}"),
            );
            issue.target = Some(target.clone());
            self.issues.push(issue);
        }
    }

    fn blocks(&mut self, blocks: &[Block], parent: &str) {
        for (i, block) in blocks.iter().enumerate() {
            let Block::Known(b) = block else { continue };
            let path = format!("{parent}/{i}");
            let target = IssueTarget::Block(b.id);
            let key = match b.kind {
                BlockKind::Image => Some("src"),
                BlockKind::Embed => Some("source"),
                _ => None,
            };
            if let Some(key) = key {
                self.reference(
                    b.attrs.get(key).and_then(Value::as_str),
                    &format!("{path}/attrs/{key}"),
                    &target,
                );
            }
            self.inlines(&b.content, &format!("{path}/content"), &target);
            self.blocks(&b.children, &format!("{path}/children"));
        }
    }

    fn inlines(&mut self, items: &[Inline], parent: &str, target: &IssueTarget) {
        for (i, item) in items.iter().enumerate() {
            match &item.kind {
                InlineKind::Known(InlineValue::Image { src, .. }) => {
                    self.reference(Some(src), &format!("{parent}/{i}/src"), target)
                }
                InlineKind::Known(InlineValue::Link { href, content }) => {
                    self.reference(Some(href), &format!("{parent}/{i}/href"), target);
                    self.inlines(content, &format!("{parent}/{i}/content"), target);
                }
                _ => {}
            }
        }
    }

    fn rich_cell(&mut self, value: &Value, path: &str, target: &IssueTarget) {
        if value.is_array() {
            if let Ok(items) = crate::json::typed::<Vec<Inline>>(value) {
                self.inlines(&items, path, target);
            } else if let Ok(blocks) = crate::json::typed::<Vec<Block>>(value) {
                self.blocks(&blocks, path);
            }
        }
    }
}

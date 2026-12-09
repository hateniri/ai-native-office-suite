use super::{Error, Result};
use crate::{Document, Sheet};
use serde_json::{Value, json};
use std::collections::BTreeSet;

fn plain<'a>(path: &str, bytes: &'a [u8]) -> Result<&'a str> {
    let text = std::str::from_utf8(bytes).map_err(|e| Error::at(path, e))?;
    let signatures: &[&[u8]] = &[
        b"MZ",
        b"\x7fELF",
        b"PK\x03\x04",
        b"PK\x05\x06",
        b"Rar!",
        b"7z\xbc\xaf",
        b"\x1f\x8b",
        b"\0asm",
        b"%PDF-",
        b"\xd0\xcf\x11\xe0",
    ];
    if signatures.iter().any(|s| bytes.starts_with(s))
        || bytes.get(257..262) == Some(b"ustar")
        || text.starts_with('\u{feff}')
        || text
            .chars()
            .any(|c| c.is_control() && !matches!(c, '\r' | '\n' | '\t'))
    {
        return Err(Error::at(path, "単体の UTF-8 テキストが必要です。"));
    }
    Ok(text)
}
pub(super) fn instructions(path: &str, bytes: &[u8]) -> Result<String> {
    let text = plain(path, bytes)?;
    let start = text.trim_start();
    let line = start
        .lines()
        .find(|s| !s.trim().is_empty() && !s.trim_start().starts_with("//"))
        .unwrap_or("")
        .trim();
    let lower = line.to_ascii_lowercase();
    let source = [
        "#!",
        "@echo ",
        "<?php",
        "<script",
        "javascript:",
        "(function(",
        "(() =>",
        "require(",
        "console.",
        "print(",
        "alert(",
        "<?xml",
        "<!doctype",
        "'use strict'",
        "\"use strict\"",
    ];
    let assignment = ["const ", "let ", "var ", "$"]
        .iter()
        .any(|p| line.starts_with(p))
        && line.contains('=');
    let declaration = ["function ", "def ", "sub "]
        .iter()
        .any(|p| lower.starts_with(p))
        && line.contains('(');
    let import = line.starts_with("from ") && line.contains(" import ")
        || line
            .strip_prefix("import ")
            .is_some_and(|s| s.split_whitespace().count() == 1 || s.contains(" from "));
    if source.iter().any(|p| lower.starts_with(p)) || assignment || declaration || import {
        return Err(Error::at(path, "AI 指示は自然言語の平文に限ります。"));
    }
    Ok(text.into())
}

fn normalized(s: &str) -> String {
    s.trim_start_matches("x-")
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect()
}
fn active(s: &str) -> bool {
    matches!(
        normalized(s).as_str(),
        "macro"
            | "macros"
            | "vba"
            | "script"
            | "scripts"
            | "javascript"
            | "executable"
            | "exec"
            | "execute"
            | "command"
            | "commands"
            | "hook"
            | "hooks"
            | "executionhook"
            | "executionhooks"
            | "run"
            | "onload"
            | "onopen"
            | "onimport"
            | "oninstall"
            | "postinstall"
            | "preinstall"
            | "onloadplugin"
            | "autofetchurl"
            | "requiredfeature"
            | "oncreate"
            | "onstart"
            | "onerror"
            | "autorun"
            | "pluginload"
            | "loadplugin"
            | "loadplugins"
            | "requireplugin"
            | "requiredplugins"
            | "pluginloader"
            | "entrypoint"
            | "action"
            | "actions"
            | "autofetch"
            | "autoload"
            | "autodownload"
            | "fetch"
            | "externalfetch"
            | "externalreference"
            | "externalreferences"
            | "requiredfeatures"
            | "requires"
            | "requiredcapabilities"
            | "requiredbehavior"
            | "requiredoperations"
    )
}
// Metadata is never interpreted. Recognize active directives in objects and
// discriminators, independently of spelling, nesting or the member filename.
pub(super) fn passive(path: &str, v: &Value) -> Result<()> {
    match v {
        Value::Array(items) => {
            for (i, item) in items.iter().enumerate() {
                passive(&format!("{path}/{i}"), item)?;
            }
        }
        Value::Object(obj) => {
            if obj.get("required") == Some(&Value::Bool(true)) {
                let known_field = path.split_once(".json/fields/").is_some_and(|(p, index)| {
                    p.starts_with("fields/")
                        && !index.is_empty()
                        && index.bytes().all(|b| b.is_ascii_digit())
                });
                if !known_field {
                    return Err(Error::at(path, "未知の必須動作を検証できません。"));
                }
            }
            let kind = v["type"].as_str().or_else(|| v["t"].as_str());
            if matches!(kind, Some("image" | "embed" | "iframe" | "external_image")) {
                for resource in [v, v.get("attrs").unwrap_or(&Value::Null)] {
                    for key in ["source", "src", "url", "href", "sheet"] {
                        if resource
                            .get(key)
                            .and_then(Value::as_str)
                            .is_some_and(|s| !s.is_empty() && !s.starts_with('#'))
                        {
                            return Err(Error::at(
                                path,
                                "外部の画像・埋め込み文書は自動取得できません。",
                            ));
                        }
                    }
                }
            }
            for (k, item) in obj {
                let loc = format!("{path}/{}", crate::json::escape_pointer(k));
                let tag = matches!(
                    k.as_str(),
                    "type" | "kind" | "t" | "op" | "operation" | "rel" | "behavior"
                );
                if active(k)
                    || tag && item.as_str().is_some_and(active)
                    || k == "$ref" && item.as_str().is_some_and(|s| !s.starts_with('#'))
                    || matches!(normalized(k).as_str(), "plugin" | "plugins")
                        && item.as_object().is_some_and(|o| {
                            o.keys().any(|k| {
                                matches!(
                                    normalized(k).as_str(),
                                    "load" | "module" | "entrypoint" | "src"
                                )
                            })
                        })
                {
                    return Err(Error::at(
                        &loc,
                        "実行・自動取得・未対応の必須動作は収録できません。",
                    ));
                }
                if k == "href"
                    && item.as_str().is_some_and(|s| {
                        let href = s.trim().to_ascii_lowercase();
                        href.starts_with("javascript:")
                            || href.starts_with("vbscript:")
                            || href.starts_with("data:")
                    })
                {
                    return Err(Error::at(&loc, "実行可能なリンクは収録できません。"));
                }
                if k == "markdown"
                    && let Some(raw) = item.as_str()
                {
                    opaque_markup(&loc, raw)?;
                }
                passive(&loc, item)?;
            }
        }
        _ => {}
    }
    Ok(())
}
fn opaque_markup(path: &str, raw: &str) -> Result<()> {
    // Only inert inline HTML formatting is needed in a data-only template.
    // Unknown Markdown directives are preserved unless they request behavior.
    for tag in raw.split('<').skip(1) {
        let tag = tag.trim_start_matches('/');
        if tag.starts_with(|c: char| c.is_ascii_alphabetic()) && tag.contains('>') {
            let name = tag
                .split_once('>')
                .unwrap()
                .0
                .trim_end_matches('/')
                .trim()
                .to_ascii_lowercase();
            if !matches!(
                name.as_str(),
                "b" | "i"
                    | "em"
                    | "strong"
                    | "u"
                    | "s"
                    | "sup"
                    | "sub"
                    | "br"
                    | "p"
                    | "span"
                    | "div"
                    | "small"
                    | "code"
                    | "ruby"
                    | "rt"
                    | "rp"
            ) {
                return Err(Error::at(path, "動作や外部参照を含み得る HTML です。"));
            }
        }
    }
    for line in raw.lines() {
        if let Some(kind) = line
            .trim_start()
            .strip_prefix(":::")
            .and_then(|s| s.split_whitespace().next())
            && active(kind)
        {
            return Err(Error::at(path, "実行指示を含むブロックです。"));
        }
    }
    Ok(())
}

pub(super) fn template(
    path: &str,
    bytes: &[u8],
    version: &str,
) -> Result<(Document, BTreeSet<String>)> {
    plain(path, bytes)?;
    let mut doc = crate::load_text(bytes)
        .map_err(|e| Error::at(&format!("{path}{}", e.location), e.message))?;
    if path.rsplit('.').next() != Some(doc.format().name()) || doc.version().as_str() != version {
        return Err(Error::at(
            path,
            "拡張子・文書形式・宣言された文書版が一致しません。",
        ));
    }
    match &doc {
        Document::Doc(d) => {
            passive(path, &json!(d.header))?;
            passive(path, &json!(d.blocks))?;
        }
        Document::Sheet(book) => {
            passive(path, &json!(book))?;
            for sheet in &book.sheets {
                match sheet {
                    Sheet::Table(t) => {
                        for col in &t.columns {
                            if let Some(f) = &col.formula {
                                formula(&format!("{path}/{}/{}", t.name, col.name), f)?;
                            }
                        }
                    }
                    Sheet::Layout(s) => {
                        for cell in &s.cells {
                            if let Some(f) = cell
                                .value
                                .as_str()
                                .filter(|s| s.trim_start().starts_with('='))
                            {
                                formula(&format!("{path}/{}/{}", s.name, cell.reference), f)?;
                            }
                        }
                    }
                    Sheet::Unknown { .. } => {
                        return Err(Error::at(path, "未対応のシートの動作は検証できません。"));
                    }
                }
            }
        }
        _ => return Err(Error::at(path, "未対応のテンプレート形式です。")),
    }
    let validate = |doc: &Document| {
        if let Some(e) = crate::validate(doc)
            .into_iter()
            .chain(crate::package::missing_assets(doc, &Default::default()))
            .find(|e| e.code != "non_nfc")
        {
            return Err(Error::at(&format!("{path}{}", e.location), e.message));
        }
        Ok(())
    };
    validate(&doc)?;
    if doc.version().major() == 0 {
        doc = crate::migrate(doc, version).map_err(|e| Error::at(path, e))?;
        validate(&doc)?;
    }
    let slots = crate::forms::template_fields(&doc)
        .map_err(|e| Error::at(&format!("{path}{}", e.location), e.message))?;
    Ok((doc, slots))
}

// Inspect call sites without evaluating a sheet (including unselected IF
// branches and formulas on empty tables). Quoted literals are inert.
fn formula(path: &str, src: &str) -> Result<()> {
    let mut word = String::new();
    let mut quoted = false;
    let mut escaped = false;
    for c in src.chars() {
        if quoted {
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                quoted = false;
            }
            continue;
        }
        if c == '"' {
            quoted = true;
            word.clear();
        } else if c.is_alphanumeric() || c == '_' || c == '.' {
            word.push(c);
        } else if !c.is_whitespace() {
            if c == '('
                && !word.is_empty()
                && !matches!(
                    word.to_ascii_uppercase().as_str(),
                    "IF" | "IFERROR"
                        | "SUM"
                        | "SUMIF"
                        | "SUMIFS"
                        | "COUNT"
                        | "COUNTA"
                        | "COUNTIF"
                        | "COUNTIFS"
                        | "AVERAGE"
                        | "MIN"
                        | "MAX"
                        | "AND"
                        | "OR"
                        | "NOT"
                        | "LOOKUP"
                        | "ABS"
                        | "INT"
                        | "LEFT"
                        | "RIGHT"
                        | "MID"
                        | "LEN"
                        | "CONCAT"
                        | "DATE"
                        | "TODAY"
                        | "EOMONTH"
                        | "ROUND"
                        | "ROUNDUP"
                        | "ROUNDDOWN"
                )
            {
                return Err(Error::at(path, format!("未対応の式関数 {word}")));
            }
            word.clear();
        }
    }
    Ok(())
}

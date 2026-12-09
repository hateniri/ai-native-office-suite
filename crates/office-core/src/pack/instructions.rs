use super::{Error, Result, content};
use serde_json::Value;

fn source_line(line: &str) -> bool {
    let line = line.trim();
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
    source.iter().any(|p| lower.starts_with(p)) || assignment || declaration || import
}

fn fence(line: &str) -> Option<&str> {
    let first = *line.as_bytes().first()?;
    if !matches!(first, b'`' | b'~') {
        return None;
    }
    let length = line.bytes().take_while(|&b| b == first).count();
    (length >= 3).then(|| &line[..length])
}

// Check embedded JSON objects even when prose or a fence surrounds them.
fn json_declarations(path: &str, mut text: &str) -> Result<()> {
    while let Some(start) = text.find('{') {
        let object = &text[start..];
        let mut values = serde_json::Deserializer::from_str(object).into_iter::<Value>();
        text = if let Some(Ok(value)) = values.next() {
            content::check_structure(path, &value, true)?;
            &object[values.byte_offset()..]
        } else {
            &object[1..]
        };
    }
    Ok(())
}

fn starts_mapping(line: &str) -> bool {
    line.starts_with(['{', '['])
        || line
            .trim_start_matches("- ")
            .split_once(':')
            .is_some_and(|(k, _)| {
                let key = k.trim();
                !key.is_empty()
                    && key
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"_-$.'\"".contains(&b))
            })
}

// Delimit block mappings within prose. When consecutive examples do not form
// one mapping, their individual entries still own their indented values.
fn mapping_blocks(mut text: &str, join_siblings: bool) -> impl Iterator<Item = &str> {
    std::iter::from_fn(move || {
        while !text.is_empty() {
            let mut lines = text.split_inclusive(['\r', '\n']);
            let first = lines.next().unwrap();
            let body = first.trim_start();
            if !starts_mapping(body) {
                text = &text[first.len()..];
                continue;
            }
            let indent = first.len() - body.len();
            let continuation = lines.take_while(|line| {
                let body = line.trim_start();
                let spaces = line.len() - body.len();
                body.is_empty()
                    || spaces > indent
                    || matches!(body.trim_end(), "}" | "]")
                    || join_siblings && spaces == indent && starts_mapping(body)
            });
            let length = first.len() + continuation.map(str::len).sum::<usize>();
            let (block, rest) = text.split_at(length);
            text = rest;
            return Some(block);
        }
        None
    })
}

fn check_mapping(path: &str, text: &str) -> Result<bool> {
    let Ok(value) = serde_yaml_ng::from_str::<Value>(text) else {
        return Ok(false);
    };
    content::check_structure(path, &value, true)?;
    Ok(true)
}

fn mapping_declarations(path: &str, text: &str) -> Result<()> {
    for block in mapping_blocks(text, true) {
        if check_mapping(path, block)? {
            continue;
        }
        for entry in mapping_blocks(block, false) {
            if check_mapping(path, entry)? {
                continue;
            }
            for line in entry
                .split(['\r', '\n'])
                .filter(|s| starts_mapping(s.trim_start()))
            {
                check_mapping(path, line)?;
            }
        }
    }
    Ok(())
}

pub(super) fn read(path: &str, bytes: &[u8]) -> Result<String> {
    let text = content::plain(path, bytes)?;
    json_declarations(path, text)?;
    mapping_declarations(path, text)?;

    let mut open = None;
    // A source line is exempt only once its matching closing fence is seen.
    let mut pending_source = false;
    let invalid = || Error::at(path, "AI 指示は自然言語の平文に限ります。");
    for line in text.split(['\r', '\n']) {
        if content::has_signature(line.trim_start().as_bytes()) {
            return Err(Error::at(
                path,
                "AI 指示に実行形式・アーカイブのシグネチャがあります。",
            ));
        }
        let marker = fence(line);
        if let Some(opening) = open {
            if marker.is_some_and(|m| m.starts_with(opening) && m == line.trim_end()) {
                open = None;
                pending_source = false;
            } else {
                pending_source = pending_source || source_line(line);
            }
        } else if marker.is_some() {
            open = marker;
        } else if source_line(line) {
            return Err(invalid());
        }
    }
    if pending_source {
        return Err(invalid());
    }
    Ok(text.into())
}

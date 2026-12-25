use crate::{JMD, JSHEET, JSLIDE, MIB, Result};

fn replace(input: &str, from: &str, to: &str) -> Result<String> {
    if input.matches(from).count() != 1 {
        return Err(format!("seed must have one occurrence of {from:?}").into());
    }
    Ok(input.replacen(from, to, 1))
}

fn cell(value: &str) -> Result<String> {
    replace(JSHEET, "sample", value)
}

pub fn formula(variant: &str) -> Result<String> {
    let depth = match variant {
        "cycle" => return cell("= A1"),
        "depth" => 64,
        "over" => 65,
        _ => return Err("unknown formula variant".into()),
    };
    cell(&format!("= {}1{}", "(".repeat(depth), ")".repeat(depth)))
}

pub fn structure(source: &str, variant: &str) -> Result<Vec<u8>> {
    let text = match (source, variant) {
        ("jmd", "bom") => format!("\u{feff}{JMD}"),
        ("jmd", "nul") => format!("{JMD}\0\n"),
        ("jmd", "utf8") => return Ok([JMD.as_bytes(), b"\xff\n"].concat()),
        ("jmd", "wrong-format") => replace(JMD, "format: jmd", "format: jsheet")?,
        ("jmd", "bad-id") => replace(JMD, "01KBY400000000000000000101", "not-an-id")?,
        ("jmd", "bad-date") => replace(JMD, "created_at: 2026-12-25", "created_at: 2026-02-30")?,
        ("jmd", "plugin") => format!("{JMD}\n::: plugin.\nsample\n:::\n"),
        ("jmd", "extra") => replace(JMD, "language:", "x-report: {rev: 3}\nlanguage:")?,
        ("jsheet", "duplicate") => {
            replace(JSHEET, r#""format":"#, r#""format": "jsheet", "format":"#)?
        }
        ("jsheet", "nfc") => replace(JSHEET, r#""format":"#, r#""é":1, "e\u0301":2, "format":"#)?,
        ("jsheet", "control") => cell(r"test\u0000")?,
        ("jsheet", "depth") => replace(
            JSHEET,
            r#""format":"#,
            &format!(
                r#""x-depth": {}0{}, "format":"#,
                "[".repeat(512),
                "]".repeat(512)
            ),
        )?,
        ("jsheet", "long") => cell(&"z".repeat(MIB + 1))?,
        ("jsheet", "version") => replace(JSHEET, r#""1.0""#, r#""one""#)?,
        ("jsheet", "grid") => replace(JSHEET, r#""columns": 2"#, r#""columns": -1"#)?,
        ("jsheet", "missing-value") => replace(JSHEET, r#", "value": "sample""#, "")?,
        ("jslide", "size") => replace(JSLIDE, "1280", "0")?,
        ("jslide", "missing-notes") => replace(JSLIDE, ",\n    \"notes\": \"\"", "")?,
        ("jslide", "type") => replace(JSLIDE, "paragraph", "plugin.")?,
        ("jslide", "extra") => {
            replace(JSLIDE, r#""paragraph""#, r#""plugin.future", "x-level": 7"#)?
        }
        ("jslide", "xml") => replace(
            JSLIDE,
            "sample",
            &format!("{}sample{}", "<x>".repeat(512), "</x>".repeat(512)),
        )?,
        _ => return Err("unknown text mutation".into()),
    };
    Ok(text.into_bytes())
}

//! Produce a complete request for an in-memory reader, including CRLFs.
//! No sockets. The size limits apply to the body alone.
use crate::{JMD, MIB, Result, mutate::fill};
use sha2::{Digest, Sha256};
use std::io::Write;

pub fn request(out: &mut impl Write, source: &str, arg: &str) -> Result<()> {
    let (path, mut media, limit) = match source {
        "document" => ("/api/document", "application/json", 8 * MIB),
        "pack" => (
            "/api/templates/packs/example.choba-pack",
            "application/octet-stream",
            512 * MIB,
        ),
        _ => return Err("unknown HTTP endpoint".into()),
    };
    let mut body = if source == "document" {
        let revision = Sha256::digest(JMD.as_bytes());
        format!(r#"{{"base_revision":"{revision:x}","edits":[]}}"#)
    } else {
        String::new()
    };
    let mut padding = 0;
    if let Ok(size) = arg.parse::<usize>() {
        if size.abs_diff(limit) > 1 {
            return Err("expected body length at the transport boundary".into());
        }
        padding = size - body.len();
    } else {
        match (source, arg) {
            ("document", "malformed") => body.truncate(body.len() - 1),
            ("document", "media") => media = "text/plain",
            ("document", "stale") => body = r#"{"base_revision":"stale","edits":[]}"#.into(),
            ("document", "missing-length" | "duplicate-length" | "short") => (),
            _ => return Err("unknown HTTP variant".into()),
        }
    }
    write!(
        out,
        "POST {path} HTTP/1.1\r\nHost: 127.0.0.1:3000\r\nContent-Type: {media}\r\n"
    )?;
    let length = body.len() + padding + usize::from(arg == "short");
    let count = match arg {
        "missing-length" => 0,
        "duplicate-length" => 2,
        _ => 1,
    };
    for _ in 0..count {
        write!(out, "Content-Length: {length}\r\n")?;
    }
    write!(out, "\r\n{body}")?;
    // In-budget packs reach format validation (422). Over-budget input stops at 413.
    fill(out, if source == "document" { b' ' } else { 0 }, padding)?;
    Ok(())
}

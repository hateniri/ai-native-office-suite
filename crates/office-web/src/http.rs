use crate::{
    document::{Editor, Error, SaveRequest},
    library::Library,
};
use serde::{Serialize, de::DeserializeOwned};
use std::{
    borrow::Cow,
    io::{self, BufRead, Read, Write},
};

const MAX_HEADERS: usize = 16 * 1024;
const MAX_BODY: usize = 8 * 1024 * 1024;

pub struct Reply {
    status: u16,
    media: &'static str,
    body: Cow<'static, [u8]>,
    download: Option<String>,
}

/// What this server shares: one file, or every document in one folder.
#[derive(Clone, Copy)]
pub enum Site<'a> {
    File(&'a Editor),
    Folder(&'a Library),
}

/// Addresses accepted in the Host header. Anything else could be another site
/// reaching this server through the reader's browser.
pub struct Access {
    pub port: u16,
    /// The origin of a trusted reverse proxy, such as `https://host.example:8443`.
    pub origin: Option<String>,
}

pub(super) trait Address {
    fn allows(&self, host: &str, origin: Option<&String>) -> bool;
    fn signing_read_only(&self) -> bool {
        false
    }
}

impl Address for Access {
    fn allows(&self, host: &str, origin: Option<&String>) -> bool {
        let port = self.port;
        let loopback = ["127.0.0.1", "localhost"].iter().any(|name| {
            host.eq_ignore_ascii_case(&format!("{name}:{port}"))
                || (port == 80 && host.eq_ignore_ascii_case(name))
        });
        let same = |own: &str| origin.is_none_or(|o| o.eq_ignore_ascii_case(own));
        if loopback {
            return same(&format!("http://{host}"));
        }
        self.origin.as_deref().is_some_and(|own| {
            own.split_once("://")
                .is_some_and(|(_, name)| host.eq_ignore_ascii_case(name))
                && same(own)
        })
    }
}

impl Reply {
    fn asset(media: &'static str, bytes: &'static [u8]) -> Self {
        Self {
            status: 200,
            media,
            body: Cow::Borrowed(bytes),
            download: None,
        }
    }
    fn json(status: u16, body: Vec<u8>) -> Self {
        Self {
            status,
            media: "application/json; charset=utf-8",
            body: Cow::Owned(body),
            download: None,
        }
    }
    fn value(value: &impl Serialize) -> Result<Self, Error> {
        Ok(Self::json(
            200,
            serde_json::to_vec(value).map_err(|e| Error::new(500, e))?,
        ))
    }
    pub fn write_to(&self, out: &mut impl Write) -> io::Result<()> {
        let reason = match self.status {
            200 => "OK",
            400 => "Bad Request",
            403 => "Forbidden",
            404 => "Not Found",
            405 => "Method Not Allowed",
            409 => "Conflict",
            411 => "Length Required",
            413 => "Content Too Large",
            415 => "Unsupported Media Type",
            422 => "Unprocessable Content",
            431 => "Request Header Fields Too Large",
            503 => "Service Unavailable",
            _ => "Internal Server Error",
        };
        write!(
            out,
            "HTTP/1.1 {} {reason}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: {}\r\nX-Content-Type-Options: nosniff\r\nContent-Security-Policy: default-src 'self'; img-src 'self' data:; object-src 'none'; base-uri 'none'; frame-ancestors 'none'; form-action 'none'\r\n",
            self.status,
            self.media,
            self.body.len(),
            if self.media == "font/otf" {
                "private, max-age=86400"
            } else {
                "no-store"
            }
        )?;
        if let Some(name) = &self.download {
            write!(
                out,
                "Content-Disposition: attachment; filename*=UTF-8''{}\r\n",
                percent_encoded(name)
            )?;
        }
        out.write_all(b"\r\n")?;
        out.write_all(&self.body)
    }
}

pub(super) fn handle(reader: &mut impl BufRead, site: Site<'_>, access: &impl Address) -> Reply {
    route(reader, site, access).unwrap_or_else(|err| {
        Reply::json(err.status, serde_json::json!(err).to_string().into_bytes())
    })
}

fn header_line(reader: &mut impl BufRead, remaining: &mut usize) -> Result<String, Error> {
    let mut line = Vec::new();
    reader
        .take(*remaining as u64 + 1)
        .read_until(b'\n', &mut line)?;
    *remaining = remaining
        .checked_sub(line.len())
        .ok_or_else(|| Error::new(431, "ヘッダーが長すぎます。"))?;
    let line = line
        .strip_suffix(b"\r\n")
        .ok_or_else(|| Error::new(400, "不完全な HTTP ヘッダーです。"))?;
    String::from_utf8(line.to_vec())
        .map_err(|_| Error::new(400, "ヘッダーの文字コードが不正です。"))
}

fn read_body(reader: &mut impl BufRead, headers: &Headers, limit: usize) -> Result<Vec<u8>, Error> {
    if headers.contains_key("transfer-encoding") {
        return Err(Error::new(400, "Content-Length で送信してください。"));
    }
    let length: usize = headers
        .get("content-length")
        .ok_or_else(|| Error::new(411, "Content-Length が必要です。"))?
        .parse()
        .map_err(|_| Error::new(400, "Content-Length が不正です。"))?;
    if length > limit {
        return Err(Error::new(413, "一度に送れるデータ量を超えています。"));
    }
    let mut body = Vec::new();
    let count = reader
        .take(length as u64)
        .read_to_end(&mut body)
        .map_err(|_| Error::new(400, "データが途中で途切れました。"))?;
    if count != length {
        return Err(Error::new(400, "データが途中で途切れました。"));
    }
    Ok(body)
}

pub(crate) fn percent_encoded(name: &str) -> String {
    name.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn file_name(encoded: &str) -> Result<String, Error> {
    let invalid = || Error::new(400, "ファイル名が不正です。");
    let mut name = Vec::new();
    let mut bytes = encoded.bytes();
    while let Some(c) = bytes.next() {
        if c == b'%' {
            let mut digit = || {
                bytes
                    .next()
                    .and_then(|b| (b as char).to_digit(16))
                    .ok_or_else(invalid)
            };
            name.push((digit()? * 16 + digit()?) as u8);
        } else {
            name.push(c);
        }
    }
    let name = String::from_utf8(name).map_err(|_| invalid())?;
    if name.is_empty() || name.contains(['/', '\\']) || name.chars().any(char::is_control) {
        return Err(invalid());
    }
    Ok(name)
}

fn pack_error(err: office_core::pack::Error) -> Error {
    let status = match err.kind {
        office_core::pack::ErrorKind::NotRegistered => 404,
        office_core::pack::ErrorKind::Invalid => 422,
    };
    Error::new(status, err)
}

fn route(reader: &mut impl BufRead, site: Site<'_>, access: &impl Address) -> Result<Reply, Error> {
    let mut remaining = MAX_HEADERS;
    let first = header_line(reader, &mut remaining)?;
    let mut words = first.split_whitespace();
    let (Some(method), Some(path), Some("HTTP/1.1" | "HTTP/1.0"), None) =
        (words.next(), words.next(), words.next(), words.next())
    else {
        return Err(Error::new(400, "リクエスト行が不正です。"));
    };
    let mut headers = Headers::new();
    loop {
        let line = header_line(reader, &mut remaining)?;
        if line.is_empty() {
            break;
        }
        let (key, value) = line
            .split_once(':')
            .ok_or_else(|| Error::new(400, "ヘッダーが不正です。"))?;
        let key = key.to_ascii_lowercase();
        if matches!(
            key.as_str(),
            "host" | "origin" | "content-type" | "content-length" | "transfer-encoding"
        ) && headers.insert(key, value.trim().to_owned()).is_some()
        {
            return Err(Error::new(400, "HTTP ヘッダーが重複しています。"));
        }
    }
    let host = headers.get("host").map(String::as_str).unwrap_or("");
    if !access.allows(host, headers.get("origin")) {
        return Err(Error::new(
            403,
            "この文書を開いたローカルのアドレスから操作してください。",
        ));
    }
    if access.signing_read_only()
        && method == "POST"
        && (path == "/api/signing"
            || path
                .strip_prefix("/files/")
                .and_then(|rest| rest.split_once('/'))
                .is_some_and(|(_, tail)| tail == "api/signing"))
    {
        return Err(not_allowed());
    }
    if let Some(name) = path.strip_prefix("/fonts/") {
        let font = office_core::fonts::FontFile::body_file(name)
            .ok_or_else(|| Error::new(404, "フォントが見つかりません。"))?;
        if method != "GET" {
            return Err(not_allowed());
        }
        let bytes = font.bytes().map_err(|e| Error::new(503, e))?;
        return Ok(Reply::asset("font/otf", bytes));
    }
    if let Some(asset) = asset(path) {
        return match method {
            "GET" => Ok(asset),
            _ => Err(not_allowed()),
        };
    }
    let library = match site {
        Site::File(editor) => return document_route(reader, &headers, method, path, editor, None),
        Site::Folder(library) => library,
    };
    if let Some((name, rest)) = path.strip_prefix("/files/").and_then(|p| p.split_once('/')) {
        let editor = library.editor(&file_name(name)?)?;
        let path = format!("/{rest}");
        return document_route(reader, &headers, method, &path, &editor, Some(library));
    }
    match (method, path) {
        ("GET", "/") => Ok(Reply::asset(
            "text/html; charset=utf-8",
            include_bytes!("../ui/home.html"),
        )),
        ("GET", "/api/library") => {
            let _lock = library.lock()?;
            Reply::value(
                &serde_json::json!({"files":library.entries()?,"trash":library.trash_entries()?}),
            )
        }
        ("PATCH" | "DELETE", "/api/library") => {
            let request: crate::library::FileRequest = json_body(reader, &headers)?;
            let name = if method == "PATCH" {
                library.rename(&request)?
            } else {
                library.remove(&request.name)?
            };
            Reply::value(&serde_json::json!({"name":name}))
        }
        ("POST", path) if path.starts_with("/api/library/trash/") => {
            let name = file_name(&path["/api/library/trash/".len()..])?;
            Reply::value(&serde_json::json!({"name":library.restore(&name)?}))
        }
        ("POST", "/api/library") => {
            let request = json_body(reader, &headers)?;
            Reply::value(&serde_json::json!({"name":library.create(&request)?}))
        }
        (_, "/" | "/api/library") => Err(not_allowed()),
        _ => Err(not_found()),
    }
}

fn not_allowed() -> Error {
    Error::new(405, "この操作は使用できません。")
}
fn not_found() -> Error {
    Error::new(404, "指定のページはありません。")
}

fn asset(path: &str) -> Option<Reply> {
    const SCRIPT: &str = "text/javascript; charset=utf-8";
    let (media, bytes): (_, &[u8]) = match path {
        "/style.css" => ("text/css; charset=utf-8", include_bytes!("../ui/style.css")),
        "/app.js" => (SCRIPT, include_bytes!("../ui/app.js")),
        "/dom.js" => (SCRIPT, include_bytes!("../ui/dom.js")),
        "/fonts.js" => (SCRIPT, include_bytes!("../ui/fonts.js")),
        "/history.js" => (SCRIPT, include_bytes!("../ui/history.js")),
        "/grid.js" => (SCRIPT, include_bytes!("../ui/grid.js")),
        "/home.js" => (SCRIPT, include_bytes!("../ui/home.js")),
        "/sheets.js" => (SCRIPT, include_bytes!("../ui/sheets.js")),
        "/slides.js" => (SCRIPT, include_bytes!("../ui/slides.js")),
        "/signing.js" => (SCRIPT, include_bytes!("../ui/signing.js")),
        "/templates.js" => (SCRIPT, include_bytes!("../ui/templates.js")),
        _ => return None,
    };
    Some(Reply::asset(media, bytes))
}

type Headers = std::collections::HashMap<String, String>;

fn json_body<T: DeserializeOwned>(
    reader: &mut impl BufRead,
    headers: &Headers,
) -> Result<T, Error> {
    if !headers
        .get("content-type")
        .and_then(|h| h.split(';').next())
        .is_some_and(|t| t.trim().eq_ignore_ascii_case("application/json"))
    {
        return Err(Error::new(415, "JSON のリクエストが必要です。"));
    }
    let body = read_body(reader, headers, MAX_BODY)?;
    serde_json::from_slice(&body)
        .map_err(|e| Error::new(400, format!("編集データが不正です ({e})")))
}

/// Requests about one document. Only a folder can hold a copy beside it.
fn document_route(
    reader: &mut impl BufRead,
    headers: &Headers,
    method: &str,
    path: &str,
    editor: &Editor,
    library: Option<&Library>,
) -> Result<Reply, Error> {
    match (method, path) {
        ("GET", "/") => Ok(Reply::asset(
            "text/html; charset=utf-8",
            include_bytes!("../ui/index.html"),
        )),
        ("GET", "/api/templates") => {
            let packs = editor.packs().list().map_err(pack_error)?;
            Ok(Reply::json(
                200,
                serde_json::json!({"packs":packs}).to_string().into_bytes(),
            ))
        }
        ("POST", path) if path.starts_with("/api/templates/packs/") => {
            if headers.get("content-type").map(String::as_str) != Some("application/octet-stream") {
                return Err(Error::new(
                    415,
                    "パッケージは application/octet-stream で送信してください。",
                ));
            }
            let name = file_name(&path["/api/templates/packs/".len()..])?;
            // ZIP headers and compressed data have a separate transport budget.
            let bytes = read_body(reader, headers, 512 << 20)?;
            let pack = editor.packs().import(&name, &bytes).map_err(pack_error)?;
            Ok(Reply::json(200, pack.to_string().into_bytes()))
        }
        ("DELETE", path) if path.starts_with("/api/templates/packs/") => {
            let id = &path["/api/templates/packs/".len()..];
            id.parse::<office_core::Id>()
                .map_err(|e| Error::new(400, e))?;
            editor.packs().remove(id).map_err(pack_error)?;
            Ok(Reply::json(200, b"{}".to_vec()))
        }
        ("GET", "/api/document") => Reply::value(&editor.get_web()?),
        ("POST", "/api/document") => {
            let request: SaveRequest = json_body(reader, headers)?;
            Reply::value(&editor.save_web(&request)?)
        }
        ("POST", "/api/evaluate") => {
            let request: SaveRequest = json_body(reader, headers)?;
            Reply::value(&editor.evaluate_web(&request)?)
        }
        ("GET", "/api/signing") => Reply::value(&editor.signing(None)?),
        ("POST", "/api/signing") => {
            let action = json_body(reader, headers)?;
            Reply::value(&editor.signing(Some(&action))?)
        }
        ("GET", "/api/pdf/check") => Reply::value(&editor.pdf_check()?),
        ("GET", "/api/pdf") => Ok(Reply {
            status: 200,
            media: "application/pdf",
            body: Cow::Owned(editor.pdf()?),
            download: Some(editor.pdf_name()),
        }),
        ("POST", "/api/copy") if library.is_some() => {
            let request = json_body(reader, headers)?;
            Reply::value(&library.expect("folder").copy(editor, &request)?)
        }
        (_, "/" | "/api/document" | "/api/evaluate" | "/api/signing" | "/api/pdf") => {
            Err(not_allowed())
        }
        _ => Err(not_found()),
    }
}

#[cfg(test)]
mod tests;

mod desktop;
pub use desktop::{DESKTOP_ORIGIN, DESKTOP_WEB_ORIGIN, desktop_request};

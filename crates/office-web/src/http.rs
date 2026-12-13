use crate::document::{Editor, Error, SaveRequest, View};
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
}

impl Reply {
    fn asset(media: &'static str, bytes: &'static [u8]) -> Self {
        Self {
            status: 200,
            media,
            body: Cow::Borrowed(bytes),
        }
    }
    fn json(status: u16, body: Vec<u8>) -> Self {
        Self {
            status,
            media: "application/json; charset=utf-8",
            body: Cow::Owned(body),
        }
    }
    fn document(view: View) -> Result<Self, Error> {
        Ok(Self::json(
            200,
            serde_json::to_vec(&view).map_err(|e| Error::new(500, e))?,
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
            _ => "Internal Server Error",
        };
        write!(
            out,
            "HTTP/1.1 {} {reason}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nContent-Security-Policy: default-src 'self'; img-src 'self' data:; object-src 'none'; base-uri 'none'; frame-ancestors 'none'; form-action 'none'\r\n\r\n",
            self.status,
            self.media,
            self.body.len()
        )?;
        out.write_all(&self.body)
    }
}

pub fn handle(reader: &mut impl BufRead, editor: &Editor, port: u16) -> Reply {
    route(reader, editor, port).unwrap_or_else(|err| {
        Reply::json(
            err.status,
            serde_json::json!({"error":err.message})
                .to_string()
                .into_bytes(),
        )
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

fn read_body(
    reader: &mut impl BufRead,
    headers: &std::collections::HashMap<String, String>,
    limit: usize,
) -> Result<Vec<u8>, Error> {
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

fn pack_name(encoded: &str) -> Result<String, Error> {
    let invalid = || Error::new(400, "パッケージのファイル名が不正です。");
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

fn route(reader: &mut impl BufRead, editor: &Editor, port: u16) -> Result<Reply, Error> {
    let mut remaining = MAX_HEADERS;
    let first = header_line(reader, &mut remaining)?;
    let mut words = first.split_whitespace();
    let (Some(method), Some(path), Some("HTTP/1.1" | "HTTP/1.0"), None) =
        (words.next(), words.next(), words.next(), words.next())
    else {
        return Err(Error::new(400, "リクエスト行が不正です。"));
    };
    let mut headers = std::collections::HashMap::new();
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
    let loopback = ["127.0.0.1", "localhost"].iter().any(|name| {
        host.eq_ignore_ascii_case(&format!("{name}:{port}"))
            || (port == 80 && host.eq_ignore_ascii_case(name))
    });
    if !loopback
        || headers
            .get("origin")
            .is_some_and(|o| !o.eq_ignore_ascii_case(&format!("http://{host}")))
    {
        return Err(Error::new(
            403,
            "この文書を開いたローカルのアドレスから操作してください。",
        ));
    }
    match (method, path) {
        ("GET", "/") => Ok(Reply::asset(
            "text/html; charset=utf-8",
            include_bytes!("../ui/index.html"),
        )),
        ("GET", "/style.css") => Ok(Reply::asset(
            "text/css; charset=utf-8",
            include_bytes!("../ui/style.css"),
        )),
        ("GET", "/app.js") => Ok(Reply::asset(
            "text/javascript; charset=utf-8",
            include_bytes!("../ui/app.js"),
        )),
        ("GET", "/dom.js") => Ok(Reply::asset(
            "text/javascript; charset=utf-8",
            include_bytes!("../ui/dom.js"),
        )),
        ("GET", "/sheets.js") => Ok(Reply::asset(
            "text/javascript; charset=utf-8",
            include_bytes!("../ui/sheets.js"),
        )),
        ("GET", "/grid.js") => Ok(Reply::asset(
            "text/javascript; charset=utf-8",
            include_bytes!("../ui/grid.js"),
        )),
        ("GET", "/templates.js") => Ok(Reply::asset(
            "text/javascript; charset=utf-8",
            include_bytes!("../ui/templates.js"),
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
            let name = pack_name(&path["/api/templates/packs/".len()..])?;
            // ZIP headers and compressed data have a separate transport budget.
            let bytes = read_body(reader, &headers, 512 << 20)?;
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
        ("GET", "/api/document") => Reply::document(editor.get()?),
        ("POST", "/api/document" | "/api/evaluate") => {
            if !headers
                .get("content-type")
                .and_then(|h| h.split(';').next())
                .is_some_and(|t| t.trim().eq_ignore_ascii_case("application/json"))
            {
                return Err(Error::new(415, "JSON のリクエストが必要です。"));
            }
            let body = read_body(reader, &headers, MAX_BODY)?;
            let request: SaveRequest = serde_json::from_slice(&body)
                .map_err(|e| Error::new(400, format!("編集データが不正です ({e})")))?;
            if path == "/api/evaluate" {
                let result = editor.evaluate(&request)?;
                return Ok(Reply::json(
                    200,
                    serde_json::to_vec(&result).map_err(|e| Error::new(500, e))?,
                ));
            }
            Reply::document(editor.save(&request)?)
        }
        (
            _,
            "/" | "/app.js" | "/dom.js" | "/grid.js" | "/sheets.js" | "/style.css"
            | "/api/document" | "/api/evaluate",
        ) => Err(Error::new(405, "この操作は使用できません。")),
        _ => Err(Error::new(404, "指定のページはありません。")),
    }
}

#[cfg(test)]
mod tests;

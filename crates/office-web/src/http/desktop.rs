//! Adapt a WebView's in-process request to the same parser and routes as HTTP.
use super::{Address, Error, Library, Reply, Site, handle, percent_encoded};
use ::http::{Request, Response, header};
use std::{
    borrow::Cow,
    io::{Cursor, Read, Write},
};

pub const DESKTOP_ORIGIN: &str = "jkoffice://localhost";
#[cfg(target_os = "windows")]
pub const DESKTOP_WEB_ORIGIN: &str = "http://jkoffice.localhost";
#[cfg(not(target_os = "windows"))]
pub const DESKTOP_WEB_ORIGIN: &str = DESKTOP_ORIGIN;

struct Desktop;
impl Address for Desktop {
    fn allows(&self, host: &str, origin: Option<&String>) -> bool {
        (host.eq_ignore_ascii_case("localhost")
            || host.eq_ignore_ascii_case(DESKTOP_WEB_ORIGIN.split_once("://").unwrap().1))
            && origin.is_none_or(|o| o.eq_ignore_ascii_case(DESKTOP_WEB_ORIGIN))
    }
    fn signing_read_only(&self) -> bool {
        true
    }
}

/// The workspace number is stamped into the served page. A late write from an
/// old page cannot modify a different file with identical bytes after an OS open.
pub fn desktop_request(
    library: &Library,
    generation: u64,
    request: Request<Vec<u8>>,
) -> Response<Cow<'static, [u8]>> {
    let reply = dispatch(library, generation, request).unwrap_or_else(|err| {
        Reply::json(err.status, serde_json::json!(err).to_string().into_bytes())
    });
    let mut response = Response::builder().status(reply.status)
        .header(header::CONTENT_TYPE, reply.media)
        .header(header::CACHE_CONTROL, if reply.media == "font/otf" {"private, max-age=86400"} else {"no-store"})
        .header("X-Content-Type-Options","nosniff")
        .header("Content-Security-Policy","default-src 'self'; connect-src 'self' ipc: http://ipc.localhost; img-src 'self' data:; object-src 'none'; base-uri 'none'; frame-ancestors 'none'; form-action 'none'");
    if let Some(name) = reply.download {
        response = response.header(
            header::CONTENT_DISPOSITION,
            format!("attachment; filename*=UTF-8''{}", percent_encoded(&name)),
        );
    }
    let body = if reply.media == "text/html; charset=utf-8" {
        let html = std::str::from_utf8(&reply.body).expect("bundled HTML is UTF-8");
        Cow::Owned(
            html.replacen(
                "<head>",
                &format!(r#"<head><meta name="jk-workspace" content="{generation}">"#),
                1,
            )
            .into_bytes(),
        )
    } else {
        reply.body
    };
    response.body(body).expect("fixed response headers")
}

fn dispatch(library: &Library, generation: u64, request: Request<Vec<u8>>) -> Result<Reply, Error> {
    let (parts, body) = request.into_parts();
    let uri = &parts.uri;
    // Wry reverses WebView2's HTTP mapping before invoking the scheme handler.
    if uri.scheme_str() != Some("jkoffice")
        || uri.authority().map(|a| a.as_str()) != Some("localhost")
    {
        return Err(Error::new(403, "アプリの起点から操作してください。"));
    }
    let host = parts
        .headers
        .get(header::HOST)
        .map(|v| v.to_str().unwrap_or(""))
        .unwrap_or("localhost");
    let origin = parts
        .headers
        .get(header::ORIGIN)
        .map(|v| v.to_str().unwrap_or("").to_owned());
    if !Desktop.allows(host, origin.as_ref()) {
        return Err(Error::new(403, "アプリの起点から操作してください。"));
    }
    let target = uri.path_and_query().map_or("/", |p| p.as_str());
    let mut head = Vec::new();
    write!(head, "{} {target} HTTP/1.1\r\n", parts.method)?;
    for (name, value) in &parts.headers {
        if matches!(
            name.as_str(),
            "host" | "origin" | "content-type" | "content-length" | "transfer-encoding"
        ) {
            write!(head, "{name}: ")?;
            head.extend_from_slice(value.as_bytes());
            head.extend_from_slice(b"\r\n");
        }
    }
    if !parts.headers.contains_key(header::HOST) {
        head.extend_from_slice(b"Host: localhost\r\n");
    }
    if !parts.headers.contains_key(header::CONTENT_LENGTH) {
        write!(head, "Content-Length: {}\r\n", body.len())?;
    }
    head.extend_from_slice(b"\r\n");
    if parts.method != "GET" && !target.ends_with("/api/signing") {
        let token = parts
            .headers
            .get("x-jk-workspace")
            .and_then(|h| h.to_str().ok())
            .and_then(|s| s.parse::<u64>().ok());
        if token != Some(generation) {
            return Err(Error::new(
                409,
                "作業フォルダーまたは文書が切り替わりました。開き直してください。",
            ));
        }
    }
    Ok(handle(
        &mut Cursor::new(head).chain(Cursor::new(body)),
        Site::Folder(library),
        &Desktop,
    ))
}

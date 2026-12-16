mod document;
mod http;
mod library;
mod signing;

pub use ::http::{Request, Response};
pub use document::{Editor, Error as EditorError, Evaluation, SaveRequest, View, create_sample};
pub use http::{Access, DESKTOP_ORIGIN, DESKTOP_WEB_ORIGIN, Site, desktop_request};
pub use library::Library;
pub use office_core::fonts::FontFile;
use std::io::{self, BufRead, Write};

/// Read one HTTP request and write its full response on the given streams.
pub fn serve_one(
    reader: &mut impl BufRead,
    writer: &mut impl Write,
    editor: &Editor,
    port: u16,
) -> io::Result<()> {
    serve_site(
        reader,
        writer,
        Site::File(editor),
        &Access { port, origin: None },
    )
}

/// As `serve_one`, for a file or a folder behind the given address.
pub fn serve_site(
    reader: &mut impl BufRead,
    writer: &mut impl Write,
    site: Site<'_>,
    access: &Access,
) -> io::Result<()> {
    http::handle(reader, site, access).write_to(writer)
}

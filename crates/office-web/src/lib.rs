mod document;
mod http;

pub use document::{Editor, Error as EditorError, Evaluation, SaveRequest, View, create_sample};
use std::io::{self, BufRead, Write};

/// Read one HTTP request and write its full response on the given streams.
pub fn serve_one(
    reader: &mut impl BufRead,
    writer: &mut impl Write,
    editor: &Editor,
    port: u16,
) -> io::Result<()> {
    http::handle(reader, editor, port).write_to(writer)
}

//! Run the same HTTP handler as the TCP server for a single smoke-test request.
use office_web::{Editor, serve_one};
use std::{env, error::Error, io, path::Path};

fn main() -> Result<(), Box<dyn Error>> {
    let file = env::args_os().nth(1).ok_or("missing document path")?;
    let editor = Editor::open(Path::new(&file))?;
    serve_one(
        &mut io::stdin().lock(),
        &mut io::stdout().lock(),
        &editor,
        3000,
    )?;
    Ok(())
}

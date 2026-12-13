use office_web::{Access, Editor, Library, Site, create_sample, serve_site};
use std::{
    env,
    error::Error,
    ffi::OsString,
    io::{BufReader, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    path::Path,
    process::ExitCode,
    sync::Arc,
    time::Duration,
};

enum Source {
    File(Editor),
    Folder(Library),
}

fn client(stream: TcpStream, source: &Source, access: &Access) -> std::io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(10)))?;
    stream.set_write_timeout(Some(Duration::from_secs(10)))?;
    let site = match source {
        Source::File(editor) => Site::File(editor),
        Source::Folder(library) => Site::Folder(library),
    };
    serve_site(&mut BufReader::new(&stream), &mut &stream, site, access)
}

const USAGE: &str = "使い方: office-web <ファイル.jmd|.jsheet|.jslide> [ポート]
        office-web --sample <作成する見積書.jsheet> [ポート]
        office-web --folder <文書のフォルダー> [--origin <https://中継する名前:ポート>] [ポート]";

/// The exact origin a browser sends: scheme and host, without a path.
fn origin(value: OsString) -> Result<String, Box<dyn Error>> {
    let value = value.into_string().map_err(|_| USAGE)?;
    let valid = value
        .strip_prefix("https://")
        .or_else(|| value.strip_prefix("http://"))
        .is_some_and(|host| !host.is_empty() && !host.contains(['/', '@', '?', '#', ' ', '*']));
    if !valid {
        return Err("--origin には https://名前:ポート の形で指定してください。".into());
    }
    Ok(value)
}

fn run() -> Result<(), Box<dyn Error>> {
    let mut args = env::args_os().skip(1).peekable();
    let first = args.next().ok_or(USAGE)?;
    let mut trusted = None;
    let source = if first == "--folder" {
        let folder = args.next().ok_or(USAGE)?;
        if args.next_if(|a| a == "--origin").is_some() {
            trusted = Some(origin(args.next().ok_or(USAGE)?)?);
        }
        Source::Folder(Library::open(Path::new(&folder))?)
    } else if first == "--sample" {
        let path = args.next().ok_or(USAGE)?;
        // Opening the same sample again continues the edited copy.
        if !Path::new(&path).exists() {
            create_sample(Path::new(&path))?;
        }
        Source::File(Editor::open(Path::new(&path))?)
    } else {
        Source::File(Editor::open(Path::new(&first))?)
    };
    let port: u16 = args
        .next()
        .map(|p| {
            p.into_string()
                .map_err(|_| "ポートには整数を指定してください。")
        })
        .transpose()?
        .as_deref()
        .unwrap_or("3000")
        .parse()?;
    if args.next().is_some() {
        return Err(USAGE.into());
    }
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port))?;
    let addr = listener.local_addr()?;
    println!("http://{addr}/");
    std::io::stdout().flush()?;
    let shared = Arc::new((
        source,
        Access {
            port: addr.port(),
            origin: trusted,
        },
    ));
    for stream in listener.incoming() {
        // A connection that has already gone away must not stop the server.
        let Ok(stream) = stream else { continue };
        let shared = Arc::clone(&shared);
        std::thread::spawn(move || {
            let _ = client(stream, &shared.0, &shared.1);
        });
    }
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("office-web: {e}");
            ExitCode::FAILURE
        }
    }
}

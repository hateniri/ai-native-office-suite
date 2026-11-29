mod document;
mod http;

use document::Editor;
use std::{
    env,
    error::Error,
    io::{BufReader, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    path::Path,
    process::ExitCode,
    sync::Arc,
    time::Duration,
};

fn client(mut stream: TcpStream, editor: &Editor, port: u16) -> std::io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(10)))?;
    stream.set_write_timeout(Some(Duration::from_secs(10)))?;
    let reply = http::handle(&mut BufReader::new(&stream), editor, port);
    reply.write_to(&mut stream)
}

fn run() -> Result<(), Box<dyn Error>> {
    let mut args = env::args_os().skip(1);
    let path = args
        .next()
        .ok_or("使い方: office-web <ファイル.jmd> [ポート]")?;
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
        return Err("使い方: office-web <ファイル.jmd> [ポート]".into());
    }
    let editor = Arc::new(Editor::open(Path::new(&path))?);
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port))?;
    let addr = listener.local_addr()?;
    println!("http://{addr}/");
    std::io::stdout().flush()?;
    for stream in listener.incoming() {
        let stream = stream?;
        let editor = Arc::clone(&editor);
        std::thread::spawn(move || {
            let _ = client(stream, &editor, addr.port());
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

use office_pdf::{Backend, PdfOutput};
use std::{env, path::Path, process::ExitCode};

fn main() -> ExitCode {
    let mut args = env::args_os().skip(1).peekable();
    let mut backend = None;
    let mut kind = PdfOutput::Standard;
    while let Some(flag) = args.peek() {
        if flag == "--archive" {
            args.next();
            kind = PdfOutput::Archive;
        } else if flag == "--backend" {
            args.next();
            let name = args.next();
            match name
                .as_deref()
                .and_then(|n| n.to_str())
                .unwrap_or("")
                .parse::<Backend>()
            {
                Ok(selected) => backend = Some(selected),
                Err(error) => {
                    eprintln!("office-pdf: {error}");
                    return ExitCode::from(2);
                }
            }
        } else {
            break;
        }
    }
    let (Some(input), Some(output), None) = (args.next(), args.next(), args.next()) else {
        eprintln!(
            "使い方: office-pdf [--backend legacy|krilla] [--archive] <入力.jmd|.jsheet|.jslide> <出力.pdf>"
        );
        return ExitCode::from(2);
    };
    match office_pdf::export_with(
        Path::new(&input),
        Path::new(&output),
        &backend.unwrap_or_default(),
        kind,
    ) {
        Ok(pages) => {
            println!("{}: {pages} ページ", Path::new(&output).display());
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("office-pdf: {e}");
            ExitCode::FAILURE
        }
    }
}

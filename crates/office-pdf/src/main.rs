use office_pdf::{Backend, PdfOutput};
use std::{env, path::Path, process::ExitCode};

fn main() -> ExitCode {
    let mut args = env::args_os().skip(1).peekable();
    if args.peek().is_some_and(|arg| arg == "--check-slides") {
        args.next();
        let (Some(path), None) = (args.next(), args.next()) else {
            return ExitCode::from(2);
        };
        let check = || -> Result<String, Box<dyn std::error::Error>> {
            let doc = office_core::load(&std::fs::read(path)?)?;
            Ok(serde_json::to_string(&office_pdf::slide_check(&doc)?)?)
        };
        return match check() {
            Ok(json) => {
                println!("{json}");
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("office-pdf: {e}");
                ExitCode::FAILURE
            }
        };
    }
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
            "使い方: office-pdf [--backend krilla] [--archive] <入力.jmd|.jsheet|.jslide> <出力.pdf>"
        );
        return ExitCode::from(2);
    };
    match office_pdf::export_checked(
        Path::new(&input),
        Path::new(&output),
        &backend.unwrap_or_default(),
        kind,
    ) {
        Ok((pages, check)) => {
            for n in check.overflow_slides {
                eprintln!(
                    "警告: {n}枚目のスライドは文字が枠に収まらないため、収まる行までを出力しました。"
                );
            }
            for n in check.unplaced_content_slides {
                eprintln!(
                    "警告: {n}枚目のスライドには配置に欄の無い内容があるため、PDF に出力しませんでした。"
                );
            }
            println!("{}: {pages} ページ", Path::new(&output).display());
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("office-pdf: {e}");
            ExitCode::FAILURE
        }
    }
}

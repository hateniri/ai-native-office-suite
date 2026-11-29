use std::{env, path::Path, process::ExitCode};

fn main() -> ExitCode {
    let mut args = env::args_os().skip(1);
    let (Some(input), Some(output), None) = (args.next(), args.next(), args.next()) else {
        eprintln!("使い方: office-pdf <入力.jmd|.jsheet|.jslide> <出力.pdf>");
        return ExitCode::from(2);
    };
    match office_pdf::export(Path::new(&input), Path::new(&output)) {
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

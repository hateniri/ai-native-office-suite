use std::{
    env,
    path::{Path, PathBuf},
    process::ExitCode,
};

const USAGE: &str = "usage: xlsx2report INPUT [OUTPUT_DIRECTORY]";

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let (input, output) = match args.as_slice() {
        [flag] if flag == "--help" || flag == "-h" => {
            println!(
                "{USAGE}\n単一ファイルまたはフォルダ以下のファイルを相対パス順に処理します。既存の xlsx2report 出力は読み飛ばし、.xlsx 以外の入力は非対応として記録します。\n出力先は新規または空のフォルダです。省略時は入力名に .report を付けた兄弟フォルダに report.json、report.html と中間成果物を保存します。"
            );
            return Ok(());
        }
        [input] => {
            let mut path = PathBuf::from(input);
            if path.file_name().is_none() {
                path = path.canonicalize()?;
            }
            let mut name = path
                .file_name()
                .ok_or("出力フォルダを指定してください。")?
                .to_owned();
            name.push(".report");
            (input, path.with_file_name(name))
        }
        [input, output] => (input, PathBuf::from(output)),
        _ => return Err(USAGE.into()),
    };
    office_convert::report::generate(Path::new(input), &output)?;
    println!("{}", output.join("report.html").display());
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

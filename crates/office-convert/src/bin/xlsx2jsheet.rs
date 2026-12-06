use office_core::{Document, SaveMode};
use std::{
    env,
    fs::File,
    io::{self, Write},
    process::ExitCode,
};

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let (path, report_only) = match args.as_slice() {
        [path] if path != "--report" => (path, false),
        [flag, path] if flag == "--report" => (path, true),
        _ => return Err("usage: xlsx2jsheet [--report] FILE.xlsx".into()),
    };
    let converted = office_convert::convert::convert_xlsx(File::open(path)?)
        .map_err(|error| serde_json::to_string(&error).unwrap_or_else(|_| error.to_string()))?;
    let mut out = io::BufWriter::new(io::stdout().lock());
    if report_only {
        serde_json::to_writer_pretty(&mut out, &converted.report)?;
        writeln!(out)?;
    } else {
        let bytes =
            office_core::save(&Document::Sheet(converted.sheet_file), SaveMode::SingleText)?;
        let mut err = io::stderr().lock();
        serde_json::to_writer(
            &mut err,
            &serde_json::json!({
                "summary": converted.report.summary,
                "warnings": converted.report.warnings,
            }),
        )?;
        writeln!(err)?;
        out.write_all(&bytes)?;
    }
    out.flush()?;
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

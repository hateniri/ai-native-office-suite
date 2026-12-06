use office_convert::semantic::xlsx_to_template;
use office_core::{Document, SaveMode};
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::ExitCode,
};

const USAGE: &str = "usage: xlsx2template FILE.xlsx [NEW_OUTPUT_DIRECTORY]";

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let (input, output) = match args.as_slice() {
        [flag] if flag == "--help" || flag == "-h" => {
            println!(
                "{USAGE}\nWrites template.jsheet and schema.json (default directory: FILE.template)."
            );
            return Ok(());
        }
        [input] => (input, Path::new(input).with_extension("template")),
        [input, output] => (input, PathBuf::from(output)),
        _ => return Err(USAGE.into()),
    };
    if output.try_exists()? {
        return Err(format!("output already exists: {}", output.display()).into());
    }
    let template = xlsx_to_template(fs::File::open(input)?)?;
    let schema = template.schema.to_bytes()?;
    let sheet = office_core::save(&Document::Sheet(template.sheet_file), SaveMode::SingleText)?;
    // Publish the matching pair together, on the same filesystem. A concurrent
    // successful run leaves a non-empty directory which rename cannot replace.
    let parent = output
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let staging = tempfile::Builder::new()
        .prefix(".xlsx2template-")
        .tempdir_in(parent)?;
    fs::write(staging.path().join("schema.json"), schema)?;
    fs::write(staging.path().join("template.jsheet"), sheet)?;
    fs::rename(staging.path(), &output)?;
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

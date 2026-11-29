use office_core::{Block, Document, content_hash, load, validate};
use std::{env, fs, path::Path, process::ExitCode};

fn count_blocks(blocks: &[Block]) -> usize {
    blocks.iter().map(|b| 1 + count_blocks(b.children())).sum()
}

fn inspect(path: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let doc = load(&fs::read(path)?)?;
    let digest = content_hash(&doc)?;
    let hash = digest
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    println!("format: {}", doc.format().name());
    println!("title: {}", doc.meta().title);
    println!("id: {}", doc.id());
    println!("content_hash: sha256:{hash}");
    match &doc {
        Document::Doc(d) => println!("blocks: {}", count_blocks(&d.blocks)),
        Document::Sheet(s) => println!("sheets: {}", s.sheets.len()),
        Document::Slides(s) => {
            println!("slides: {}", s.slides.len());
            let blocks: usize = s
                .slides
                .iter()
                .map(|s| {
                    count_blocks(&s.notes_blocks)
                        + s.blocks
                            .iter()
                            .map(|g| count_blocks(&g.items))
                            .sum::<usize>()
                })
                .sum();
            println!("blocks: {blocks}");
        }
    }
    for issue in validate(&doc) {
        let target = issue
            .target
            .as_ref()
            .map(|t| format!(" ({t})"))
            .unwrap_or_default();
        eprintln!(
            "{} at {}{target}: {}",
            issue.code, issue.location, issue.message
        )
    }
    Ok(())
}

fn main() -> ExitCode {
    let mut args = env::args_os().skip(1);
    match (args.next(), args.next()) {
        (Some(file), None) => match inspect(Path::new(&file)) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("{}: {e}", Path::new(&file).display());
                ExitCode::FAILURE
            }
        },
        _ => {
            eprintln!("Usage: office-inspect <file>");
            ExitCode::from(2)
        }
    }
}

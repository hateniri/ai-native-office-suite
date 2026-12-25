//! Emit exactly one input to stdout. No product or network access.
mod archive;
mod http;
mod mutate;
mod text;

use std::{
    env,
    io::{self, Write},
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const MIB: usize = 1 << 20;
const JMD: &str = include_str!("../../seeds/document.jmd");
const JSHEET: &str = include_str!("../../seeds/sheet.jsheet");
const JSLIDE: &str = include_str!("../../seeds/slides.jslide");

fn main() -> Result<()> {
    let args: Vec<_> = env::args().skip(1).collect();
    if !(3..=4).contains(&args.len()) {
        return Err("usage: stress-gen GENERATOR SEED SOURCE [ARG]".into());
    }
    let generator = args[0].as_str();
    let seed: u64 = args[1].parse()?;
    let source = args[2].as_str();
    let arg = args.get(3).map_or("", String::as_str);
    if seed != 0 && !matches!(generator, "random" | "magic") {
        return Err("only random and magic take a nonzero seed".into());
    }

    let mut out = io::stdout().lock();
    match (generator, source) {
        ("http", _) => http::request(&mut out, source, arg)?,
        ("package", "jmd") => out.write_all(&archive::document(arg)?)?,
        ("pack", "choba-pack") => out.write_all(&archive::pack(arg)?)?,
        ("formula", "jsheet") => out.write_all(text::formula(arg)?.as_bytes())?,
        ("text", _) => out.write_all(&text::structure(source, arg)?)?,
        _ => {
            let input = match source {
                "jmd" => JMD,
                "jsheet" => JSHEET,
                "jslide" => JSLIDE,
                _ => return Err("unknown source".into()),
            };
            out.write_all(&mutate::bytes(input.as_bytes(), generator, seed, arg)?)?;
        }
    }
    out.flush()?;
    Ok(())
}

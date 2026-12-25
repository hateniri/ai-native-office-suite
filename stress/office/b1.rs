//! Render one large PNG per slide. The PDF phase has the same boundaries as B-0.
use super::b0::start;
use office_core::{Document, load, snapshot::digest};
use serde_json::json;
use std::{env, fs, path::PathBuf, process};

pub(super) fn render(case: &str, count: usize, width: u32, height: u32) {
    let path = PathBuf::from(env::var_os("B0_INPUTS").unwrap()).join(format!("{case}.jslide"));
    let audit = PathBuf::from(env::var_os("B0_AUDIT").unwrap());
    let tmp = tempfile::tempdir().unwrap();
    let output = tmp.path().join("output.pdf");
    // Allow the parent to sample this process only while the PDF is being made.
    let marker = audit.join("render.pid");
    fs::write(&marker, process::id().to_string()).unwrap();
    let (sample, rss) = start(case, "pdf");
    let doc = load(&fs::read(&path).unwrap()).unwrap();
    let (pdf, pages) = office_pdf::render(&doc).unwrap();
    fs::write(&output, &pdf).unwrap();
    sample.finish(pdf.len(), json!({"start_rss_bytes":rss, "pages":pages}));
    fs::remove_file(marker).unwrap();

    assert_eq!(pages, count);
    let Document::Slides(deck) = &doc else {
        panic!("expected slides")
    };
    assert_eq!(deck.slides.len(), count);
    let mut pngs = Vec::new();
    for slide in &deck.slides {
        let mut assets = slide
            .blocks
            .iter()
            .flat_map(|b| &b.items)
            .filter_map(|b| deck.image_asset(b));
        let (_, media, bytes) = assets.next().unwrap();
        assert!(assets.next().is_none());
        assert_eq!(media, "image/png");
        assert_eq!(&bytes[16..20], &width.to_be_bytes());
        assert_eq!(&bytes[20..24], &height.to_be_bytes());
        pngs.push(digest(bytes));
    }

    let inspect = |cmd: &str, args: &[&str]| {
        let result = process::Command::new(cmd)
            .args(args)
            .arg(&output)
            .env("LC_ALL", "C")
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{cmd}: {}",
            String::from_utf8_lossy(&result.stderr)
        );
        String::from_utf8(result.stdout).unwrap()
    };
    let info = inspect("pdfinfo", &[]);
    let actual: usize = info
        .lines()
        .find_map(|line| line.strip_prefix("Pages:"))
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    assert_eq!(actual, count);
    let list = inspect("pdfimages", &["-list"]);
    let mut images = Vec::new();
    for line in list.lines() {
        let fields: Vec<_> = line.split_whitespace().collect();
        if fields.get(2) != Some(&"image") {
            continue;
        }
        let page = fields[0].parse::<usize>().unwrap();
        assert_eq!(page, images.len() + 1);
        assert_eq!(fields[3].parse::<u32>().unwrap(), width);
        assert_eq!(fields[4].parse::<u32>().unwrap(), height);
        images.push(json!({"page":page,"width":width,"height":height,"object":fields[10].parse::<usize>().unwrap()}));
    }
    assert_eq!(images.len(), count);
    assert_eq!(fs::read(&output).unwrap(), pdf);
    let check = json!({"case":case, "pages":pages, "images":images, "png_sha256":pngs,
        "input_sha256":digest(&fs::read(path).unwrap()), "pdf_sha256":digest(&pdf)});
    fs::write(audit.join(format!("{case}.json")), check.to_string()).unwrap();
    assert_eq!(fs::read_dir(tmp.path()).unwrap().count(), 1);
    tmp.close().unwrap();
}

#[test]
fn png_1() {
    render("png_1", 1, 10_000, 9_999);
}

#[test]
fn png_4() {
    render("png_4", 4, 10_000, 9_999);
}

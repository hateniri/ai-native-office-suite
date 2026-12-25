//! The opt-in adapter exercises the real application in private workspaces.
mod b0;
mod b1;
mod b2;
mod inputs;
mod measure;
mod processes;
mod race;
mod repeat;
mod stores;

const DOC: &[u8] = include_bytes!("../seeds/document.jmd");
const SHEET: &[u8] = include_bytes!("../seeds/sheet.jsheet");
const SLIDES: &[u8] = include_bytes!("../seeds/slides.jslide");

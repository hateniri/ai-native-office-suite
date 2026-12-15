//! A rehearsal of the signing order for a contract: who, where and in which
//! order. It performs no identity check, delivery or electronic signature; the
//! evidence-bearing flow belongs to the finalized PDF (docs/SIGNING_SPEC.md).
//! Following FORMAT_SPEC 1.4, the record is kept beside the file, not in it.
use crate::document::Error;
use office_core::{Block, BlockKind, Document, Id, KnownBlock, operations::block_text};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
};

/// One column of the table marked `{.signature}`.
#[derive(Debug, Eq, PartialEq, Serialize)]
pub struct Party {
    label: String,
    name: String,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Signer {
    /// Column of the signature table.
    party: usize,
    name: String,
    signed_at: Option<String>,
}

#[derive(Debug, Deserialize, Serialize)]
struct Record {
    document_id: Id,
    content_hash: String,
    signers: Vec<Signer>,
}

#[derive(Debug, Serialize)]
pub struct State {
    parties: Vec<Party>,
    content_hash: String,
    signers: Vec<Signer>,
    started: bool,
    /// The contract changed after the order was fixed; no mark may be shown.
    stale: bool,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "action", rename_all = "lowercase", deny_unknown_fields)]
pub enum Action {
    Start {
        content_hash: String,
        signers: Vec<Place>,
    },
    Sign {
        content_hash: String,
        position: usize,
    },
    Reset {
        content_hash: Option<String>,
    },
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Place {
    party: usize,
    name: String,
}

fn table(doc: &Document) -> Option<&KnownBlock> {
    let Document::Doc(doc) = doc else { return None };
    doc.blocks.iter().find_map(|b| match b {
        Block::Known(b)
            if b.kind == BlockKind::Table
                && b.attrs
                    .get("classes")
                    .and_then(|c| c.as_array())
                    .is_some_and(|c| c.iter().any(|c| c == "signature")) =>
        {
            Some(b)
        }
        _ => None,
    })
}

/// The header row names the parties; the last row holds each signer's name.
pub fn parties(doc: &Document) -> Vec<Party> {
    let Some(table) = table(doc) else {
        return Vec::new();
    };
    let row = |row: Option<&Block>| -> Vec<String> {
        match row {
            Some(Block::Known(row)) => row
                .children
                .iter()
                .map(|cell| block_text(cell).trim().to_owned())
                .collect(),
            _ => Vec::new(),
        }
    };
    let names = row(table.children.last());
    row(table.children.first())
        .into_iter()
        .enumerate()
        .map(|(i, label)| Party {
            label,
            name: names.get(i).map(|n| signer_name(n)).unwrap_or_default(),
        })
        .collect()
}

/// "代表取締役　緑川 葉子　㊞" is written with the title before a wide space.
fn signer_name(text: &str) -> String {
    let text = text.trim_end_matches(['㊞', '印']).trim();
    text.rsplit('\u{3000}')
        .next()
        .unwrap_or(text)
        .trim()
        .to_owned()
}

fn record_path(file: &Path) -> Result<PathBuf, Error> {
    let (Some(folder), Some(name)) = (file.parent(), file.file_name()) else {
        return Err(Error::new(422, "文書のファイル名を指定してください。"));
    };
    let mut name = name.to_owned();
    name.push(".json");
    Ok(folder.join(".signing").join(name))
}

fn read(file: &Path, id: Id) -> Result<Option<Record>, Error> {
    let bytes = match fs::read(record_path(file)?) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    let record: Record = serde_json::from_slice(&bytes)
        .map_err(|e| Error::new(500, format!("署名の記録を読めません ({e})")))?;
    // Another document may have taken the same file name.
    Ok((record.document_id == id).then_some(record))
}

fn write(file: &Path, record: &Record) -> Result<(), Error> {
    let path = record_path(file)?;
    fs::create_dir_all(path.parent().expect("record folder"))?;
    let pending = path.with_extension("tmp");
    let bytes = serde_json::to_vec_pretty(record).map_err(|e| Error::new(500, e))?;
    fs::write(&pending, bytes)?;
    Ok(fs::rename(pending, path)?)
}

pub fn state(file: &Path, doc: &Document, content_hash: String) -> Result<State, Error> {
    let record = read(file, doc.id())?;
    let started = record.is_some();
    let stale = record
        .as_ref()
        .is_some_and(|r| r.content_hash != content_hash);
    Ok(State {
        parties: parties(doc),
        signers: record.map(|r| r.signers).unwrap_or_default(),
        content_hash,
        started,
        stale,
    })
}

pub fn act(
    file: &Path,
    doc: &Document,
    content_hash: String,
    action: &Action,
) -> Result<State, Error> {
    let current = |seen: &str| {
        if seen == content_hash {
            Ok(())
        } else {
            Err(Error::new(
                409,
                "表示中の契約書は最新ではありません。再読み込みしてください。",
            ))
        }
    };
    match action {
        Action::Start {
            content_hash: seen,
            signers,
        } => {
            current(seen)?;
            if read(file, doc.id())?.is_some() {
                return Err(Error::new(
                    409,
                    "署名の流れは既に始まっています。やり直す場合は「最初からやり直す」を選んでください。",
                ));
            }
            let count = parties(doc).len();
            let mut places: Vec<_> = signers.iter().map(|s| s.party).collect();
            places.sort_unstable();
            if count == 0 || !places.iter().copied().eq(0..count) {
                return Err(Error::new(
                    422,
                    "記名押印欄の当事者を1人ずつ指定してください。",
                ));
            }
            let signers = signers
                .iter()
                .map(|s| {
                    let name = s.name.trim();
                    if name.is_empty()
                        || name.chars().count() > 40
                        || name.chars().any(char::is_control)
                    {
                        return Err(Error::new(
                            422,
                            "署名者の氏名を40文字以内で入力してください。",
                        ));
                    }
                    Ok(Signer {
                        party: s.party,
                        name: name.into(),
                        signed_at: None,
                    })
                })
                .collect::<Result<_, _>>()?;
            write(
                file,
                &Record {
                    document_id: doc.id(),
                    content_hash: content_hash.clone(),
                    signers,
                },
            )?;
        }
        Action::Sign {
            content_hash: seen,
            position,
        } => {
            current(seen)?;
            let mut record = read(file, doc.id())?
                .ok_or_else(|| Error::new(409, "先に署名の順番を決めてください。"))?;
            if record.content_hash != content_hash {
                return Err(Error::new(
                    409,
                    "署名を始めた後に契約書が変わりました。最初からやり直してください。",
                ));
            }
            if record.signers.iter().position(|s| s.signed_at.is_none()) != Some(*position) {
                return Err(Error::new(409, "この署名者の番ではありません。"));
            }
            record.signers[*position].signed_at = Some(chrono::Utc::now().to_rfc3339());
            write(file, &record)?;
        }
        Action::Reset { content_hash: seen } => {
            if let Some(seen) = seen {
                current(seen)?;
            }
            match fs::remove_file(record_path(file)?) {
                Err(e) if e.kind() != ErrorKind::NotFound => return Err(e.into()),
                _ => {}
            }
        }
    }
    state(file, doc, content_hash)
}

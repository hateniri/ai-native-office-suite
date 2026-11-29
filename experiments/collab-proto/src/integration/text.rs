use super::invalid;
use crate::{Id, Op};
use std::io;
use unicode_normalization::{UnicodeNormalization, is_nfc};
use unicode_segmentation::UnicodeSegmentation;

pub(super) fn normalized(input: &str) -> io::Result<String> {
    let value: String = input.replace("\r\n", "\n").nfc().collect();
    if value.chars().any(|c| c < ' ' && !matches!(c, '\t' | '\n')) {
        return Err(invalid("control character cannot be saved in JMD"));
    }
    Ok(value)
}

/// Y.Text may contain decomposed characters when two insertions meet. The
/// caller sees the NFC text saved by office-core. Cut only between native
/// characters. Replacing a whole cluster to simulate an internal cut would
/// duplicate its original characters under concurrent insertions.
pub(super) fn boundary(raw: &str, offset: usize) -> io::Result<usize> {
    let (mut native, mut visible) = (0, 0);
    for cluster in raw.graphemes(true) {
        if visible == offset {
            return Ok(native);
        }
        let canonical: String = cluster.nfc().collect();
        let count = canonical.chars().count();
        let raw_count = cluster.chars().count();
        if offset < visible + count {
            let local = offset - visible;
            if cluster == canonical {
                return Ok(native + local);
            }
            let split = canonical.char_indices().nth(local).unwrap().0;
            let (prefix, suffix) = canonical.split_at(split);
            for (index, (byte, _)) in cluster.char_indices().enumerate().skip(1) {
                if cluster[..byte].nfc().eq(prefix.chars())
                    && cluster[byte..].nfc().eq(suffix.chars())
                {
                    return Ok(native + index);
                }
            }
            return Err(invalid(
                "NFC reorders this boundary; select the entire combining cluster",
            ));
        }
        native += raw_count;
        visible += count;
    }
    if offset == visible {
        Ok(native)
    } else {
        Err(invalid("text range is outside the normalized block"))
    }
}

pub(super) fn splice(id: Id, raw: &str, at: usize, delete: usize, input: &str) -> io::Result<Op> {
    let end = at
        .checked_add(delete)
        .ok_or_else(|| invalid("text range overflows"))?;
    let text = normalized(input)?;
    if is_nfc(raw) {
        if end > raw.chars().count() {
            return Err(invalid("text range is outside the block"));
        }
        return Ok(Op::Splice {
            id,
            at,
            delete,
            text,
        });
    }
    let start = boundary(raw, at)?;
    let end = boundary(raw, end)?;
    Ok(Op::Splice {
        id,
        at: start,
        delete: end - start,
        text,
    })
}

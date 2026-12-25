//! Format-independent operations. SplitMix64 emits little-endian words.
use crate::{MIB, Result};
use std::io::{self, Write};

fn random(mut state: u64, len: usize) -> Vec<u8> {
    let mut bytes = vec![0; len];
    for chunk in bytes.chunks_mut(8) {
        state = state.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        let word = (z ^ (z >> 31)).to_le_bytes();
        chunk.copy_from_slice(&word[..chunk.len()]);
    }
    bytes
}

pub fn bytes(input: &[u8], op: &str, seed: u64, arg: &str) -> Result<Vec<u8>> {
    Ok(match op {
        "empty" if arg.is_empty() => Vec::new(),
        "drop_last" if arg.is_empty() && !input.is_empty() => input[..input.len() - 1].to_vec(),
        "random" | "magic" => {
            let len = arg.parse()?;
            if !(4..=MIB).contains(&len) {
                return Err("invalid random length".into());
            }
            let mut buf = random(seed, len);
            if op == "magic" {
                buf[..4].copy_from_slice(b"PK\x03\x04");
            }
            buf
        }
        "cut" => {
            let percent = arg.parse::<usize>()?;
            if !(1..100).contains(&percent) {
                return Err("invalid cut percentage".into());
            }
            input[..input.len() * percent / 100].to_vec()
        }
        _ => return Err("unknown byte mutation or argument".into()),
    })
}

pub fn fill(out: &mut impl Write, byte: u8, mut len: usize) -> io::Result<()> {
    let block = [byte; 64 * 1024];
    while len > 0 {
        let size = len.min(block.len());
        out.write_all(&block[..size])?;
        len -= size;
    }
    Ok(())
}

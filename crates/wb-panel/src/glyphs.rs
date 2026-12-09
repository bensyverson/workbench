//! The picture's font: the glyphs of `font.rs`, decoded once, as rows of bits (the retired JS panel module's font.js `decode`).

use crate::font::{DATA, HEIGHT, RUNS, WIDTH};
use std::sync::OnceLock;

fn unbase64(text: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len() * 3 / 4);
    let (mut bits, mut n) = (0u32, 0);
    for c in text.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => continue,
        };
        bits = (bits << 6) | u32::from(v);
        n += 6;
        if n >= 8 {
            n -= 8;
            out.push((bits >> n) as u8);
            bits &= (1 << n) - 1;
        }
    }
    out
}

fn bytes() -> &'static [u8] {
    static BYTES: OnceLock<Vec<u8>> = OnceLock::new();
    BYTES.get_or_init(|| unbase64(DATA))
}

/// The rows of a glyph, `WIDTH` bits each with the leftmost pixel the highest bit; `None` for a character the font
/// lacks.
pub fn glyph(cp: u32) -> Option<[u16; HEIGHT]> {
    let size = (WIDTH * HEIGHT).div_ceil(8);
    let mut at = 0;
    for &(first, count) in &RUNS {
        if cp >= first && cp < first + count {
            let base = at + (cp - first) as usize * size;
            let data = bytes().get(base..base + size)?;
            let mut rows = [0u16; HEIGHT];
            for (row, bits) in rows.iter_mut().enumerate() {
                for i in row * WIDTH..(row + 1) * WIDTH {
                    *bits = (*bits << 1) | u16::from((data[i >> 3] >> (7 - (i & 7))) & 1);
                }
            }
            return Some(rows);
        }
        at += count as usize * size;
    }
    None
}

//! The flat output frame: little-endian u32 words, no tree. Layout, in words:
//!
//! header (16): 0 version, 1 flags, 2 text_len16, 3 nlines, 4 nspans, 5 ndiags, 6 blob_len (bytes),
//! 7 win_lo, 8 win_hi (lines, hi exclusive), 9 edit_start16, 10 edit_del16, 11 edit_ins16,
//! 12 caret16, 13 undo_depth, 14 redo_depth, 15 doc_bytes.
//! then: line starts (win_hi - win_lo + 1 words, UTF-16 offsets, the last closing the window),
//! spans (3 words each: start16, end16, kind), diagnostics (6 words each: start16, end16,
//! code number, 0, message offset, message length), the undo/redo replacement text as UTF-16
//! padded to a whole word, then the message bytes (UTF-8), padded to a whole word.

use crate::model::Model;

pub const FLAG_STALE: u32 = 1;
pub const FLAG_EDIT: u32 = 2;
pub const FLAG_COMPOSING: u32 = 4;
pub const NO_CARET: u32 = u32::MAX;
pub const HEADER_WORDS: usize = 16;

/// An undo or redo step the page must apply to the textarea.
pub struct EditInfo {
    pub start16: usize,
    pub del16: usize,
    pub text: String,
    pub caret16: usize,
}

fn word(out: &mut Vec<u8>, w: u32) {
    out.extend_from_slice(&w.to_le_bytes());
}

/// Builds the frame for lines `win` (all lines when `win.1 == 0`).
pub fn build(m: &Model, win: (usize, usize), edit: Option<&EditInfo>, out: &mut Vec<u8>) {
    let lines = m.line_starts();
    let nlines = lines.len() - 1;
    let (lo, hi) = if win.1 == 0 {
        (0, nlines)
    } else {
        (win.0.min(nlines), win.1.clamp(win.0.min(nlines), nlines))
    };
    let (from, to) = (lines[lo], lines[hi]);
    // Spans are sorted by start and never overlap, so the window is a slice.
    let a = m.spans.partition_point(|h| h.end <= from);
    let b = m.spans.partition_point(|h| h.start < to);
    let spans = &m.spans[a..b.max(a)];
    let mut blob = Vec::new();
    let mut flags = 0;
    if m.stale {
        flags |= FLAG_STALE;
    }
    if edit.is_some() {
        flags |= FLAG_EDIT;
    }
    if m.composing {
        flags |= FLAG_COMPOSING;
    }
    let ins: Vec<u16> = edit.map_or(Vec::new(), |e| e.text.encode_utf16().collect());
    let (undo, redo) = m.history.depths();
    out.clear();
    for w in [
        1,
        flags,
        lines[nlines],
        nlines as u32,
        spans.len() as u32,
        m.diags.len() as u32,
        0, // blob_len, patched below
        lo as u32,
        hi as u32,
        edit.map_or(0, |e| e.start16 as u32),
        edit.map_or(0, |e| e.del16 as u32),
        ins.len() as u32,
        edit.map_or(NO_CARET, |e| e.caret16 as u32),
        undo as u32,
        redo as u32,
        m.text.len() as u32,
    ] {
        word(out, w);
    }
    for l in &lines[lo..=hi] {
        word(out, *l);
    }
    for h in spans {
        word(out, h.start);
        word(out, h.end);
        word(out, h.kind);
    }
    for d in &m.diags {
        for w in [d.start, d.end, d.number, 0, blob.len() as u32, d.message.len() as u32] {
            word(out, w);
        }
        blob.extend_from_slice(d.message.as_bytes());
    }
    for u in &ins {
        out.extend_from_slice(&u.to_le_bytes());
    }
    if ins.len() % 2 == 1 {
        out.extend_from_slice(&[0, 0]);
    }
    out.extend_from_slice(&blob);
    out.resize(out.len().div_ceil(4) * 4, 0);
    out[6 * 4..6 * 4 + 4].copy_from_slice(&(blob.len() as u32).to_le_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_holds_only_its_lines_spans() {
        let mut m = Model::default();
        m.set_text("let a = 1\nlet b = 2\nlet c = 3\n".into());
        let mut all = Vec::new();
        build(&m, (0, 0), None, &mut all);
        let mut one = Vec::new();
        build(&m, (1, 2), None, &mut one);
        let w = |f: &[u8], i: usize| u32::from_le_bytes(f[i * 4..i * 4 + 4].try_into().unwrap());
        assert_eq!((w(&all, 3), w(&all, 4)), (4, 6)); // 4 lines (last empty), let + 1 num... per line
        assert_eq!((w(&one, 7), w(&one, 8), w(&one, 4)), (1, 2, 2));
        assert_eq!((w(&one, HEADER_WORDS), w(&one, HEADER_WORDS + 1)), (10, 20));
    }
}

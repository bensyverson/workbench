//! The text model: UTF-8 text with a UTF-16 map at the edge, edits, reparse, highlight spans.

use crate::history::History;
use bench_syntax::lexer::{Kind, lex};
use bench_syntax::parse;
use wb_base::{OffsetMap, Span};

/// Highlight kinds the page styles. Plain identifiers and punctuation get no span.
pub const KW: u32 = 1;
pub const NUM: u32 = 2;
pub const STR: u32 = 3;
pub const CHAR: u32 = 4;
pub const COMMENT: u32 = 5;
pub const TYPE: u32 = 6;
pub const FN_NAME: u32 = 7;
pub const DOC: u32 = 8;

/// A highlight span in UTF-16 units.
#[derive(Clone, Copy)]
pub struct Hl {
    pub start: u32,
    pub end: u32,
    pub kind: u32,
}

/// A diagnostic in UTF-16 units.
#[derive(Clone)]
pub struct Diag {
    pub start: u32,
    pub end: u32,
    pub number: u32,
    pub message: String,
}

/// When the core reparses after an edit.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Policy {
    /// Every edit.
    Always,
    /// Not while an IME composition is open; once it ends.
    SkipComposing,
    /// As `SkipComposing`, and on a document of `DEBOUNCE_BYTES` or more, only after a quiet
    /// period (`tick`), never per keystroke.
    Debounce,
}

pub const DEBOUNCE_BYTES: usize = 200_000;
pub const QUIET_MS: f64 = 120.0;

pub struct Model {
    pub text: String,
    pub map: OffsetMap,
    pub history: History,
    pub spans: Vec<Hl>,
    pub diags: Vec<Diag>,
    pub composing: bool,
    pub policy: Policy,
    /// Spans describe an older text (shifted, not recomputed).
    pub stale: bool,
    pub last_edit: f64,
}

impl Default for Model {
    fn default() -> Model {
        Model {
            text: String::new(),
            map: OffsetMap::new(""),
            history: History::default(),
            spans: Vec::new(),
            diags: Vec::new(),
            composing: false,
            policy: Policy::Always,
            stale: false,
            last_edit: 0.0,
        }
    }
}

/// UTF-16 to UTF-8 for a replacement; unpaired surrogates become U+FFFD, one unit each way.
pub fn from_utf16(units: &[u16]) -> String {
    String::from_utf16_lossy(units)
}

impl Model {
    pub fn len16(&self) -> usize {
        self.map.utf16(self.text.len()).unwrap_or(0)
    }

    pub fn set_text(&mut self, text: String) {
        self.text = text;
        self.map = OffsetMap::new(&self.text);
        self.history.clear();
        self.composing = false;
        self.reparse();
    }

    /// Applies an edit in UTF-16 units. `None` when the range is not on character boundaries.
    pub fn edit(&mut self, start16: usize, end16: usize, with: &str, now: f64) -> Option<()> {
        let (s, e) = (self.map.byte(start16)?, self.map.byte(end16)?);
        if s > e {
            return None;
        }
        let removed = self.text[s..e].to_string();
        self.history.record(s, &removed, with, now, self.composing);
        self.apply(s, e, with, now, Some((start16, end16)), true);
        Some(())
    }

    /// Replaces bytes `s..e` with `with`, then reparses or shifts spans as the policy says.
    pub fn apply(&mut self, s: usize, e: usize, with: &str, now: f64, r16: Option<(usize, usize)>, typed: bool) {
        let r16 = r16.unwrap_or_else(|| (self.map.utf16(s).unwrap_or(0), self.map.utf16(e).unwrap_or(0)));
        self.text.replace_range(s..e, with);
        self.map = OffsetMap::new(&self.text);
        let new16 = with.encode_utf16().count();
        let quiet = now - self.last_edit >= QUIET_MS;
        self.last_edit = now;
        let defer = match self.policy {
            Policy::Always => false,
            Policy::SkipComposing => self.composing && typed,
            Policy::Debounce => (self.composing && typed) || (self.text.len() >= DEBOUNCE_BYTES && typed && !quiet),
        };
        if defer {
            self.shift(r16.0 as u32, r16.1 as u32, new16 as u32);
            self.stale = true;
        } else {
            self.reparse();
        }
    }

    /// Keeps spans and diagnostics roughly in place across an edit that is not reparsed.
    fn shift(&mut self, s: u32, e: u32, new_len: u32) {
        let moved = |x: u32| (x - e) + s + new_len;
        self.spans.retain_mut(|h| {
            if h.end <= s {
                true
            } else if h.start >= e {
                h.start = moved(h.start);
                h.end = moved(h.end);
                true
            } else {
                false
            }
        });
        self.diags.retain_mut(|d| {
            if d.end <= s {
                true
            } else if d.start >= e {
                d.start = moved(d.start);
                d.end = moved(d.end);
                true
            } else {
                false
            }
        });
    }

    pub fn end_composition(&mut self, now: f64) {
        self.composing = false;
        self.history.close();
        if self.stale && self.policy != Policy::Debounce {
            self.reparse();
        } else if self.stale {
            self.last_edit = now;
        }
    }

    /// Reparses a pending, deferred edit once the typing has paused.
    pub fn tick(&mut self, now: f64) -> bool {
        if self.stale && !self.composing && now - self.last_edit >= QUIET_MS {
            self.reparse();
            return true;
        }
        false
    }

    pub fn undo(&mut self, now: f64) -> Option<(usize, usize, String, usize)> {
        let a = self.history.undo()?;
        Some(self.replay(a, now))
    }

    pub fn redo(&mut self, now: f64) -> Option<(usize, usize, String, usize)> {
        let a = self.history.redo()?;
        Some(self.replay(a, now))
    }

    /// Applies an undo or redo step; returns the edit in UTF-16 units and the new caret.
    fn replay(&mut self, a: crate::history::Applied, now: f64) -> (usize, usize, String, usize) {
        let s16 = self.map.utf16(a.start).unwrap_or(0);
        let e16 = self.map.utf16(a.start + a.del).unwrap_or(s16);
        let caret = s16 + a.text.encode_utf16().count();
        self.composing = false;
        self.apply(a.start, a.start + a.del, &a.text, now, Some((s16, e16)), false);
        (s16, e16 - s16, a.text, caret)
    }

    /// Lexes and parses the whole text; replaces spans and diagnostics.
    pub fn reparse(&mut self) {
        self.stale = false;
        let parsed = parse(&self.text);
        self.diags.clear();
        for d in &parsed.diagnostics {
            if let Some([a, b]) = self.map.range16(d.range) {
                let number = d.code.trim_start_matches('E').parse().unwrap_or(0);
                self.diags.push(Diag {
                    start: a as u32,
                    end: b as u32,
                    number,
                    message: d.message.clone(),
                });
            }
        }
        self.highlight();
    }

    fn push(&mut self, byte: Span, kind: u32) {
        if let Some([a, b]) = self.map.range16(byte) {
            self.spans.push(Hl {
                start: a as u32,
                end: b as u32,
                kind,
            });
        }
    }

    /// Token spans from the lexer, plus comments found in the gaps the lexer skipped.
    fn highlight(&mut self) {
        let text = std::mem::take(&mut self.text);
        self.spans.clear();
        let lexed = lex(&text, 0, text.len());
        let mut prev_end = 0;
        let mut after_fn = false;
        for t in &lexed.tokens {
            self.comments(&text, prev_end, t.start);
            let kind = match t.kind {
                Kind::Kw => Some(KW),
                Kind::Int | Kind::Float => Some(NUM),
                Kind::Str => Some(STR),
                Kind::Char => Some(CHAR),
                Kind::Ident if after_fn => Some(FN_NAME),
                Kind::Ident if t.text.as_bytes()[0].is_ascii_uppercase() => Some(TYPE),
                _ => None,
            };
            after_fn = t.kind == Kind::Kw && t.text == "fn";
            if let Some(k) = kind {
                self.push(Span::new(t.start, t.end), k);
            }
            prev_end = t.end.max(prev_end);
        }
        self.comments(&text, prev_end, text.len());
        self.text = text;
    }

    fn comments(&mut self, text: &str, from: usize, to: usize) {
        let gap = &text[from.min(to)..to];
        let mut at = 0;
        while let Some(i) = gap[at..].find("//") {
            let s = at + i;
            let e = gap[s..].find('\n').map_or(gap.len(), |n| s + n);
            let kind = if gap[s..].starts_with("///") { DOC } else { COMMENT };
            self.push(Span::new(from + s, from + e), kind);
            at = e;
        }
    }

    /// Start offsets (UTF-16) of every line, then the text length as a closing entry.
    pub fn line_starts(&self) -> Vec<u32> {
        let mut out = vec![0];
        let mut u = 0u32;
        for c in self.text.chars() {
            u += c.len_utf16() as u32;
            if c == '\n' {
                out.push(u);
            }
        }
        out.push(u);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model(src: &str) -> Model {
        let mut m = Model::default();
        m.set_text(src.into());
        m
    }

    #[test]
    fn spans_are_in_utf16_after_astral_text() {
        let m = model("// \u{1F600}\nlet x: Int = 1\n");
        let kinds: Vec<(u32, u32, u32)> = m.spans.iter().map(|h| (h.start, h.end, h.kind)).collect();
        assert_eq!(kinds[0], (0, 5, COMMENT));
        assert!(kinds.contains(&(6, 9, KW)));
        assert!(kinds.contains(&(13, 16, TYPE)));
        assert!(kinds.contains(&(19, 20, NUM)));
    }

    #[test]
    fn edit_in_utf16_units_and_diagnostics() {
        let mut m = model("bench 1\n// \u{1F600}\nlet a = 1\n");
        assert!(m.diags.is_empty());
        // The emoji spans UTF-16 offsets 11..13; inside it is refused.
        assert!(m.edit(12, 12, "x", 0.0).is_none());
        // After the code, past the emoji: "let a = 1" ends at 14 + 9 = 23.
        m.edit(23, 23, "@", 1.0).unwrap();
        assert_eq!(m.diags.len(), 1);
        assert_eq!((m.diags[0].start, m.diags[0].end), (23, 24));
    }

    #[test]
    fn undo_restores_text_and_redo_reapplies() {
        let mut m = model("");
        for (i, c) in "abc".chars().enumerate() {
            m.edit(i, i, &c.to_string(), i as f64).unwrap();
        }
        let (s, d, t, caret) = m.undo(10.0).unwrap();
        assert_eq!((s, d, t.as_str(), caret), (0, 3, "", 0));
        assert_eq!(m.text, "");
        m.redo(11.0).unwrap();
        assert_eq!(m.text, "abc");
    }

    #[test]
    fn composing_defers_reparse_and_shifts_spans() {
        let mut m = model("let a = 1\nlet b = 2\n");
        m.policy = Policy::SkipComposing;
        m.composing = true;
        m.edit(0, 0, "x", 0.0).unwrap();
        assert!(m.stale);
        assert!(m.spans.iter().any(|h| h.start == 11 && h.kind == KW));
        m.end_composition(1.0);
        assert!(!m.stale);
    }

    #[test]
    fn debounce_waits_for_quiet_on_big_documents() {
        let src = "let a = 1\n".repeat(30_000);
        let mut m = model(&src);
        m.policy = Policy::Debounce;
        m.edit(0, 0, "x", 1000.0).unwrap();
        m.edit(1, 1, "y", 1010.0).unwrap();
        assert!(m.stale);
        assert!(!m.tick(1050.0));
        assert!(m.tick(1200.0));
        assert!(!m.stale);
    }
}

//! The text model: UTF-8 text with a UTF-16 map at the edge, edits, reparse, highlight spans.

use crate::history::{Applied, History};
use bench_syntax::ast::Decl;
use bench_syntax::lexer::{SourceToken, TokenKind};
use bench_syntax::parse;
use wb_abi::schema::{severity, span_kind};
use wb_abi::{Diag16, Span16};
use wb_base::{OffsetMap, Severity};

/// When the model reparses after an edit.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Policy {
    /// Every edit.
    Always,
    /// Not while an IME composition is open; once it ends.
    SkipComposing,
    /// As `SkipComposing`, and a document of `DEBOUNCE_BYTES` or more reparses only after a
    /// quiet period (`tick`), never per keystroke.
    Debounce,
}

pub const DEBOUNCE_BYTES: usize = 200_000;
pub const QUIET_MS: f64 = 120.0;

/// An undo or redo step in UTF-16 units: replace `del` units at `start` with `text`.
pub struct Step {
    pub start: usize,
    pub del: usize,
    pub text: String,
    pub caret: usize,
}

/// A diagnostic as the page shows it: the frame's record, plus the code as written and the tip.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    pub d: Diag16,
    pub code: String,
    pub tip: String,
}

pub struct Model {
    pub text: String,
    pub map: OffsetMap,
    /// Byte offset of each line's start, then the text length.
    pub line_bytes: Vec<usize>,
    /// This text's own history, for a model used alone; a set of texts ([`crate::texts::Texts`]) keeps one history for all of them.
    pub history: History,
    pub spans: Vec<Span16>,
    pub diags: Vec<Finding>,
    /// The entry file's functions that take no parameters, in the order written.
    pub functions: Vec<String>,
    pub composing: bool,
    pub policy: Policy,
    /// Spans describe an older text (shifted, not recomputed).
    pub stale: bool,
    pub last_edit: f64,
    /// Not Bench source (a manifest, a data file): no spans, no findings, no functions.
    pub plain: bool,
}

impl Default for Model {
    fn default() -> Model {
        Model {
            text: String::new(),
            map: OffsetMap::new(""),
            line_bytes: vec![0, 0],
            history: History::default(),
            spans: Vec::new(),
            diags: Vec::new(),
            functions: Vec::new(),
            composing: false,
            policy: Policy::Debounce,
            stale: false,
            last_edit: 0.0,
            plain: false,
        }
    }
}

/// UTF-16 to UTF-8; an unpaired surrogate becomes U+FFFD, one unit each way, so offsets agree.
pub fn from_utf16(units: &[u16]) -> String {
    String::from_utf16_lossy(units)
}

/// A diagnostic of the text `map` was built from, in the page's shape; `None` when its range
/// does not fit the text.
pub fn finding(map: &OffsetMap, d: &wb_base::Diagnostic) -> Option<Finding> {
    finding_at(map, d.range.start, d.range.end, d.severity, &d.code, &d.message, &d.tip)
}

/// A `schema::severity` word of a severity.
pub fn word_of(sev: Severity) -> u32 {
    match sev {
        Severity::Error => severity::ERROR,
        Severity::Warning => severity::WARNING,
        Severity::Note => severity::NOTE,
    }
}

/// The severity a `schema::severity` word names (a word it does not know is a warning).
pub fn from_word(word: u32) -> Severity {
    match word {
        severity::ERROR => Severity::Error,
        severity::NOTE => Severity::Note,
        _ => Severity::Warning,
    }
}

/// A finding from a byte range of the text `map` was built from (what a run report carries).
pub fn finding_at(
    map: &OffsetMap,
    start: usize,
    end: usize,
    sev: Severity,
    code: &str,
    message: &str,
    tip: &str,
) -> Option<Finding> {
    let [a, b] = map.range16(wb_base::Span::new(start, end))?;
    Some(Finding {
        d: Diag16 {
            start: a as u32,
            end: b as u32,
            code: wb_abi::pack_code(code),
            severity: word_of(sev),
            message: message.to_string(),
        },
        code: code.to_string(),
        tip: tip.to_string(),
    })
}

/// The change from `old` to `new` as byte offsets: `old[start..old_end]` became
/// `new[start..new_end]`. The caret (a byte offset in `new`) decides which side of a repeated
/// run the change sits on, so typing the same letter twice stays adjacent. Never splits a character.
pub fn diff(old: &str, new: &str, caret: usize) -> (usize, usize, usize) {
    let (a, b) = (old.as_bytes(), new.as_bytes());
    let max = a.len().min(b.len());
    let mut pre = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    while pre > 0 && !(old.is_char_boundary(pre) && new.is_char_boundary(pre)) {
        pre -= 1;
    }
    let mut suf = a
        .iter()
        .rev()
        .zip(b.iter().rev())
        .take(max - pre)
        .take_while(|(x, y)| x == y)
        .count();
    suf = suf.min(b.len().saturating_sub(caret));
    while suf > 0 && !(old.is_char_boundary(a.len() - suf) && new.is_char_boundary(b.len() - suf)) {
        suf -= 1;
    }
    (pre, a.len() - suf, b.len() - suf)
}

impl Model {
    /// Replaces the whole text with `new` as the one edit it differs by (the page hands over
    /// text when it cannot say what changed). `caret16` is the box's caret in `new`.
    pub fn replace_all(&mut self, new: String, caret16: usize, now: f64) {
        let caret = self.byte_in(&new, caret16);
        let (start, old_end, new_end) = diff(&self.text, &new, caret);
        if start == old_end && start == new_end {
            return;
        }
        let (s16, e16) = (self.map.utf16(start).unwrap_or(0), self.map.utf16(old_end).unwrap_or(0));
        let _ = self.edit(s16, e16, &new[start..new_end], now);
    }

    /// The byte offset of a UTF-16 offset in `text` (clamped to its end).
    pub fn byte_in(&self, text: &str, utf16: usize) -> usize {
        let mut units = 0;
        for (i, c) in text.char_indices() {
            if units >= utf16 {
                return i;
            }
            units += c.len_utf16();
        }
        text.len()
    }

    /// The document's length in UTF-16 units.
    pub fn len16(&self) -> usize {
        self.map.utf16(self.text.len()).unwrap_or(0)
    }

    pub fn nlines(&self) -> usize {
        self.line_bytes.len() - 1
    }

    /// Replaces the whole document. The undo history goes with it: a step recorded against the
    /// old text would edit the new one at offsets that mean nothing there.
    pub fn set_text(&mut self, text: String) {
        self.text = text;
        self.rebuild();
        self.history.clear();
        self.composing = false;
        self.reparse();
    }

    fn rebuild(&mut self) {
        self.map = OffsetMap::new(&self.text);
        self.line_bytes.clear();
        self.line_bytes.push(0);
        self.line_bytes
            .extend(self.text.match_indices('\n').map(|(i, _)| i + 1));
        self.line_bytes.push(self.text.len());
    }

    /// Applies an edit in UTF-16 units. `None` when the range is not on character boundaries.
    pub fn edit(&mut self, start16: usize, end16: usize, with: &str, now: f64) -> Option<()> {
        let (s, e) = self.locate(start16, end16)?;
        let removed = self.text[s..e].to_string();
        self.history.record(s, &removed, with, now, self.composing);
        self.apply(s, e, with, now, (start16, end16), true);
        Some(())
    }

    /// The bytes of a UTF-16 range; `None` when it is not on character boundaries.
    pub fn locate(&self, start16: usize, end16: usize) -> Option<(usize, usize)> {
        let (s, e) = (self.map.byte(start16)?, self.map.byte(end16)?);
        (s <= e).then_some((s, e))
    }

    /// An edit the caller records in its own history (a set of texts shares one): the bytes
    /// `s..e` (from [`Model::locate`]) become `with`.
    pub fn splice(&mut self, s: usize, e: usize, with: &str, now: f64, r16: (usize, usize)) {
        self.apply(s, e, with, now, r16, true);
    }

    /// An edit that is a step of its own: typing before it and after it does not merge into it (a Grip's release).
    pub fn edit_alone(&mut self, start16: usize, end16: usize, with: &str, now: f64) -> Option<()> {
        self.history.close();
        self.edit(start16, end16, with, now)?;
        self.history.close();
        Some(())
    }

    fn apply(&mut self, s: usize, e: usize, with: &str, now: f64, r16: (usize, usize), typed: bool) {
        self.text.replace_range(s..e, with);
        self.rebuild();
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
        self.diags.retain_mut(|f| {
            let d = &mut f.d;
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

    pub fn begin_composition(&mut self) {
        self.composing = true;
        // An open typing run ends where a composition begins.
        self.history.close();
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

    /// Reparses a pending, deferred edit once typing has paused; true when it did.
    pub fn tick(&mut self, now: f64) -> bool {
        if self.stale && !self.composing && now - self.last_edit >= QUIET_MS {
            self.reparse();
            return true;
        }
        false
    }

    pub fn undo(&mut self, now: f64) -> Option<Step> {
        let a = self.history.undo()?;
        Some(self.replay(&a, now))
    }

    pub fn redo(&mut self, now: f64) -> Option<Step> {
        let a = self.history.redo()?;
        Some(self.replay(&a, now))
    }

    /// Applies what an undo or redo of the shared history did to this text.
    pub fn replay(&mut self, a: &Applied, now: f64) -> Step {
        let s16 = self.map.utf16(a.start).unwrap_or(0);
        let e16 = self.map.utf16(a.start + a.del).unwrap_or(s16);
        let caret = s16 + a.text.encode_utf16().count();
        self.composing = false;
        self.apply(a.start, a.start + a.del, &a.text, now, (s16, e16), false);
        Step {
            start: s16,
            del: e16 - s16,
            text: a.text.clone(),
            caret,
        }
    }

    /// Parses the whole text once; replaces the spans, the diagnostics and the function list.
    pub fn reparse(&mut self) {
        self.stale = false;
        if self.plain {
            self.diags.clear();
            self.spans.clear();
            self.functions.clear();
            return;
        }
        let parsed = parse(&self.text);
        self.diags.clear();
        for d in &parsed.diagnostics {
            if let Some(f) = finding(&self.map, d) {
                self.diags.push(f);
            }
        }
        self.functions = parsed
            .file
            .decls
            .iter()
            .filter_map(|d| match d {
                Decl::Fn(f) if f.params.is_empty() => Some(f.head.name.clone()),
                _ => None,
            })
            .collect();
        self.highlight(&parsed.tokens);
    }

    fn highlight(&mut self, tokens: &[SourceToken]) {
        self.spans.clear();
        let mut after_fn = false;
        for t in tokens {
            let word = &self.text[t.start..t.end];
            let kind = match t.kind {
                TokenKind::Keyword => Some(span_kind::KEYWORD),
                TokenKind::Int | TokenKind::Float => Some(span_kind::NUMBER),
                TokenKind::Str => Some(span_kind::STRING),
                TokenKind::Char => Some(span_kind::CHAR),
                TokenKind::Comment => Some(span_kind::COMMENT),
                TokenKind::DocComment => Some(span_kind::DOC_COMMENT),
                TokenKind::Ident if after_fn => Some(span_kind::FN_NAME),
                TokenKind::Ident if word.as_bytes()[0].is_ascii_uppercase() => Some(span_kind::TYPE_NAME),
                TokenKind::Ident | TokenKind::Punct => None,
            };
            after_fn = t.kind == TokenKind::Keyword && word == "fn";
            if let (Some(kind), Some([start, end])) = (kind, self.map.range16(wb_base::Span::new(t.start, t.end))) {
                self.spans.push(Span16 {
                    start: start as u32,
                    end: end as u32,
                    kind,
                });
            }
        }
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

    fn kinds(m: &Model) -> Vec<(u32, u32, u32)> {
        m.spans.iter().map(|h| (h.start, h.end, h.kind)).collect()
    }

    #[test]
    fn spans_are_in_utf16_after_astral_text() {
        let m = model("// \u{1F600}\nlet x: Int = 1\n");
        let k = kinds(&m);
        assert_eq!(k[0], (0, 5, span_kind::COMMENT));
        assert!(k.contains(&(6, 9, span_kind::KEYWORD)));
        assert!(k.contains(&(13, 16, span_kind::TYPE_NAME)));
        assert!(k.contains(&(19, 20, span_kind::NUMBER)));
    }

    #[test]
    fn doc_comments_function_names_and_the_parameterless_list() {
        let m = model(
            "bench 1\n/// d\nfn a() -> int { return 1 }\nfn b(x: int) -> int { return x }\nfn c() -> int { return 2 }\n",
        );
        let k = kinds(&m);
        assert!(k.iter().any(|s| s.2 == span_kind::DOC_COMMENT));
        assert_eq!(k.iter().filter(|s| s.2 == span_kind::FN_NAME).count(), 3);
        assert_eq!(m.functions, vec!["a", "c"]);
        assert!(m.diags.is_empty());
    }

    #[test]
    fn edit_in_utf16_units_and_diagnostics() {
        let mut m = model("bench 1\n// \u{1F600}\nlet a = 1\n");
        assert!(m.diags.is_empty());
        // The emoji spans UTF-16 offsets 11..13; inside it is refused.
        assert!(m.edit(12, 12, "x", 0.0).is_none());
        m.edit(23, 23, "@", 1.0).unwrap();
        assert_eq!(m.diags.len(), 1);
        assert_eq!((m.diags[0].d.start, m.diags[0].d.end), (23, 24));
        assert_eq!(m.diags[0].code.chars().next(), Some('E'));
        assert_eq!(wb_abi::unpack_code(m.diags[0].d.code), m.diags[0].code);
    }

    #[test]
    fn undo_restores_text_and_redo_reapplies() {
        let mut m = model("");
        for (i, c) in "abc".chars().enumerate() {
            m.edit(i, i, &c.to_string(), i as f64).unwrap();
        }
        let s = m.undo(10.0).unwrap();
        assert_eq!((s.start, s.del, s.text.as_str(), s.caret), (0, 3, "", 0));
        assert_eq!(m.text, "");
        m.redo(11.0).unwrap();
        assert_eq!(m.text, "abc");
    }

    #[test]
    fn replacing_the_document_clears_the_history() {
        let mut m = model("let a = 1\n");
        m.edit(0, 0, "x", 0.0).unwrap();
        assert_eq!(m.history.depths(), (1, 0));
        m.set_text("something else entirely, much longer than the first text\n".into());
        assert_eq!(m.history.depths(), (0, 0));
        assert!(m.undo(1.0).is_none(), "an old step must not edit the new text");
        assert!(m.redo(1.0).is_none());
    }

    #[test]
    fn composing_defers_reparse_and_shifts_spans() {
        let mut m = model("let a = 1\nlet b = 2\n");
        m.policy = Policy::SkipComposing;
        m.begin_composition();
        m.edit(0, 0, "x", 0.0).unwrap();
        assert!(m.stale);
        assert!(m.spans.iter().any(|h| h.start == 11 && h.kind == span_kind::KEYWORD));
        m.end_composition(1.0);
        assert!(!m.stale);
    }

    #[test]
    fn debounce_waits_for_quiet_on_big_documents_only() {
        let src = "let a = 1\n".repeat(30_000);
        let mut m = model(&src);
        m.edit(0, 0, "x", 1000.0).unwrap();
        m.edit(1, 1, "y", 1010.0).unwrap();
        assert!(m.stale);
        assert!(!m.tick(1050.0));
        assert!(m.tick(1200.0));
        assert!(!m.stale);
        let mut small = model("let a = 1\n");
        small.edit(0, 0, "x", 1000.0).unwrap();
        small.edit(1, 1, "y", 1010.0).unwrap();
        assert!(!small.stale);
    }

    #[test]
    fn diff_finds_the_one_range_and_the_caret_steers_repeats() {
        assert_eq!(diff("abcdef", "abXXdef", 4), (2, 3, 4));
        assert_eq!(diff("same", "same", 4), (4, 4, 4));
        // A letter typed after a run of the same letter stays at the caret.
        assert_eq!(diff("aaa", "aaaa", 4), (3, 3, 4));
        // The suffix never reaches past the caret: "x" typed in "ab" -> "axb" with the caret after it.
        assert_eq!(diff("ab", "axb", 2), (1, 1, 2));
        // A change inside a two-byte character never splits it.
        assert_eq!(diff("\u{e9}", "\u{e8}", 2), (0, 2, 2));
        // Deletion.
        assert_eq!(diff("hello", "helo", 3), (3, 4, 3));
    }

    #[test]
    fn replace_all_is_one_edit_in_history_and_ignores_equal_text() {
        let mut m = model("let a = 1\nlet b = 2\n");
        m.replace_all("let a = 1\nlet b = 22\n".into(), 20, 0.0);
        assert_eq!(m.text, "let a = 1\nlet b = 22\n");
        assert_eq!(m.history.depths(), (1, 0));
        m.replace_all(m.text.clone(), 0, 1.0);
        assert_eq!(m.history.depths(), (1, 0), "no change is no step");
        m.replace_all("\u{1F600}let a = 1\nlet b = 22\n".into(), 2, 5000.0);
        assert_eq!(m.history.depths(), (2, 0));
        let s = m.undo(9000.0).unwrap();
        assert_eq!((s.start, s.del, s.text.as_str()), (0, 2, ""));
    }

    /// WebKit confirms a composition by deleting the pending text (`deleteCompositionText`) and
    /// inserting the final text (`insertFromComposition`), both before `compositionend`. The
    /// delete empties the composition's group (popped); the insert is then the one step.
    #[test]
    fn a_webkit_commit_is_one_undo_step() {
        let mut m = model("a");
        m.begin_composition();
        for (i, s) in [
            "n",
            "\u{306b}",
            "\u{306b}h",
            "\u{306b}\u{307b}",
            "\u{65e5}\u{672c}\u{8a9e}",
        ]
        .iter()
        .enumerate()
        {
            m.replace_all(format!("a{s}"), 1 + s.encode_utf16().count(), i as f64);
        }
        m.replace_all("a".into(), 1, 10.0);
        assert_eq!(m.history.depths(), (0, 0), "the emptied group is dropped");
        m.replace_all("a\u{65e5}\u{672c}\u{8a9e}".into(), 4, 11.0);
        m.end_composition(12.0);
        assert_eq!(m.history.depths(), (1, 0));
        let s = m.undo(20.0).unwrap();
        assert_eq!((s.start, s.del, s.text.as_str()), (1, 3, ""));
        assert_eq!(m.text, "a");
        m.redo(21.0).unwrap();
        assert_eq!(m.text, "a\u{65e5}\u{672c}\u{8a9e}");
    }

    #[test]
    fn lines_are_counted_in_bytes_and_a_final_newline_makes_an_empty_line() {
        let m = model("a\n\u{e9}\n");
        assert_eq!(m.line_bytes, vec![0, 2, 5, 5]);
        assert_eq!(m.nlines(), 3);
    }
}

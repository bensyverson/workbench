//! Text width and line breaks. The caller supplies widths through `Measure`; `Monospace` is the CLI's bound: one
//! monospace size, 11 px with 15 px lines, an advance of 0.62 em for Latin, Greek, Cyrillic and common punctuation,
//! 1 em for wide and unknown characters and 1.37 em for emoji, so a measured face is never wider than the solver says.

use crate::tables::{
    COVERED, EMOJI_PRESENTATION, NFD_INTO_COVERED, NFD_OUT_OF_COVERED, PICTOGRAPHIC, SPACING_MARK, UNSUPPORTED, ZERO,
};

pub const SIZE: f64 = 11.0;
pub const LINE: f64 = 15.0;
const NARROW: f64 = 0.62;
const UNKNOWN: f64 = 1.0;
const EMOJI: f64 = 1.37;

/// East Asian Wide and Fullwidth blocks, coarsely.
const WIDE: &[(u32, u32)] = &[
    (0x1100, 0x115f),
    (0x2e80, 0x303e),
    (0x3041, 0x33ff),
    (0x3400, 0x4dbf),
    (0x4e00, 0x9fff),
    (0xa000, 0xa4cf),
    (0xac00, 0xd7a3),
    (0xf900, 0xfaff),
    (0xfe30, 0xfe4f),
    (0xff00, 0xff60),
    (0xffe0, 0xffe6),
    (0x20000, 0x3fffd),
];

/// How wide text is. The solver asks only these two questions, so a page can answer them from the browser's own
/// measuring (batched, cached by face and text) and the CLI from `Monospace`.
pub trait Measure {
    /// The width of `text` in px, not rounded. Never narrower than the face draws it.
    fn width(&self, text: &str) -> f64;
    /// The characters of `text` whose width is a guess, or that the solver cannot place (right to left, Indic, Thai),
    /// each once, in the order they occur.
    fn unmeasured(&self, text: &str) -> Vec<String>;
    /// Whether a line may break before and after this character: the wide scripts, which have no spaces.
    fn breaks_around(&self, grapheme: &str) -> bool {
        class_of(grapheme) == Class::Wide
    }
}

/// The CLI's bound on a monospace face of up to 0.62 em advance.
#[derive(Clone, Copy, Debug, Default)]
pub struct Monospace;

fn within(ranges: &[(u32, u32)], cp: u32) -> bool {
    ranges
        .binary_search_by(|&(lo, hi)| {
            if cp < lo {
                std::cmp::Ordering::Greater
            } else if cp > hi {
                std::cmp::Ordering::Less
            } else {
                std::cmp::Ordering::Equal
            }
        })
        .is_ok()
}

fn cp(c: char) -> u32 {
    c as u32
}

/// Whether `c` stays in the grapheme before it: a mark, a joiner, an emoji modifier or a tag.
fn extends(c: char) -> bool {
    let n = cp(c);
    within(ZERO, n) && (n == 0x200c || n == 0x200d || !is_format_only(n))
        || within(SPACING_MARK, n)
        || (0x1f3fb..=0x1f3ff).contains(&n)
}

/// Format characters other than the joiners are breaks, as the segmenter treats controls.
fn is_format_only(n: u32) -> bool {
    matches!(n, 0xad | 0x600..=0x605 | 0x61c | 0x6dd | 0x70f | 0x890 | 0x891 | 0x8e2 | 0x180e | 0x200b | 0x200e | 0x200f | 0x202a..=0x202e | 0x2060..=0x206f | 0xfeff | 0xfff9..=0xfffb)
}

/// Whether nothing may follow `c` in its cluster: a control, a line or paragraph separator, or a format character that
/// is neither a joiner nor one that takes what follows (GB4).
fn ends_cluster(c: char) -> bool {
    let n = cp(c);
    n < 0x20 || (0x7f..=0x9f).contains(&n) || n == 0x2028 || n == 0x2029 || is_format_only(n) && !is_prepend(n)
}

/// The format characters that join to the character after them (GB9b).
fn is_prepend(n: u32) -> bool {
    matches!(n, 0x600..=0x605 | 0x6dd | 0x70f | 0x890 | 0x891 | 0x8e2)
}

/// A string's grapheme clusters, by the rules that matter here: marks, joiners and modifiers stay with their base,
/// a joiner joins a pictograph to the one before it, flags pair, and CR LF is one.
pub fn graphemes(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut open = false; // the cluster so far is a pictograph and marks (GB11's ExtPict Extend*)
    let mut joinable = false; // the last character is a joiner that followed one
    let mut flags = 0; // regional indicators in the cluster
    let mut last = None::<char>;
    for (i, c) in text.char_indices() {
        if let Some(prev) = last {
            let n = cp(c);
            let keeps = (prev == '\r' && c == '\n')
                || (extends(c) && !ends_cluster(prev))
                || (joinable && within(PICTOGRAPHIC, n))
                || ((0x1f1e6..=0x1f1ff).contains(&n) && flags == 1 && (0x1f1e6..=0x1f1ff).contains(&cp(prev)));
            if !keeps {
                out.push(&text[start..i]);
                start = i;
                open = false;
                flags = 0;
            }
        }
        if within(PICTOGRAPHIC, cp(c)) {
            open = true;
            joinable = false;
        } else if c == '\u{200d}' {
            joinable = open;
            open = false;
        } else {
            joinable = false;
            open = open && extends(c);
        }
        if (0x1f1e6..=0x1f1ff).contains(&cp(c)) {
            flags += 1;
        }
        last = Some(c);
    }
    if start < text.len() {
        out.push(&text[start..]);
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    Emoji,
    Wide,
    Zero,
    Narrow,
}

/// What one grapheme is, by its code points.
pub fn class_of(g: &str) -> Class {
    if g.chars().any(|c| within(EMOJI_PRESENTATION, cp(c))) || g.contains('\u{fe0f}') {
        return Class::Emoji;
    }
    if g.chars().next().is_some_and(|c| within(WIDE, cp(c))) {
        return Class::Wide;
    }
    if !g.is_empty() && g.chars().all(|c| within(ZERO, cp(c))) {
        return Class::Zero;
    }
    Class::Narrow
}

/// Whether the base of a grapheme is in the covered ranges, the base being the first code point of its decomposition:
/// there is no NFD table here, so the few characters whose decomposition starts on the other side are listed.
fn covered(base: u32) -> bool {
    if within(NFD_INTO_COVERED, base) {
        true
    } else if within(NFD_OUT_OF_COVERED, base) {
        false
    } else {
        within(COVERED, base)
    }
}

/// One grapheme's advance in em, and whether it is a guess.
fn advance(g: &str) -> (f64, bool) {
    match class_of(g) {
        Class::Zero => (0.0, false),
        Class::Emoji => (EMOJI, true),
        // A grapheme of several code points counts its base.
        kind => {
            let base = g.chars().next().map_or(0, cp);
            if kind == Class::Narrow && covered(base) {
                (NARROW, false)
            } else {
                (UNKNOWN, true)
            }
        }
    }
}

impl Measure for Monospace {
    fn width(&self, text: &str) -> f64 {
        // Most strings need no segmenting.
        if text.bytes().all(|b| (b' '..=b'~').contains(&b)) {
            return text.len() as f64 * NARROW * SIZE;
        }
        let mut em = 0.0;
        for g in graphemes(text) {
            em += advance(g).0;
        }
        em * SIZE
    }

    fn unmeasured(&self, text: &str) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for g in graphemes(text) {
            let odd = g.chars().any(|c| within(UNSUPPORTED, cp(c))) || advance(g).1;
            if odd && !out.iter().any(|s| s == g) {
                out.push(g.to_string());
            }
        }
        out
    }
}

/// The width in whole px, rounded up.
pub fn text_width(m: &dyn Measure, text: &str) -> f64 {
    (m.width(text) - 1e-6).ceil().max(0.0)
}

fn fits(m: &dyn Measure, text: &str, room: f64) -> bool {
    m.width(text) <= room + 1e-6
}

/// JavaScript's `trimEnd`: White_Space less U+0085, which ECMAScript does not count, and U+FEFF, which it does.
fn trim_end(s: &str) -> &str {
    s.trim_end_matches(|c: char| (c.is_whitespace() && c != '\u{85}') || c == '\u{feff}')
}

/// Greedy wrap: break after a space, after a hyphen that follows a letter or digit, and around a wide character; a
/// token wider than the box breaks anywhere.
pub fn wrap(m: &dyn Measure, text: &str, room: f64) -> Vec<String> {
    let mut tokens: Vec<String> = Vec::new();
    let mut token = String::new();
    for g in graphemes(text) {
        if m.breaks_around(g) {
            if !token.is_empty() {
                tokens.push(std::mem::take(&mut token));
            }
            tokens.push(g.to_string());
            continue;
        }
        token.push_str(g);
        let after_word = token
            .strip_suffix('-')
            .and_then(|before| before.chars().next_back())
            .is_some_and(|c| c.is_alphabetic() || c.is_numeric());
        if g == " " || (g == "-" && after_word) {
            tokens.push(std::mem::take(&mut token));
        }
    }
    if !token.is_empty() {
        tokens.push(token);
    }
    let mut lines = Vec::new();
    let mut line = String::new();
    for t in &tokens {
        if fits(m, trim_end(&format!("{line}{t}")), room) {
            line.push_str(t);
            continue;
        }
        if !line.is_empty() {
            lines.push(trim_end(&line).to_string());
            line.clear();
        }
        if fits(m, trim_end(t), room) {
            line = t.clone();
            continue;
        }
        for g in graphemes(t) {
            if !line.is_empty() && !fits(m, trim_end(&format!("{line}{g}")), room) {
                lines.push(trim_end(&line).to_string());
                line.clear();
            }
            line.push_str(g);
        }
    }
    if !line.is_empty() {
        lines.push(trim_end(&line).to_string());
    }
    lines
}

/// The text a single line shows: whole, or cut with an ellipsis; and whether it was cut.
pub fn truncate(m: &dyn Measure, text: &str, room: f64) -> (String, bool) {
    if fits(m, text, room) {
        return (text.to_string(), false);
    }
    let ellipsis = m.width("…");
    let mut out = String::new();
    for g in graphemes(text) {
        if m.width(&format!("{out}{g}")) + ellipsis > room + 1e-6 {
            break;
        }
        out.push_str(g);
    }
    (format!("{out}…"), true)
}

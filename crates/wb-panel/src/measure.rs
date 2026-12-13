//! Text width and line breaks. The caller supplies widths through `Measure`; `Monospace` is the CLI's bound: one
//! monospace size, 11 px with 15 px lines, an advance of 0.62 em for Latin, Greek, Cyrillic and common
//! punctuation, 1 em for wide and unknown characters, 1.5 em for emoji and pictographs, 2 em for the glyphs
//! the face has no shape for, and a cell for the marks a font does not compose into a base — so a measured
//! face is never wider than the solver says. The numbers above the nominal advance come from what real
//! browsers draw (scripts/host-conformance/text, measured 2026-12-12); the safe error is over-estimating:
//! the bound may claim more room than a face takes, never less.

use crate::tables::{
    COVERED, EMOJI_PRESENTATION, NFD_INTO_COVERED, NFD_OUT_OF_COVERED, PICTOGRAPHIC, SPACING_MARK, UNSUPPORTED, ZERO,
};

pub const SIZE: f64 = 11.0;
pub const LINE: f64 = 15.0;
const NARROW: f64 = 0.62;
const UNKNOWN: f64 = 1.0;
/// WebKit draws a color emoji 16 px at 11 px (1.455 em, measured 2026-12-12); a half-cell of margin.
const EMOJI: f64 = 1.5;
/// The glyph a browser draws from a fallback face when the monospace face has no shape for it: measured
/// up to 1.72 em (the Roman numeral forms in Brave). Two cells cover every measurement with room.
const FALLBACK_EM: f64 = 2.0;
/// A mark a font does not compose onto a base, drawn as a glyph of its own: measured 0.16 to 0.8 em.
const MARK: f64 = 1.0;

/// Code points the monospace faces in the page's stack have no shape for, so a browser draws them from a
/// fallback face at whatever width that face picks (measured 2026-12-12, `scripts/host-conformance/text`):
/// the Latin digraphs and a few Extended letters, Ͷ Ỻ ẞ, some Cyrillic, the tail of the currency block,
/// ℃ ⅏ the Roman numeral forms, ∰, and the two symbol blocks whose stragglers Chromium draws wide. Ranges,
/// not characters: each is the block the glyph sits in, rounded to a natural edge; the isolated ones are
/// single-code-point ranges because the glyph is isolated.
const FALLBACK_GLYPHS: &[(u32, u32)] = &[
    (0x01c4, 0x01cc),
    (0x01f1, 0x01f3),
    (0x0243, 0x024e),
    (0x0376, 0x0377),
    (0x049c, 0x049c),
    (0x04b6, 0x04b8),
    (0x04fc, 0x04fe),
    (0x1e9e, 0x1e9e),
    (0x1efa, 0x1eff),
    (0x20b6, 0x20bf),
    (0x2103, 0x2103),
    (0x214f, 0x214f),
    (0x2150, 0x218f),
    (0x2230, 0x2230),
    (0x2300, 0x23ff),
    (0x2600, 0x26ff),
];

/// The combining enclosing marks (circle, dot square, keycap, centralization square): a font composes none
/// of them into a base, so a browser draws each as a glyph of its own.
const ENCLOSED: &[(u32, u32)] = &[(0x20dd, 0x20e4)];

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

/// The CLI's bound on a monospace face of up to 0.62 em advance. The 0.62 is thin against WebKit's SF Mono,
/// which draws ASCII at 0.618 em (ratio 0.997, measured 2026-12-12): do not lower it without re-running
/// `scripts/host-conformance/text`.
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

/// A Fitzpatrick skin-tone modifier.
fn skin_tone(n: u32) -> bool {
    (0x1f3fb..=0x1f3ff).contains(&n)
}

/// Whether `c` stays in the grapheme before it: a mark, a joiner, an emoji modifier or a tag.
fn extends(c: char) -> bool {
    let n = cp(c);
    within(ZERO, n) && (n == 0x200c || n == 0x200d || !is_format_only(n)) || within(SPACING_MARK, n) || skin_tone(n)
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
    // A pictograph draws at the emoji advance even when it presents as text (WebKit draws 🌤 16 px at
    // 11 px, measured), so the whole Extended_Pictographic class takes the emoji width.
    if g.chars()
        .any(|c| within(EMOJI_PRESENTATION, cp(c)) || within(PICTOGRAPHIC, cp(c)))
        || g.contains('\u{fe0f}')
    {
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
    let base = g.chars().next().map_or(0, cp);
    let (mut em, mut guess) = match class_of(g) {
        Class::Zero => (0.0, false),
        Class::Emoji => (EMOJI, true),
        // A grapheme of several code points counts its base.
        Class::Wide => (UNKNOWN, true),
        Class::Narrow if within(FALLBACK_GLYPHS, base) => (FALLBACK_EM, true),
        Class::Narrow if covered(base) => (NARROW, false),
        Class::Narrow => (UNKNOWN, true),
    };
    let loose = loose_em(g);
    if loose > 0.0 {
        em += loose;
        guess = true;
    }
    (em, guess)
}

/// The width of the parts of a cluster a font does not compose into its base, drawn as glyphs of their own:
/// marks beyond the first (and every enclosing mark, which compose into nothing), and skin-tone modifiers
/// standing on no pictograph. Measured 2026-12-12: stacked marks add 0.16 to 0.8 em each, a lone modifier
/// draws 14 to 16 px; the bound takes a whole cell, or a whole emoji, for each — over-estimating is safe.
fn loose_em(g: &str) -> f64 {
    let mut em = 0.0;
    let mut marks = 0;
    let mut prev = g.chars().next();
    for c in g.chars().skip(1) {
        let n = cp(c);
        if skin_tone(n) {
            // A modifier rides on a pictograph (👍🏽 is one glyph); on its own it draws one.
            if !prev.is_some_and(|p| within(PICTOGRAPHIC, cp(p))) {
                em += EMOJI;
            }
        } else if within(ZERO, n) && !is_format_only(n) && n != 0x200c && n != 0x200d {
            // A font composes at most one mark onto a base; the rest draw, as the enclosing marks do.
            if marks > 0 || within(ENCLOSED, n) {
                em += MARK;
            }
            marks += 1;
        }
        prev = Some(c);
    }
    em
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

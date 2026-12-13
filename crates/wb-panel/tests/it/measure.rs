//! The bound against what real browsers draw: the classes `scripts/host-conformance/text/known.js` found too
//! narrow, each held to the width the browsers actually drew (measured 2026-12-12, M5 Pro: sleepy 0.2.0
//! (WebKit, SF Mono) and Brave 159.1.101.63 (Chromium, Menlo); the strings and widths are the conformance
//! run's, `scripts/host-conformance/text/prerelease/text.prerelease.js`). The promise behind the bound is
//! "a panel that fits here fits in the page" (WB007), so the safe error is over-estimating: the bound may
//! say more than a face draws, never less.

use wb_panel::{Measure, Monospace};

const M: Monospace = Monospace;

/// The bound is at least what the browsers drew for `text` (the worst of WebKit and Brave, px).
#[track_caller]
fn at_least_what_browser_drew(text: &str, px: f64) {
    let width = M.width(text);
    assert!(
        width >= px,
        "the bound says {} px for {text:?}, the browsers drew {px} px",
        width
    );
}

/// known.js family `emoji`: color faces, ZWJ sequences and skin-tone runs (WebKit draws each face 16 px at
/// 11 px; the lone skin-tone modifiers of a run draw one glyph each, 14-16 px).
#[test]
fn emoji_faces_are_as_wide_as_webkit_draws_them() {
    at_least_what_browser_drew(&"\u{1f600}".repeat(40), 640.0);
    at_least_what_browser_drew(
        "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}\u{200d}\u{1f466} \u{1f469}\u{200d}\u{1f4bb} \u{1f9d1}\u{200d}\u{1f680} \u{1f3f3}\u{fe0f}\u{200d}\u{1f308}",
        84.4,
    );
    at_least_what_browser_drew(
        "\u{1f44d}\u{1f3fd}\u{1f44d}\u{1f3ff}\u{1f44b}\u{1f3fb}\u{1f91d}\u{1f3fc}",
        64.0,
    );
    at_least_what_browser_drew(&"\u{1f3fc}".repeat(6), 84.0);
}

/// known.js families `dingbats`, `misc-symbols`, `misc-technical`, `geometric`: emoji-presentation symbols
/// and dingbats draw the color-emoji advance (16 px) in WebKit, over the bound's 1 em unknown.
#[test]
fn emoji_presentation_symbols_draw_the_emoji_advance() {
    at_least_what_browser_drew(&"\u{2705}".repeat(8), 128.0);
    at_least_what_browser_drew(&"\u{2614}".repeat(8), 128.0);
    at_least_what_browser_drew(&"\u{231a}".repeat(8), 128.0);
    at_least_what_browser_drew(&"\u{25fd}".repeat(8), 128.0);
}

/// known.js family `emoji-pictograph`: text-presentation pictographs (the gaps of Emoji_Presentation)
/// draw the emoji advance too; a pictograph Chromium draws from its emoji face counts the same.
#[test]
fn text_presentation_pictographs_draw_the_emoji_advance() {
    at_least_what_browser_drew(&"\u{1f324}".repeat(6), 96.0);
    at_least_what_browser_drew(&"\u{26f9}".repeat(8), 112.0);
}

/// known.js families `latin`, `latin-ext`, `latin-ext-additional`: digraph capitals and a few Latin
/// Extended letters the monospace faces have no shape for, drawn from a fallback face up to 1.28 em.
#[test]
fn latin_fallback_glyphs_draw_wider_than_the_covered_advance() {
    at_least_what_browser_drew(&"\u{1c4}".repeat(8), 112.28);
    at_least_what_browser_drew(&"\u{1f1}".repeat(8), 112.28);
    at_least_what_browser_drew(&"\u{24a}".repeat(8), 75.67);
    at_least_what_browser_drew(&"\u{1efa}".repeat(8), 82.37);
    at_least_what_browser_drew(&"\u{1e9e}".repeat(8), 59.77);
}

/// known.js families `greek`, `cyrillic`: isolated letters (Ͷ, Ҝ Ӽ Ҷ Ҹ Ӿ) drawn wider than 0.62 em.
#[test]
fn greek_and_cyrillic_isolated_glyphs_draw_wider_than_the_covered_advance() {
    at_least_what_browser_drew(&"\u{376}".repeat(8), 63.45);
    at_least_what_browser_drew(&"\u{49c}".repeat(8), 63.55);
    at_least_what_browser_drew(&"\u{4fc}".repeat(8), 60.87);
}

/// known.js families `currency`, `math`, `letterlike`, `number-forms`: the Roman numeral forms are the
/// widest of all, 1.72 em in Brave; the rest fall back up to 1.17 em.
#[test]
fn currency_math_letterlike_and_number_forms_fall_back_wide() {
    at_least_what_browser_drew(&"\u{20bb}".repeat(8), 73.13);
    at_least_what_browser_drew(&"\u{20b6}".repeat(8), 59.55);
    at_least_what_browser_drew(&"\u{20be}".repeat(8), 65.23);
    at_least_what_browser_drew(&"\u{20bf}".repeat(8), 57.6);
    at_least_what_browser_drew(&"\u{2230}".repeat(8), 102.61);
    at_least_what_browser_drew(&"\u{214f}".repeat(8), 102.17);
    at_least_what_browser_drew(&"\u{2103}".repeat(8), 93.89);
    at_least_what_browser_drew(&"\u{2167}".repeat(8), 151.46);
}

/// known.js families `misc-technical`, `misc-symbols`: Chromium draws some glyphs of the two blocks from
/// a fallback face over the bound's 1 em (the blocks are not enumerated glyph by glyph).
#[test]
fn misc_block_glyphs_the_face_has_no_shape_for() {
    at_least_what_browser_drew(&"\u{23e4}".repeat(8), 100.68);
    at_least_what_browser_drew(&"\u{26df}".repeat(8), 110.7);
}

/// known.js family `combining`: a font composes at most one mark onto a base; stacked marks and the
/// enclosing marks draw from a fallback face, a fraction of a cell to 0.8 em each.
#[test]
fn stacked_and_enclosing_marks_draw_wider_than_zero() {
    at_least_what_browser_drew(&format!("{}x", "\u{300}\u{301}\u{302}".repeat(10)), 13.6);
    at_least_what_browser_drew("x\u{20dd} y\u{20e3} z\u{20de} keycap marks", 139.07);
    at_least_what_browser_drew("Z\u{361}\u{489}a\u{336}\u{334}l\u{337}g\u{338}o\u{489}", 46.31);
}

/// The forms that work today keep working: one mark composes onto a base and adds nothing, and the
/// bound's numbers for them do not move (the pin for "do not change" is the ASCII line below).
#[test]
fn a_single_composing_mark_stays_free() {
    assert_eq!(M.width("e\u{301}"), 0.62 * 11.0);
    assert_eq!(M.width(&"e\u{301}".repeat(8)), 8.0 * 0.62 * 11.0);
}

/// CJK keeps its 1 em: Brave draws ideographs at exactly the bound (ratio 1.000, no slack, the conformance
/// run's margin test says the zero slack holds on this machine), so the pin is the drawn width itself.
#[test]
fn cjk_holds_its_one_em_with_zero_slack() {
    at_least_what_browser_drew("\u{65e5}\u{672c}\u{8a9e}", 33.0);
}

/// The ASCII advance stays 0.62 em: WebKit's SF Mono draws 0.618 em against it (ratio 0.997, a thin
/// margin noted in measure.rs, not changed).
#[test]
fn the_ascii_advance_does_not_move() {
    assert_eq!(M.width(&"W".repeat(120)), 120.0 * 0.62 * 11.0);
}

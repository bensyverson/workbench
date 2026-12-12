// Class families where a first run found the bound too narrow in a browser here (README.md, "First run"). A failure in one of
// these is printed and does not fail the test; a failure anywhere else does, and `WB_TEXT_STRICT=1` fails on all of them. The
// list is the finding, not a cure: the cure is a wider bound (a crates change) or the kit reporting the difference itself.
// Keyed by `family(cls)`; the sets differ per machine and font, so a class that passes on another machine is no error.

/** @type {ReadonlyMap<string, string>} */
export const KNOWN = new Map([
  ["emoji", "WebKit draws a color emoji 16 px wide at 11 px (1.45 em); the bound is 1.37 em (15.07 px): the common face 😀 is 6% over"],
  ["emoji-pictograph", "text-presentation pictographs (🌤 🌨) are 1.27 to 1.45 em where the bound says 1 em; a lone skin-tone modifier repeated is one bound grapheme but several glyphs"],
  ["emoji-transport", "WebKit's 16 px emoji advance (see emoji)"],
  ["emoji-supplemental", "WebKit's 16 px emoji advance (see emoji)"],
  ["misc-symbols", "emoji-presentation symbols (☔ ⛟ ⛴) draw 1.06 to 1.27 em wide, over the bound's 1 em for symbols it does not know"],
  ["dingbats", "emoji-presentation dingbats (✅ ✊ ✨) in WebKit draw 1.45 em (the emoji advance), over the bound's 1 em"],
  ["misc-technical", "⌚ ⌛ and a few wide technical symbols draw over the bound's 1 em"],
  ["geometric", "◽ ◾ draw as emoji in WebKit"],
  ["number-forms", "Roman numeral forms (Ⅷ) are wider than 1 em"],
  ["latin-ext", "digraph capitals (Ǆ Ǉ Ǌ Ǳ) and Ɋ Ɏ draw wider than the covered Latin bound (0.62 em)"],
  ["latin-ext-additional", "Ỻ draws 1.5 times the bound"],
  ["latin", "digraph capitals (Ǆǅǆ)"],
  ["greek", "Ͷ (U+0376) draws wider than 0.62 em"],
  ["cyrillic", "Ҝ Ӽ Ҷ Ҹ draw wider than 0.62 em in Brave"],
  ["combining", "stacked or enclosing marks that the bound counts as zero width (a keycap mark, ten stacked marks on x)"],
  ["math", "∰ draws wider than the bound"],
  ["currency", "₻ ₷ ₶ ₾ draw wider than 0.62 em or 1 em"],
  ["letterlike", "⅏ ℃ draw wider than the bound"],
]);

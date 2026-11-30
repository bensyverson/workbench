# Preview spike: text can be measured and a picture drawn with no browser

*2026-11-30, session 25, agent s25-spike. A spike inside the layout draft (task iAhxxo) of [the stage 5 plan](2026-11-30-stage-5-environment-plan.md). Tools: [scripts/preview-spike](../scripts/preview-spike/README.md). Spike code; nothing in `kit/` changed.*

## Answers

1. **Yes, with conditions.** For a named face, a width table computed in Node matched headless WebKit to within 0.04 px on the table and diagnostics strings. The conditions: kerning and ligatures off, not `system-ui` with a scaled table, and a script the table covers. Outside the table the estimate is a guess, and the guess should err wide.
2. **Yes.** A palette PNG encoder and a bitmap-font drawer took about 170 lines with no imports. The picture was legible, and its wraps and truncation matched a WebKit screenshot of the same boxes.

## What was measured, and where

One engine on one machine: headless WebKit through `sleepy` on macOS (Darwin 27.2.0, a 1x display), Node 26.13.1. **Not measured:** Chromium, Firefox, iOS, Linux, Windows, page zoom, a minimum font size or user font settings.

The platform ruling (Ben, 2026-11-30, relayed during the spike): the core works on any platform; `sleepy` and the like are optional enhancements. So `sleepy` is used here to measure error, and could be an optional preview level. Nothing in the recommended path needs it.

## 1. Measuring text

86 strings in eight groups (`corpus.js`); sizes 10.5, 11, 12 and 15 px, weights 400 and 700. All figures: `node scripts/preview-spike/measure.js all --detail`.

### Table and diagnostics strings (376 cases per face)

| face | one advance for all | table measured at 1000 px, scaled | table measured at that size |
|---|---|---|---|
| Menlo, Courier New, `ui-monospace` | max 0.04 px | max 0.02 px | max 0.04 px |
| Arial, Helvetica | max 185 px | max 0.02 px | max 0.02 px |
| `system-ui` | max 301 px | **max 84 px (32.5%), too narrow in 97.6%** | max 0.02 px |

- Advances in em: Menlo 0.60205, Courier New 0.6001, `ui-monospace` 0.61816. These three do not share one.
- `system-ui` changes its advances with size (`n` is 0.589 em at 11 px and 0.527 em at 1000 px), so it needs a table per size and weight.
- Kerning and ligatures, left on, moved proportional strings by up to 3.1 px (Arial) and 4.4 px (`system-ui`), and monospace strings not at all. The sums above are against WebKit with both off.
- Calibration: the measured units for Arial `a`, space and `M` (1139, 569, 1706 of 2048) equal the values `measure.js` records as Arial's `hmtx`. Those three constants were typed from memory, not read from the font file.
- Size of a shipped table (`measure.js table`): Arial regular and bold, ASCII 1,018 bytes of JSON; Latin, Greek, Cyrillic and punctuation (453 characters) 5,208 bytes.

### Single-line boxes that truncate

47 strings, 7 box widths, 11 and 12 px (658 cases per face; `measure.js truncate`). "Wrong" means Node and WebKit disagree on whether the text is clipped.

- A table (and, for monospace, one advance): **0 wrong** for Menlo, `ui-monospace`, Courier New, Arial, Helvetica.
- `system-ui` with a scaled table: 19 wrong, all "fits" when it was clipped; with a per-size table, 0.
- Text that Node cut and ended with `…` was never wider than its box in WebKit (0 of 109 to 125 per face).

### Wrapped text (the diagnostics case)

18 messages at 8 widths, table measured at size (`measure.js wrap`).

| face | same line count | same break positions | Latin messages with other breaks |
|---|---|---|---|
| Menlo 11 px | 143 of 144 | 139 | 0 of 88 |
| Arial 12 px | 144 of 144 | 140 | 0 of 88 |
| `system-ui` 12 px | 144 of 144 | 133 | 0 of 88 |

All the differences are in Japanese and Korean text. Two causes are visible: Hangul is 0.865 em where the estimate says 1, and Japanese breaks differ near kana that browsers keep off the start of a line (inferred from the printed examples, not isolated). Node never counted too few lines. No line Node produced was more than 0.5 px wider than its box when WebKit drew it unwrapped.

### Non-ASCII, and what happens to it

Measured in Menlo and Arial at 11 and 100 px:

| characters | WebKit | the spike's estimator | effect |
|---|---|---|---|
| Han, kana, fullwidth forms | 1 em, from a fallback face, **not two monospace cells** (1.2 em) | 1 em | exact |
| Hangul | 0.865 em | 1 em | over |
| Halfwidth katakana | 0.5 em | not in a table, so 1 em | over |
| Emoji, joined sequences and flags included | 1.364 em at 11 px, 1 em at 100 px | 1.37 em per grapheme | near; still too narrow in 67.9% of `ui-monospace` and `system-ui` emoji strings |
| Combining marks, zero-width space | 0 | 0 | exact |
| Accented Latin | the base letter's width | the NFD base from the table | not isolated |
| Symbols the table lacks (arrows `⇒`, box drawing, `✓`, `⚠`) | differs by face: 0.602 em in Menlo's own glyphs, 0.7 to 1 em in Arial's | 1 em | over, by up to 90 px on a symbol string |
| Hebrew, Arabic, Devanagari, Thai | shaped, partly right to left | guessed | errors in the "other" group to 124 px (206%); not supported |

- Counting a wide character as two cells (the terminal rule) is wrong in a browser: up to 39 px (36%) on the wide strings.
- A tab is in the "other" group and the estimator does not expand it. Replace tabs with spaces before measuring.
- Grapheme splitting uses `Intl.Segmenter`, present in Node and in WebKit (checked). The wide-character ranges in `estimate.js` are coarse and typed by hand; real code should take them from `EastAsianWidth.txt`.
- Right-to-left text would be truncated at the wrong end, and the picture draws it unshaped in logical order.

## 2. The picture

`node scripts/preview-spike/picture.js panels --font <6x13.bdf> --out <dir> --web` draws a data table panel (after `examples/survey`'s tally) and a diagnostics list, with planted faults, and writes a text report beside each.

- **Legible.** Reading test on random look-alike characters (`0O`, `1lI|`, punctuation), seed 11 at 1x: **231 of 240** right; seed 22 at 2x: **236 of 240** (`picture.js reading` and `score`). 7 of the 13 misreads were between `0` and `O`. One reader (Sonnet 5.5, who had already seen the panels), one run each; no Haiku. 1x is a quarter of the pixels of 2x and nearly as readable.
- **Agrees with the page.** The WebKit screenshot of the same absolute boxes shows the same wraps and the same cut in `dry wash, lower …`. Compared by eye.
- **Faults show.** Overflow, clipped text and a zero-width box were each outlined and numbered to match the text report. It also showed one overflow I had not planted: the third diagnostic runs past its panel.
- **Draw problems only.** Outlining every box with its name was cluttered: labels collided and dashed lines crossed text. Outlines must sit outside the box, and the canvas must cover every box, or the fault is hidden.
- **Missing glyphs** are drawn as hollow boxes of one or two cells, so CJK shows its length and not its content. The text report keeps the real characters.
- **Not tried:** a proportional page face. Glyphs here sit at Menlo's 6.6 px pitch, wider than the font's 6 px cell; with Arial widths, narrow letters would overlap.

### Cost

| part | size |
|---|---|
| `png.js` (encoder) | 77 lines, 2.9 KB |
| `draw.js` (BDF reader, rects, text) | 94 lines, 4.8 KB |
| font data, ASCII | 1.9 KB as base64 with a code point index |
| font data, 1,200 glyphs (Latin, Greek, Cyrillic, punctuation, arrows, math, box drawing) | 24 KB |
| font data, all 4,121 glyphs | 82 KB |

Line and byte counts: `wc -lc scripts/preview-spike/*.js`. Data and PNG sizes: `picture.js sizes`.

**No `node:zlib`.** Two ways, both checked by reading the pixels back with `node:zlib` in the tool:

- Stored (uncompressed) blocks, synchronous, about 15 lines: 67 and 84 KB for the two panels at 1x, 266 and 334 KB at 2x.
- `CompressionStream("deflate")`, a global in Node and in WebKit: 2.4 and 3.1 KB at 1x, 4.0 and 4.9 KB at 2x. The cost is that encoding becomes `async`.

**Font and license.** X11 misc-fixed 6x13, from [Markus Kuhn's Unicode package](https://www.cl.cam.ac.uk/~mgk25/download/ucs-fonts.tar.gz); the file's `COPYRIGHT` property reads "Public domain font. Share and enjoy." Spleen 6x12 (BSD 2-Clause, 548 glyphs) was the other candidate: it needs a notice, and it drew `…` as a missing glyph. CJK glyphs would need another font (the same author lists an Asian package; not fetched or checked). The font is not committed; adding the data to `kit/` is a dependency-like step to approve.

## Recommendation

1. **The solver does all text measurement, and the page obeys it.** Wrapping and truncation happen in `kit/` code that runs in both places. The page gives every box the solver's size, draws each wrapped line as its own unwrapped element with `overflow: hidden`, and sets `font-kerning: none` and `font-variant-ligatures: none`. No box takes its size from the browser's text. Then boxes agree by construction, on any platform, and a wrong width can only clip or leave room inside one box. This is a stronger form of the plan's "the page draws the same boxes with CSS": letting CSS flex size boxes from content would let a font difference move other boxes.
2. **Set layout text in a monospace stack, with one nominal advance of 0.62 em** for Latin, Greek and Cyrillic, 1 em for wide and unknown characters, 1.37 em for emoji. Every monospace advance measured is under 0.62, so by arithmetic (not a run) such text is never wider than estimated, and at most 3.3% narrower. It needs no table and does not depend on which face a platform has, as long as that face is no wider than 0.62 em. A fallback symbol narrower or wider than a cell stays a small risk, which is what `overflow: hidden` is for.
3. **Truncate by default; wrap only where a node asks** (the diagnostics message).
4. **Ship the text report first, then the picture**: `CompressionStream`, misc-fixed, problems outlined only, 1x by default.
5. **`sleepy shot` as an optional higher level** where present, never required.

**For Ben, a question of taste:** point 2 changes the look. The page sets its text in Arial today (`--mono` in `host.css` names Arial). The alternative is a shipped Arial table (1 to 5 KB): exact on this machine, but a platform without Arial or a metric-compatible face would clip differently from the preview, and the picture's bitmap glyphs would need squeezing. `system-ui` is the one to rule out.

**Passed over:** the browser measuring its own text and feeding the solver (the page would be exact and Node's preview would differ from it); a preview that needs a browser engine (against the platform ruling); embedding a web font in the page to pin the face everywhere (not measured; worth a look if a proportional face is wanted).

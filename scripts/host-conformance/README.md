# scripts/host-conformance: the browser hosts against the core's contract

The shared driver of the host-conformance suite (parent leaf `tPzlDR`, survey [2026-12-12-host-conformance-survey.md](../../project/2026-12-12-host-conformance-survey.md)). It loads one self-contained page in real WebKit (`sleepy`) or a real Chromium-family browser (Brave here, which counts as Chrome) and hands back what the page computed and what it logged. Each capability (text, GPU on Chrome, audio, hit testing, boot and wasm) keeps its own page, its headless side and its prerelease file in `scripts/host-conformance/<capability>/` and imports this folder. A check earns its place only if it helps an agent debug a runtime environment or confirm correctness.

## The convention: the page writes `#result` and marks it done

The page does all its work at load. When it has an answer it puts one string in `#result` and sets `data-done` on it; the driver reads that, so a slow page is never read half-written. `pageHtml` writes the plumbing:

```js
import { pageHtml } from "./page.js";
import { forEachEngine } from "./testing.js";

await forEachEngine("two and two", async (t, engine) => {
  const got = await engine.run({ html: pageHtml({ modules: ["abi.js"], script: "done(JSON.stringify(2 + 2));" }) });
  assert.equal(got.text, "4");
});
```

- `script` is the body of an async function: `await` works, `done(text)` ends the page. A throw, an unhandled rejection or an uncaught error is logged with `console.error` and ends the run at once with `failed: true` (and the error as `text`), so a broken page is a fast failure, not a timeout.
- `modules` names files under `web/`, joined as plain script (one-line `import ... from "...";` dropped, `export ` stripped, as `wb bundle` and `scripts/gpu-parity/lib.js` do). `plain` throws on a form it cannot flatten (multi-line import, `export {}`, `export default`) rather than ship a page that fails at load.
- Put structured answers in JSON; numbers cross as text. A floats array goes as base64 (see `gpu-parity`'s `base64`).

## The interface

- `runPage(engine, page, options) -> Promise<PageRun>` (`engines.js`): `engine` is `"sleepy"` or `"chromium"`; `page` is `{ html }` or `{ url }`; the result is `{ engine, text, failed, console }` where `console` is `{ level: "error" | "warning", text }[]` in order (logs and info are dropped).
- `options` (`RunOptions` in `types.d.ts`): `selector` (default `#result`, one compound selector), `timeoutMs` (30000), `binary` (sleepy's path, or a Chromium-family binary; else `WB_CHROME`, else Brave, Chrome, Chromium in `/Applications`), `flags` (chromium only: replaces `DEFAULT_FLAGS = ["--headless", "--disable-gpu"]`; `GPU_FLAGS = ["--headless"]` is the GPU-on set), `size` (`<w>x<h>`).
- `forEachEngine(name, fn, { engines, run })` (`testing.js`, top-level `await`): probes each engine once, registers `name [engine]` per engine, and skips with `host conformance on <engine> skipped: <what is missing>` where the binary is absent or will not start. `fn(t, engine)` gets `engine.run(page, options)` with `run` baked in. An absent browser skips, never fails. `probeEngine` and `skipFor` are the pieces.
- `page.js`: `pageHtml({ script, modules, id })`, `webModule(name)`, `plain(text)`. `types.d.ts`: every shared type; import them, never a twin.
- Differences between the engines the driver does not hide: `sleepy` loads the page twice (`query` for the result, `console` for the log), so a page must be repeatable; the Chromium engine loads it once. Console text can differ in wording between them.
- Prerelease files go in `scripts/host-conformance/<capability>/prerelease/*.prerelease.js`; the prerelease runner finds them with no registration. The driver's own check is `prerelease/engines.prerelease.js`; its fast tests (fakes for the process, the DevTools socket and sleepy) run in `npm test`.

What `chromium.js` reuses from `scripts/canvas-limit/chrome.mjs`: the launch (`--remote-debugging-port` plus a fresh `--user-data-dir`), finding the page target at `/json`, node's own `fetch` and `WebSocket`, and polling `Runtime.evaluate`. What it adds: console capture (`Runtime.consoleAPICalled`, `Runtime.exceptionThrown`, `Log.entryAdded`), the `data-done` flag, flags as a parameter, a port the browser picks itself (`--remote-debugging-port=0`, read from the `DevToolsActivePort` file in the profile, so parallel runs cannot meet on one port), a retry of a launch that dies, and cleanup (the process is killed and the profile removed in `finally`).

## WebGL2 in headless Brave: hardware, with float readback, unless `--disable-gpu`

Measured 2026-12-12, M5 Pro, Brave 159.1.101.63, with `chromium.js` loading a page that makes a `webgl2` context, reads `WEBGL_debug_renderer_info`, asks for `EXT_color_buffer_float`, renders into an `RGBA32F` texture (`clearColor(0.123456789, 1.5, -2.25, 1)`) and `readPixels` as `FLOAT`:

| Flags | Result |
|---|---|
| `--headless --disable-gpu` (the canvas-limit probe's, and `DEFAULT_FLAGS`) | **no WebGL2 context at all** (`getContext("webgl2")` is null) |
| `--headless`, `--headless=new`, either with `--use-angle=metal`, or `--use-angle=metal --use-gl=angle` | `ANGLE (Apple, ANGLE Metal Renderer: Apple M5 Pro)`, vendor `Google Inc. (Apple)`, `EXT_color_buffer_float` present, the float framebuffer complete, and the pixel read back `[0.12345679104328156, 1.5, -2.25, 1]` (exact f32 round trip) |

So the GPU leaf passes `flags: GPU_FLAGS` (just `--headless`, no `--disable-gpu`); that is Apple's GPU through Metal, the same silicon `sleepy` uses, not a software rasterizer. Not measured: another machine (Ben's M1 Air) or a machine without a GPU, where the same flags may fall back to SwiftShader or no context; a GPU test must still check `renderer` and `EXT_color_buffer_float` and skip with the reason where they are missing, as `gpu-parity`'s `probe` does. Command (scratch script, sandbox off):

```
perl scripts/guide-trial/with-timeout.pl 200 node <script that calls runChromium({ html }, { flags: ["--headless"] })>
```

## text/: is a string ever wider in the browser than `wb run --layouts` says?

`wb run --layouts` solves text with `wb_panel::Monospace` and promises "a panel that fits here fits in the page" (finding code WB007). The page measures with the browser's canvas through the real `web/measure.js`. `text/` holds the promise to a test: for each string of a corpus (4,033 strings: ASCII pangrams, runs of the widest and narrowest glyphs, every printable ASCII character, Latin-1 and Latin Extended, Greek, Cyrillic, combining marks, CJK, kana, Hangul, fullwidth, emoji and ZWJ, flag and skin-tone sequences, box drawing, arrows, math, currency, dingbats, and the scripts the bound calls unmeasured) the browser's width must be at most the bound's. One-sided, as the `Measure` trait documents ("never narrower than the face draws it").

- **The bound's widths come from `wb`, not copied constants:** `bound.js` writes a Bench file with one `preview` sample per string and a panel whose one text box is `fit`, runs `wb preview --size 4000x4000 --json`, and reads each box's width (the solver's width, rounded up to whole px: a string at most 1 px over its true bound can pass). `wb` is `WB_BIN`, else `target/release/wb` or `target/debug/wb` here or in the main checkout; with none the test skips with the build command. No crates change was needed.
- **The page asks the way the core does:** `page.js` builds one `MEASURE` request (face from `PANEL_FACE` in `crates/wb-ui/src/measure.rs`, read, not copied; size held to `wb_panel::SIZE`), gives it to `createMeasure` over a real 2D canvas and reads the Float32 answer. It also records which family the stack resolved to (the first one whose width differs from both sentinel faces') and the advances of M, W, i, l, 0, 日 and 😀.
- **A failure** names the string, its class and code points, the browser, the resolved family, both widths and the excess (`describe`).
- **Printed always:** per class, the number of strings, how many failed, the worst and median slack (bound minus browser, px) and the largest browser/bound ratio, per browser.
- **`known.js`:** the class families the first run found too narrow here. Their failures are printed (`known: N <class> ...`) and do not fail the test, so the prerelease suite stays green and any new class that fails still fails it. `WB_TEXT_STRICT=1` fails on them too (the whole finding, red). Remove a family when the bound is widened. `WB_TEXT_BOUND_SHRINK=0.9` multiplies every bound, a planted too-narrow bound to see the test go red (it changes only what the test reads).

```
perl scripts/guide-trial/with-timeout.pl 400 node --test scripts/host-conformance/text/prerelease/text.prerelease.js    # sandbox off; about 3 s
WB_TEXT_STRICT=1 ...                                                                                                     # the findings red
node --test "scripts/host-conformance/text/test/*.js"                                                                    # fast tests, no browser
```

### First run (2026-12-12, M5 Pro, sleepy 0.2.0 (WebKit), Brave 159.1.101.63, `wb` is the main checkout's `target/release/wb`)

Resolved family: WebKit `ui-monospace` (SF Mono), ASCII advance 6.80 px (0.618 em); Brave `Menlo`, 6.62 px (0.602 em). The bound's ASCII advance is 6.82 px (0.62 em).

Slack per class family, px (bound minus browser; worst string / median; "ratio" is the largest browser/bound, above 1 is too narrow). A `-each` string is one character repeated 8 or 24 times; `-text` and `-run` strings are words and runs.

| Class | n | WebKit worst / median / ratio | failed | Brave worst / median / ratio | failed |
|---|---|---|---|---|---|
| ASCII (words, each glyph) | 101 | 0.61 / 0.80 / 0.997 | 0 | 5.06 / 5.06 / 0.971 | 0 |
| ASCII widest (W M @ m w 0) | 8 | 1.01 / 3.02 / 0.997 | 0 | 6.32 / 24.29 / 0.971 | 0 |
| ASCII narrowest (i l I 1 \| . , ') | 10 | 3.02 / 3.02 / 0.996 | 0 | 24.29 / 24.29 / 0.970 | 0 |
| Latin-1 | 98 | 0.60 / 0.60 / 0.995 | 0 | 2.02 / 2.02 / 0.969 | 0 |
| Latin text (accents, digraphs) | 7 | 0.40 / 1.21 / 0.997 | 0 | -54.36 / 6.19 / 1.346 | 1 |
| Latin Extended-A/B | 336 | -20.67 / 0.60 / 1.376 | 4 | -57.28 / 2.02 / 2.041 | 15 |
| Latin Extended Additional | 256 | -27.37 / 0.60 / 1.498 | 1 | -27.37 / 2.02 / 1.498 | 2 |
| Greek | 138 | -8.45 / 0.60 / 1.154 | 1 (Ͷ) | -8.45 / 2.02 / 1.154 | 1 (Ͷ) |
| Cyrillic | 252 | 0.60 / 0.60 / 0.997 | 0 | -8.55 / 2.02 / 1.155 | 5 (Ҝ Ӽ Ҷ Ҹ ...) |
| Combining marks (on base) | 112 | 0.60 / 2.02 / 0.989 | 0 | 2.02 / 2.02 / 0.963 | 0 |
| Combining (stacked, enclosing) | 8 | -8.57 / 0.98 / 1.943 | 2 | -16.07 / 5.06 / 1.323 | 2 |
| CJK ideographs, kana, fullwidth | 376 | 0.32 / 0.51 / 0.994 | 0 | **0.00 / 0.00 / 1.000** | 0 |
| Hangul | 89 | 11.88 / 11.88 / 0.882 | 0 | 11.88 / 11.88 / 0.878 | 0 |
| Emoji (faces, objects, ZWJ, flags, modifiers) | 107 | **-37 / -5 / 1.061** | 91 | 5 / 7 / 0.937 | 0 |
| Emoji pictographs 1F300.. | 64 | -80 / -5 / 6.000 | 61 | -68 / 7 / 5.250 | 8 |
| Emoji transport, supplemental | 112 | -5 / -5 / 1.055 | 99 | 7 / 7 / 0.923 | 0 |
| Box drawing, block elements, braille | 224 | 27.8 / 33.6 / 0.684 | 0 | 27.8 / 35.0 / 0.684 | 0 |
| Arrows | 240 | 7.7 / 33.6 / 0.913 | 0 | 0.00 / 28.8 / 1.000 | 0 |
| Math operators | 256 | -14.61 / 35.0 / 1.166 | 1 (∰) | -14.61 / 35.0 / 1.166 | 1 |
| General punctuation | 71 | 0.60 / 2.02 / 0.989 | 0 | 2.02 / 2.02 / 0.963 | 0 |
| Currency, letterlike, number forms | 172 | -44.0 / 0.6 / 1.500 | 10 | -63.5 / 29.4 / 1.721 | 19 |
| Misc technical, geometric, misc symbols, dingbats | 800 | -22.7 / 35.0 / 1.258 | 70 | -24.0 / 35.0 / 1.273 | 14 |
| Hebrew, Arabic, Thai, other unmeasured scripts | 188 | 0.26 / 35.2 / 0.997 | 0 | 0.26 / 35.2 / 0.997 | 0 |

(The full per-class table, 40 rows each, is the test's own diagnostic output; the rows above merge the ones that tell the same story.)

What the first run says about the promise:

- **Holds, with room, for the text an agent writes most:** ASCII, Latin-1, Cyrillic (WebKit), Greek except Ͷ, combining marks on a base, Hangul, box drawing, arrows (WebKit), punctuation, and the unmeasured scripts (their 1 em guess is wide enough here, so a right-to-left or Thai label is not under-reported on this machine).
- **Does not hold for emoji in WebKit: the bound is too narrow for the commonest emoji.** WebKit draws a color emoji 16 px wide at 11 px (1.45 em); the bound is 1.37 em (15.07 px): 91 of 107 emoji strings are wider than the bound, 6% on a run of faces (😀×10: 160 px against 151). Brave draws 14 px (1.27 em) and holds. A panel with 20 emoji in a row that "fits" in `--layouts` can overflow by 18 px in WebKit. The same 16 px applies to emoji-presentation symbols and dingbats (✅ ✨ ☔ ⌚), which the bound counts as 1 em unknown.
- **Text-presentation pictographs (🌤 🌨 🌬) are 1.27 to 1.45 em wide where the bound says 1 em** (WebKit 16 px, Brave 14 px), both browsers. A skin-tone modifier standing alone and repeated (🏼🏼🏼) is one bound cluster but three glyphs; only odd text does that.
- **CJK has no slack in Brave:** ideographs, kana and fullwidth forms draw exactly 11 px (1 em) and the bound is 1 em, so a string is right at the edge (ratio 1.000; the `f32` tolerance, 0.001 px, is what keeps it passing). A different font or size would break it. The supplemental arrows are at the same edge.
- **Isolated wide glyphs in Latin Extended, Greek, Cyrillic, math, currency, number forms and letterlike symbols** (Ǆ Ǳ Ǌ, Ỻ, Ͷ, Ҝ, ∰, ₻, Ⅷ, ⅏) draw wider than 0.62 em: up to 2.04 times the bound for Ǆ in Brave. Each is one character of a block that is otherwise fine, and the bound's `COVERED` table counts them as 0.62 em; they are the classes the agent would meet only in specialist text.
- **Stacked and enclosing combining marks** (ten marks on one base, a keycap enclosure ⃝) draw wider than the bound's zero; marks on a base (`é` decomposed) hold.
- **The ASCII margin in WebKit is thin:** SF Mono's 0.618 em against the bound's 0.62 is a ratio of 0.997, so a 300-character line has about 6 px of room. A face wider than 0.62 em (a user's font override) would break it; the faces the stack names are narrower or equal.

Not measured: Chrome on Windows (Consolas) or Linux, Safari on iOS, the M1 Air, fonts a user has overridden. The widths hold for this machine's fonts; the test records the resolved family and does not pin one. The bound's rounding (whole px) hides a string that is less than 1 px over.

## Traps

- **`sleepy` fails with "operation not permitted" or the binary is unreadable** → run the call with the Bash sandbox off; the same for headless Brave (it launches through macOS services and binds a port). (confirmed 2026-12-12)
- **`sleepy eval` is refused in a worktree-isolated agent** → the driver never uses it: the page writes `#result`, the driver reads it with `sleepy query --selector`. (confirmed 2026-12-07)
- **Headless Brave with `--dump-dom` never exits** → the driver goes over DevTools; do not shell out to `--dump-dom`. (confirmed 2026-12-11)
- **`getContext("webgl2")` is null in Chromium** → the flags include `--disable-gpu` (the default); pass `flags: GPU_FLAGS`. (confirmed 2026-12-12)
- **A page that never calls `done` times out** → in Chromium the error lists the console errors seen, which is usually the reason; in sleepy the budget message has no console, so run the page by hand with `sleepy console <url>`. (confirmed 2026-12-12)
- **A Chromium test leaves `Brave Browser` processes behind** → it was killed from outside (`SIGKILL` of node, a `with-timeout.pl` expiry mid-run); the driver kills its own child in `finally`, so look for stray `host-conformance-` profile folders in the temp directory and for browsers launched with them (`pgrep -fl host-conformance-`), and kill those by pid. (confirmed 2026-12-12)
- **Error `text` in WebKit has no message** → `pageHtml` already prefixes `Name: message` to the stack; a page's own `catch` that logs `err.stack` alone loses it in sleepy. (confirmed 2026-12-12)

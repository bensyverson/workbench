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
- **`known.js`:** class families whose finding waits for its leaf: a failure in one of them is printed (`known: N <class> ...`) and does not fail the test, so the prerelease suite stays green and any new class that fails still fails it. `WB_TEXT_STRICT=1` fails on them too (the whole finding, red). Remove a family when the bound is widened — the list is the finding, not the cure, so the suite is red by default for anything the bound gets wrong. Empty since the widening below. `WB_TEXT_BOUND_SHRINK=0.9` multiplies every bound, a planted too-narrow bound to see the test go red (it changes only what the test reads).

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

### Second run and the widening (2026-12-12, same machine and browsers, leaf sl2aDk)

The first run's findings are cured in `crates/wb-panel/src/measure.rs`, by class, and the suite is green in both browsers in strict mode over all 4,033 strings (`known.js` is now empty, so the test is red by default for any class the bound gets wrong): emoji and pictographs take 1.5 em (WebKit draws both at 16 px, 1.455 em), the glyphs the monospace face has no shape for — the Latin digraphs, Ͷ Ỻ ẞ, some Cyrillic, the tail of the currency block, ℃ ⅏, the Roman numeral forms (1.72 em in Brave), ∰ and the two symbol blocks — take 2 em, marks a font does not compose onto a base (stacked, enclosing) and a skin-tone modifier standing on no pictograph take a glyph each, and a lone modifier run counts one modifier per glyph. CJK stays at 1 em on its zero slack (a margin test pins it; the unit tests in `crates/wb-panel/tests/it/measure.rs` hold every class to the width the browsers drew). The thin ASCII margin (0.618 vs 0.62 in WebKit) is noted in measure.rs, not changed.

## audio/: does the browser play what the core made, and does the page's sound equal `wb run`'s?

An agent cannot hear. `wb run`'s `audio` verb says what a Program sounds like (peak and RMS in dB, strongest partial in Hz); `audio/` holds the page to it, in each browser, with two checks.

**1. Fidelity: what the page plays is what it was fed, sample for sample.** `page.js` runs the real `web/audio.js` (`createAudio`: its ring, its worklet module, its scheduled-buffer fallback) in a real `AudioContext`, feeds it 157 blocks of 300 samples, two channels (440 and 660 Hz, 48 kHz; 47,100 samples, so the last 124 do not fill a 128-sample worklet quantum), and replaces the context's `destination` with a tap: a gain into an `AudioWorkletNode` recorder that copies each 128-sample quantum on the audio thread and posts it back (a main-thread stall can delay it, never lose a sample; a `ScriptProcessorNode` tap dropped whole 256-sample buffers under load, leaf TLAd5y — [the probe](audio/tap-race-probe.mjs) keeps the old capture beside the new one to reproduce that). No change to `audio.js` was needed: `createAudio(env)` already takes the browser's parts. `analysis.js` `compareStream` holds the capture to the input within float rounding (1e-6): the stream begins at the first nonzero sample, must then equal the input to the end of the last whole quantum, and must be silent after. A gap, a repeated block or a missing first block fails naming the sample, its block and the offset in it (`WB_AUDIO_DROP=<block>` withholds a block from the page's audio, to see it go red: `sample 1500 (block 5, offset 0 in it) was ... where ... was fed`). Three variants per browser: the worklet from the origin's first scheme, the worklet from the other scheme, and the scheduled buffers (`AudioWorkletNode` withheld).

**2. Core agreement.** The page boots the gzipped wasm core on the main thread (as `web/test/audio-boundary.test.mjs` does in node: two instances, `loadTexts`, `tick`, `runjob`, `liveshow`, a gesture, a MIDI note-on, `liveaudiopull` in pulls of 16), pulls the blocks that `wb run`'s window holds, and `analysis.js` `meter` (a port of `crates/wb-core/src/headless/meter.rs`: the loudest 16384-sample chunk of the mean, Hann window, FFT, parabola on log magnitudes) reads peak, RMS and pitch. They must equal the `audio` row `wb run --json` prints for the same Program, within 0.5 dB and 5 cents (the `expect audio=` kinds; the kit's to rule on) and the same sample count. Two fixtures: `examples/fm-synth` (a key held one second) and `fixtures/tone.bench` (not the synth: a steady 330 Hz, two channels at 32 kHz in blocks of 512, no input). The page's format (`AUDIO_FORMAT`) must also be the fixture's.

```
perl scripts/guide-trial/with-timeout.pl 300 node --test scripts/host-conformance/audio/prerelease/audio.prerelease.js    # sandbox off; about 20 s
node --test "scripts/host-conformance/audio/test/*.js"                                                                     # fast tests, no browser (the meter, the comparison, the pages parse)
```

Needs a `wb` build (as `text/`: `WB_BIN`, else `target/release/wb` or `debug/wb` here or in the main checkout), the `wasm-dev` build `npm test` needs (here or in the main checkout; `WB_WASM` overrides; a stale frame version skips with the build command) and a browser; an absent one skips. Chrome runs with `--autoplay-policy=no-user-gesture-required`. `known.js` records a disagreement with the leaf that tracks it (printed, not failed; a record whose browser now agrees fails as stale; `WB_AUDIO_STRICT=1` fails on every record). It is empty.

### First run (2026-12-12, M5 Pro, sleepy 0.2.0 (WebKit), Brave 159.1.101.63, `wb` and wasm built from this tree): green everywhere

- **Fidelity holds in both browsers on all three paths:** every sample equal, no gap, no repeated or missing block, no underrun on the worklet paths, no page message. The context runs at the 48,000 Hz asked, so nothing is resampled. The worklet leaves the last 124 samples (under one quantum) in its ring, by design.
- **Context state after the gesture stand-in (`audio.gesture()`):** WebKit reports `suspended` at once and `running` about 51 ms later with no flag at all (headless WebKit lets a context start without a user gesture; a real Safari may not). Brave with the autoplay flag is `running` at once. **Brave without the flag stays `suspended` for good and plays nothing** ("The AudioContext was not allowed to start. It must be resumed (or created) after a user gesture"): that is the classic "no sound" bug, and the stand-in cannot cure it. The test prints the state per browser.
- **Worklet module scheme, from a `file:` page:** `data:` loads in both; `blob:` is refused (WebKit: "Cross-origin script load denied by Cross-Origin Resource Sharing policy"; Brave: "Failed to load worklet module script: blob:null/..."), and `audio.js` falls back to `data:` as it is written to. `https:` pages (blob first) were not run. The scheme order in `audio.js` is right for `file:` in both.
- **Lead-in before the first sample sounds** (capture samples of silence, device latency included): worklet 512 to 768 (about 11 to 16 ms); scheduled buffers 2,656 (Brave) and 4,704 (WebKit), about 55 and 98 ms.
- **The scheduled-buffer fallback reported one underrun** at startup in WebKit (3 of 3 runs) and usually in Brave (2 of 3) though every sample arrived in order. Leaf `Eh7QCi` traced it to the fallback's own check, not the tap: a tap-free page in both browsers still counted 1, at a moving `currentTime` and state `running`. The check read the scheduling watermark, which moves even when nothing is scheduled, so the first tick's empty queue (blocks arrive only through the pull the same tick starts) left a stale watermark the next tick called an underrun. Fixed in `web/audio.js`: the check reads the end of the last scheduled buffer, so the first buffers' lead-in is not an underrun and scheduled sound that runs out still is; the count is held for all three variants.
- **Core agreement is exact to the printed precision in both browsers, for both fixtures:** FM synth 44,032 samples, peak -3.47 dB, RMS -16.73 dB, 440.35 Hz (A4 +1.4 cents); tone 15,872 samples, peak -12.04 dB, RMS -17.64 dB, 329.99 Hz (E4 +1.9 cents). The wasm in the page is the same interpreter that `wb run` walks, so a difference here would be the browser's float math or the page's boot, not the Program.

Not measured, and not claimed: **a passing tap is evidence about the worklet's and the scheduler's logic, not about speakers**; a headless browser may report a running context with no output device. Output latency and underruns under load (`scripts/page-cadence`), a recording of the sound card, the offline `wav` verb, `https:` or `blob:` origins (an artifact), Safari on iOS, Firefox, and the M1 Air are not covered. The page runs the core on the main thread, not in the run Worker (the boot leaf's).

## boot/: does the bundled page start, and is its run `wb run`'s?

The page starts the core in a blob Worker (`web/host.js`) and runs a second Worker for the live views. `boot/` bundles each fixture with `wb bundle` (the `wb` is `WB_BIN`, else `target/release/wb` here or in the main checkout; its embedded core is the one bundled, so a release `wb` and its page cannot disagree about the core), loads the page from `file://` in WebKit and Chrome, and holds:

- **Boot:** the console has no error or warning; exactly two Workers started, both from `blob:` URLs, both answered, none errored; the page's status (`.wb-status-text`) reads `ok`.
- **Same run, same answer:** for each pane named in `fixtures.js`, the page's DOM equals `wb run`'s `print pane=<name>` exactly. A panel's printed rows are its text boxes, compared text for text; a markup view (HTML and SVG, as the data workbench's charts are) prints its markup, compared element for element: the tag, every printed attribute (the page may add its own) and the text between. What the page shows is the core's own text, so a 64-bit integer, a float's shortest decimal or a chart's `points="..."` that differs is the wasm engine (or the frame's trip into the DOM) doing something `wb run`'s native engine did not.
- **A damaged core:** the same page with its inlined core replaced (`corrupt.js`: not gzip; a gzip of bytes that are not wasm; a gzip of half the wasm) must show `The page could not start: <reason>`, not a blank page.

The page is the driver's `{ html }` plus two scripts `probe.js` adds (the page's own files are not touched): a watch at the head that wraps `Worker`, and a probe after the page's script that waits until the status is set and the DOM has been quiet for 600 ms, reads each pane (clicking its tab when it is not the one shown), and writes JSON into `#result`. Both are real functions in `probe.js`, type-checked, sent as their source text.

Fixtures (`fixtures.js`, each with its `why`): `numeric` (`fixtures/numeric.bench`, written for this test: u64 and i64 wrapping, saturating and checked arithmetic, shifts, f64 chains through Bench's own sin/exp/log/pow/atan2/hypot, f32 rounding at every step, NaN, infinity, signed zero, `f64RoundHalfEven`, the whole run in `init`), `roastery` (`examples/data-desk`, a table pipeline drawn as charts) and `epidemic` (`examples/epidemic`, 160 days of an outbreak stepped in f64, drawn as curves). A new fixture is a Bench file, its `--package` folders and the panes to compare; none of the three is a game.

- **`known.js`:** damage the first run found the page does not answer as it promises. Printed (`known: ...`), not failed; a record goes stale the moment the page says the error, and the test then fails naming it, so it is removed with the fix. `WB_BOOT_STRICT=1` ignores the records (the finding red). `WB_BOOT_PLANT=1` changes one digit of what `wb run` is taken to have said, a planted difference to see the comparison go red.

```
cargo build --release --target wasm32-unknown-unknown -p wb-wasm      # the core first: a release wb refuses to embed a stale one
cargo build --release -p wb-cli                                       # or set WB_BIN to a wb
perl scripts/guide-trial/with-timeout.pl 400 node --test scripts/host-conformance/boot/prerelease/boot.prerelease.js    # sandbox off; about 45 s
node --test "scripts/host-conformance/boot/test/*.js"                 # fast tests, no browser
```

### First run (2026-12-12, M5 Pro, sleepy 0.2.0 (WebKit), Brave 159.1.101.63 (Chromium 159), `wb` is the main checkout's `target/release/wb` built after crates commit 3349dd8d)

**Green everywhere for the run; one real finding in the damaged-core half.** Every fixture's panes equal `wb run`'s in both browsers: `numeric` 13 text rows (41 DOM tokens), `roastery` charts 315 markup tokens, `epidemic` curves 77 markup tokens and summary 6 text rows; status `ok`, clean console, two blob Workers that answered, settled in 1.0 to 1.5 s in both. So the wasm engines of WebKit and Chrome agree with the native engine on the 64-bit, f32/f64 and NaN corners the `numeric` fixture holds; this is the guard for the next wasm-engine change. Each comparison goes red under `WB_BOOT_PLANT=1` (checked, both browsers).

Damaged core (`known.js`, leaf `ykJ6F5`): a core that is not gzip shows the page's error in both (WebKit `The page could not start: Failed to Decode Data.`, Chrome `... Failed to fetch`: the message is the browser's own). A core that inflates to bytes the engine refuses (`bad-magic`, `truncated`) shows **a blank page, no message and nothing on the console, in both browsers**, while the page keeps starting Workers (8 in the 6 to 8 s the test waits): the editor core's worker answers its boot call with a trap that `startCore` (`web/host.js`) does not read. No product change was made; the records stand until the leaf is fixed.

## hit/: does a person's pointer reach the control `wb run`'s `press at=` presses?

`wb run` presses the element its own hit test finds at a point (`crates/wb-core/src/headless/hit.rs`); a person's pointer goes to whatever the browser's layout puts under it. A disagreement passes headless and does nothing for a real tap. `hit/` asks both, in each browser, at the same points.

- **The fixtures** (`fixtures.js`, 9): `panels` (buttons, small handles, a wide bar), `overlap` (later wins, large over small and small over large, a group whose gap shows what lies under it), `translate`, `scale` (stretch, shrink, mirror, nested), `quarter-turn` (90, 180, 270 and a 30-degree turn the core refuses), `covers` (plain shapes over controls: a rect, a circle, a turned square, a veil with `fill: .noPaint`, an opacity cover), `chart` (a non-game view: a bar chart with a plot background, bars, a legend and a band over the bars), `round` (circles and ellipses as controls, a stroke-only outline and a disc over controls) and `stack` (a workbench, `fixtures/stack/`: a floor of controls, a `hits: .all` layer over it, a `hits: .marked` layer on top). Each draws into one 600 by 300 svg through `scene.js`, whose controls send `Pick(id: N)` and carry `title: "eN"`; the Program's `readout` view says how many presses it has heard and which control the last reached. No fixture's vocabulary is the kit's: every shape is written by the fixture.
- **The core side** (`headless.js`): one `wb run --json` script per chunk of 40 points, `press view=<pane> at=<x>,<y>` and `print pane=<readout>` for each. A press nothing listens to is refused (WB030) and ends the script (the lines after it cascade), so that point's answer is `none` and the script starts again after it; chunks run six at a time. Nothing in the answer needs the page's key paths: the control a press reached is read back from the state.
- **The browser side** (`page.js`): the page `wb bundle` writes, with one script added. It waits for the page to settle, opens the fixture's tab, takes the pane's svg (the stack's inner `svg[viewBox]`), maps each point through the svg's `getScreenCTM()` and asks `document.elementFromPoint`. The answer is the `title` of the nearest control at or above the element found (`eN`), `none` where the element is in the pane with no control above it, `outside:<tag>` where it is not in the pane. (The brief said to map the node through `dom.js`'s own table; that table is private to the page's closure, so the control's `title` stands in for it, and `wb run`'s `names` reads the same titles back as labels.)
- **The points** (`points.js`): a grid of step 19 from 7 (never on a round edge; 31 by 16), each control's own `names` point, and a ring of 16 points around it (9 and 5 px: a small control is asked from outside its shape). The core is also asked 1 px away on each axis; **a point counts only where the core's answer holds across those 4 neighbors** (an edge, where one pixel is another answer, is dropped and counted). About 560 to 890 samples a fixture, 5,675 compared per browser across the 9.
- **What a difference is** (`compare.js`): the core's documented 12 px **aim** (`bench/VIEWS.md` and the wb-core README, Gestures: `at=` gives "the element drawn last there, else the nearest landed within 12 px"): the browser reaches nothing and the core's control is within 12 px of the point its own `names` lists. A **refused** element (a fixture's `refuses`, the 30-degree turn; the page itself warns W015): points where the browser reaches it are listed, not compared. A **known** record. Anything else is **real** and fails, naming fixture, point and both controls.
- **`known.js`:** keyed by fixture and by `<what the core presses> -> <what the browser reaches>`. Printed with its points, not failed; a record no point shows **fails as stale**, naming it, so a fix to `hit.rs` is a deletion here. `WB_HIT_STRICT=1` ignores them (the findings red).
- **A planted fault:** `WB_HIT_PLANT=1` lays a `position: fixed` div over a 160 by 60 px part of every fixture (a stylesheet or overlay of the page's own; it changes only the page the browser is asked in). Every fixture goes red: `panels in sleepy: 45 of 832 compared points reach another control in the browser than the core presses: (151,100): core presses e6 [button 1,1], browser reaches outside:div.plant`.
- **Window and display:** both browsers get a 2400 by 1000 window (`RUN`): the dock leaves the pane's svg whole there (at 1280 wide the right-hand tile is clipped and `elementFromPoint` reads null or a dock element); the test fails with that reason if the svg is not inside the window. `devicePixelRatio` is 1 in both (headless); the svg's place and the window are printed.

```
perl scripts/guide-trial/with-timeout.pl 900 node --test scripts/host-conformance/hit/prerelease/hit.prerelease.js    # sandbox off; about 60 s
WB_HIT_PLANT=1 ...                                                                                                      # the planted layer: red
node --test "scripts/host-conformance/hit/test/*.js"                                                                    # fast tests; the one that runs wb skips with none
```

Needs a `wb` build (`WB_BIN`, else `target/release/wb` or `debug/wb` here or in the main checkout) and a browser; an absent one skips.

### First run (2026-12-12, M5 Pro, sleepy 0.2.0 (WebKit), Brave 159.1.101.63, `wb` is the main checkout's `target/release/wb`)

WebKit and Brave answer **identically at every sample point of every fixture**. Per browser: 5,675 points compared, 5,374 agree, 180 differ only by the 12 px aim, 121 are the known records below, 0 real, 0 stale; 9 points reach the refused 30-degree turn (listed).

| Fixture | samples | dropped (edge) | compared | agree | aim | known | refused |
|---|---|---|---|---|---|---|---|
| panels | 886 | 54 | 832 | 753 | 79 | 0 | 0 |
| overlap | 665 | 31 | 634 | 619 | 15 | 0 | 0 |
| translate | 631 | 9 | 622 | 614 | 8 | 0 | 0 |
| scale | 631 | 16 | 615 | 615 | 0 | 0 | 0 |
| quarter-turn | 563 | 5 | 549 | 535 | 14 | 0 | 9 |
| covers | 614 | 14 | 600 | 589 | 11 | 0 | 0 |
| chart | 664 | 4 | 660 | 660 | 0 | 0 | 0 |
| round | 614 | 13 | 601 | 542 | 20 | 39 | 0 |
| stack | 562 | 0 | 562 | 447 | 33 | 82 | 0 |

The known records (`known.js`), each a real disagreement a person would meet:

- ~~**A circle is pressed by its square box** (`round`: 4 points on a circle control, 2 on a circle drawn over a rect): the box's corners press it in the core; the page's pointer finds nothing there, or the control below.~~ **Fixed 2026-12-12, leaf `ZQsRhN`; the records are deleted** (see below).
- ~~**An ellipse the core cannot aim at** (`round`: 29 points): `hit.rs` reads `cx` and `cy` where `bench/VIEWS.md` `[attr.table]` gives an ellipse `rx` and `ry` (its place is a `translate`), so the core finds no box and a press inside it reaches nothing; the page's pointer reaches it.~~ **Fixed 2026-12-12, leaf `ZQsRhN`; the record is deleted** (see below).
- **A stroke-only outline over a control** (`round`: 4 points): the core models no stroke and presses the control under the ring; the page's pointer hits the ring (no gesture), so a person's press does nothing. Leaf `ZQsRhN`.
- **A `send` control in a `hits: .marked` stack layer is dead in the page** (`stack`: 82 points on the two controls of the top layer, found by this run; not in the brief): `web/host.css` gives a `.wb-hits-marked` layer `pointer-events: none` except `[wb-grip]`, `[wb-drag]`, `[wb-control]`, `[wb-param]`, `[wb-edit]`, `[wb-over]`, native controls and `[tabindex]`; the element's computed `pointer-events` is `none` and it carries none of those. The core presses it. The fix is the main thread's to file (the CSS list, the mark a `send` gets, or the core's `.marked` model); not filed here.
  > **Fixed 2026-12-12 (leaf `Wym9gu`):** the page was the wrong side. A `send` element is marked — the core's hit test presses every element that takes a pointer gesture in a `.marked` layer, and the wb-core README already ties the two together — but the lowering gave such elements no attribute, so the CSS list (written against names the lowering never emits) could not let them through. The kit now marks each element that listens for a pointer down (`wb-gesture`, `wb_abi::schema::gesture_mark`, set in `wb-ui`'s `lower`), and `host.css` passes marked elements through a `.wb-hits-marked` layer. The two `stack` records are gone from `known.js`; the fixture agrees at all 562 compared points in both browsers.

What agrees, which was the bet: panels; later-drawn wins in every overlap; nested `translate`s, `scale` (a stretch, a shrink, a mirror, two scales in one list) and 90, 180 and 270 degree turns (alone and with a translate or a scale); a plain rect, circle or turned square covering a control; `fill: .noPaint` and a bare `opacity` leaving it; a bar chart with a band over it; a `hits: .all` layer taking every point of its box and blocking the floor under it.

### The round findings fixed (2026-12-12, leaf `ZQsRhN`)

The core presses a circle or an ellipse by the disc it paints, not by its box: an element whose own shape is round takes the pointer through its `Cover` (the page's SVG hit-testing), every other shape through its shapes' world boxes as before (`Entry::holds`). And an ellipse placed by a `translate` has geometry: a missing `cx`/`cy` is the SVG origin (`round()` in `hit.rs`), so the shape is found where the transform stack puts it, aimed at and pressed by its elliptical disc. The circle and ellipse records are deleted from `known.js`; the stroke-only outline's and the `stack` layer's stay. Rerun, same machine and browsers, with the fixed core: `round` 631 samples, 13 dropped, 618 compared, 591 agree, 23 aim, 4 known (the outline), 0 real; every other fixture's numbers are the table's above, 0 real anywhere, both browsers identical.

Not measured, and not claimed: Chrome on another machine, Safari on iOS, a coarse pointer, page zoom or a `devicePixelRatio` other than 1, a pointer dispatched through the browser (`elementFromPoint` is the layout's answer, not an event: the page's own listeners, capture and holds are not exercised), a fixture inside an HTML-flow view (the core has no layout for it), text and paths over controls (not modeled by the core; not in a fixture).

## gpu/: does the gpu-parity shader draw the same in Chrome as the interpreter says?

[gpu/](gpu/) runs the cases of [scripts/gpu-parity](../gpu-parity/README.md) (the shader `wb gpu` emits, the real web/gpu.js, crates/bench-gpu's figure) on the Chrome engine and holds every case to the same figure, printing the renderer line per run. First run (2026-12-12, M5 Pro, Brave 159.1.101.63, `GPU_FLAGS`): green — every case within the figure, float readback yes, not a software rasterizer (Brave reaches Apple's GPU through Metal). See [gpu/README.md](gpu/).

## Traps

- **A conformance page that inlines a 14 MB wasm takes WebKit 47 s to load (it loads the page twice) and Brave fine** → gzip it and `DecompressionStream` it in the page: the same page loads in under a second. (confirmed 2026-12-12)
- **Chrome's `AudioContext` stays `suspended` and the tap captures nothing** → pass `--autoplay-policy=no-user-gesture-required`; without it no gesture stand-in starts it. (confirmed 2026-12-12)
- **A ScriptProcessorNode tap loses samples when the main thread stalls** → WebKit drops whole 256-sample buffers under load, so the old fidelity tap read a shifted stream as a product fault (leaf TLAd5y): the tap is an AudioWorklet recorder now; [tap-race-probe.mjs](audio/tap-race-probe.mjs) reproduces the old capture's drop under load. (confirmed 2026-12-15)
- **A Chromium page shows only the Editor tab, or the test finds no pane tab** → the headless window is narrow by default and the dock folds; pass `size: "1280x800"` (the boot test bakes it into `run`). (confirmed 2026-12-12)
- **`sleepy` fails with "operation not permitted" or the binary is unreadable** → run the call with the Bash sandbox off; the same for headless Brave (it launches through macOS services and binds a port). (confirmed 2026-12-12)
- **`sleepy eval` is refused in a worktree-isolated agent** → the driver never uses it: the page writes `#result`, the driver reads it with `sleepy query --selector`. (confirmed 2026-12-07)
- **Headless Brave with `--dump-dom` never exits** → the driver goes over DevTools; do not shell out to `--dump-dom`. (confirmed 2026-12-11)
- **`getContext("webgl2")` is null in Chromium** → the flags include `--disable-gpu` (the default); pass `flags: GPU_FLAGS`. (confirmed 2026-12-12)
- **A page that never calls `done` times out** → in Chromium the error lists the console errors seen, which is usually the reason; in sleepy the budget message has no console, so run the page by hand with `sleepy console <url>`. (confirmed 2026-12-12)
- **A Chromium test leaves `Brave Browser` processes behind** → it was killed from outside (`SIGKILL` of node, a `with-timeout.pl` expiry mid-run); the driver kills its own child in `finally`, so look for stray `host-conformance-` profile folders in the temp directory and for browsers launched with them (`pgrep -fl host-conformance-`), and kill those by pid. (confirmed 2026-12-12)
- **Error `text` in WebKit has no message** → `pageHtml` already prefixes `Name: message` to the stack; a page's own `catch` that logs `err.stack` alone loses it in sleepy. (confirmed 2026-12-12)
- **The hit test reads `null` or a dock element where the svg should be** → the window is too narrow, the dock clips the pane; `hit/` runs both browsers at 2400x1000 and fails with the svg's place and the window when it is not inside. (confirmed 2026-12-12)

## fetch/: does a plain page send what was judged, and keep a key to itself?

`fetch/` bundles a Program with this tree's `wb` (`cargo run -p wb-cli`, the `wasm-dev` core `npm test` needs), serves it from one loopback server and its API from another, in Chromium alone. `driver.js` types a random key into the dialog, sends each held write, and searches every message to and from the workers, the console, the document, the storage, the event log and trace, and a page saved from the page, by a search first shown to find a word planted in each ([`[host.page-fetch]`](../../bench/HOST.md)).

```
node --test scripts/host-conformance/fetch/prerelease/fetch.prerelease.js   # sandbox off; about 10 s
```

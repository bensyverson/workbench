# Findings: the first page slice (Bench in the page through the wasm)

*2026-12-04, session 47, leaf `96pzxU` of the Rust core plan (`Osq4lu`). Built by subagent page47. Everything below that says "headless" ran in node 26.13.1 on this Mac (Apple silicon); no browser was available, so nothing here is a browser figure. Commands are in [`scripts/page-slice`](../scripts/page-slice/README.md).*

## What was built

A page that opens a `.bench` file in an editor, shows the parser's findings under the text as it is typed, and, 250 ms after typing stops, checks the file and runs the chosen function. The picker lists the file's functions that take no parameters; the result is drawn by its type: text for a scalar or a string, a table for a list of records, an SVG plot for a list of number pairs (a list of `vec2` is one). The demo document is the optics port plus a function that makes a spot diagram (`crates/wb-core/tests/fixtures/demo.bench`).

The core is one wasm (`wb-wasm`, exports only) over `wb-core` (the page model: text, history, highlight, chrome, results) and `wb-abi` (the frame, with `web/abi.js` generated from it). `web/` is the thin layer. `wb bundle` and the page's download button build the single-file page with the same code (`wb-bundle`).

## Measurements

| What | Figure | How |
|---|---|---|
| wasm, release (opt-level 3, LTO) | 1,053,866 bytes raw; **366,705 bytes gzipped** (`gzip -9`) | `cargo build --release --target wasm32-unknown-unknown -p wb-wasm`, then `node scripts/page-slice/measure.mjs` |
| the same at opt-level `z` | 1,012,180 raw; **306,347 gzipped** (-16%) | `cargo build --release --target wasm32-unknown-unknown -p wb-wasm --config 'profile.release.opt-level="z"'` |
| what is in it | `bench-syntax`, `bench-check`, `bench-eval`, `bench-math`, `wb-base`, `wb-commands`, `wb-core`, `wb-abi`, `wb-bundle`, `wb-wasm`: 21,900 lines of `src` | `wc -l crates/<crate>/src/*.rs` |
| the single-file page | 1,457,118 bytes (wasm as base64 is most of it) | `wb bundle ... --out target/page-slice/optics.html` |
| cold start, in node | compile 1.1 ms, instantiate 0.07 ms, init frame 0.9 ms, load of the demo plus its first frame 4.4 ms, first settle (check, then run the spot diagram) 17.7 ms | `node scripts/page-slice/measure.mjs`, first lines |
| frames | chrome 13.0 KB; load of the demo 11.8 KB; settled spot diagram (216 points, one SVG path) 15.9 KB; first-order table 12.9 KB. Most of each is the window's text (about 8 KB UTF-16) | same |
| decode / apply | `readFrame` 0.004 to 0.006 ms; the patch walk over a fake DOM 0.005 to 0.014 ms (a floor: a real DOM costs more) | same |
| encode | one wasm call that only builds and encodes a 120-line window frame in a 10,000-line file: 0.007 ms (wasm call plus copy out) | same, "window frame" row |

**The 1 MB budget will not hold at this rate, with the core as planned.** The gzipped wasm grew about 16.5 KB per 1,000 lines of `src` (the spike's parser-only build was 95 KB gzipped at about 5,400 lines; this one is 367 KB at 21,900 lines; the intercept is about 6 KB). The plan estimates a whole core of 60,000 to 100,000 lines: at opt-level 3 that projects to about 1.0 MB at 60,000 lines and 1.65 MB at 100,000; at opt-level `z` (-16%) about 0.85 MB and 1.4 MB. Caveats: line counts include in-file `#[cfg(test)]` modules, which are not in the wasm, so the real per-line cost is a little higher; `wasm-opt` (binaryen) was not tried and typically takes another 10 to 20%; generic code and tables do not scale linearly. **Ben decides**: keep 1 MB and spend effort (per-crate `opt-level = "z"` for cold crates, wasm-opt, trimming), or raise it (about 1.5 MB gzipped for a 100,000-line core). `crates/wb-wasm/SIZE` records 366,718 (the gate fails more than 10% over, in `crates/wb-wasm/tests/size.rs`).

## The per-key worker trip on 10,000 lines

Ben's run showed a 37 to 38 ms worker trip with a 1 ms wasm call. **I could not reproduce it headless and I do not know its cause.** What I did:

- Read the spike's per-key path for anything document-sized that crosses the boundary or is copied. The message to the worker was flat (four numbers and one character), the frame was 1.8 KB, and the reply was a transfer. What was document-sized was on the *main thread*: the box's `.value` read twice per key (once in the input handler to diff against the previous text, once in `paint` to slice the window) and an O(n) diff. In node those cost 0.9 ms on 418 KB (the "before" row below); in a browser a `<textarea>` value read of 418 KB may cost much more (it builds a normalized string), and that is the one document-sized cost the spike left on the key's path.
- The strongest remaining hypothesis: the trip includes the time the page's main thread is busy with the browser's own work on a 418 KB `<textarea>` (relayout and repaint after the value changed). In the spike's main-thread mode that work happened after the measured interval ended; in the worker mode the reply message waits for it. The debounce row (1 ms wasm, still 38 ms) fits that and does not fit "parsing". It would also explain why optics (347 lines) shows 1 ms. **This is a hypothesis, not a finding.**
- Fixes made on the path I could reach, all independent of that hypothesis: (1) the core sends the visible window's text with the spans, so the page never reads `.value` to paint; (2) an edit is derived from the selection the browser reports at `beforeinput` (a typed character, a backspace, a cut, a replaced selection, a line break), so the page never reads `.value` per key; anything it cannot describe (paste, forward delete, IME updates) is handed to the core whole and the core finds the one range that changed, so there is no JS diff; (3) an idle check (400 ms after the last input) compares the box's length with the core's and heals a difference by handing the text over.

> Corrected 2026-12-04 (page48): the check compared length only, so a same-length divergence (typing between an undo and its reply) never healed. It now also compares a hash of the content (a `TEXT_HASH` header word, frame version 2), and input is cancelled while an undo or redo is in flight.
- A per-key trace now ships in the page: open it with `?trace`. It prints, for the last 50 edits, the median and p95 of: event to post, post to worker, wasm call, copy-out, worker to page, apply frame, event to DOM. If "post to worker" or "worker to page" is large while "wasm call" is small, the delay is thread scheduling or a busy main thread; `wbTrace()` in the console returns the raw records. **The next step is Ben's run of that readout on the 10,000-line file.** If the legs stay flat but the DOM total is 30 ms, the cost is the browser's textarea and the answer is in the editor design (a smaller textarea, or a contenteditable host), not in the boundary.

Headless per-key trip through a worker thread (200 keys, `node scripts/page-slice/measure.mjs`; no layout, no paint):

| File | Version | Main thread before posting | Wasm call | Key to decoded frame | Frame |
|---|---|---|---|---|---|
| 347 lines | before (spike core, whole-text diff) | 0.035 ms | 0.31 ms | 0.36 ms | 68 B |
| 347 lines | after (product core, flat edit) | 0.000 ms | 0.20 ms | 0.22 ms | 108 B |
| 10,000 lines | before | 0.93 ms | 7.81 ms | 8.78 ms | 1.8 KB |
| 10,000 lines | after | 0.000 ms | 4.89 ms | 4.92 ms | 8.3 KB |

The wasm call fell by about 3 ms because `bench_syntax::parse` now returns its tokens (the second lex is gone). The frame grew because it now carries the window's text. A message to the worker and back costs 0.005 to 0.017 ms in both.

## Decisions

- **`parse` returns its tokens, comments included** (`Parsed.tokens`, plus `lexer::{SourceToken, TokenKind, Comment, source_tokens}`): additive and tested (`crates/bench-syntax/tests/tokens.rs`). A formatter leaf needs the same list. Passed over: a second public function `parse_with_tokens` (two ways to parse), and keeping the lexer's borrowed `Token`s alive in `Parsed` (a lifetime on the tree for no gain).
- **The picker lists functions with no parameters, read from the parse tree**, so it works while the checker has findings elsewhere. Passed over: the checker's declarations (not available when the file does not check).
- **The check and run reuse `wb bench check`'s checker and `wb bench run` through an in-memory `Host`** (`wb-core/src/run.rs`), so the page and the command line cannot disagree. Cost: the file is checked twice per settle (once for findings, once inside `run`): 17.7 ms for the optics demo in node. Passed over: an API in `wb-commands` that runs an already-checked program (touches the verb file two other agents may edit; worth doing if the settle cost matters).
- **Findings: the parser's are immediate, the checker's arrive with the settle.** Passed over: running the checker per keystroke (the settle's 17.7 ms on a small file would be per key on a large one).
- **The core decides the debounce.** Frames carry `Timer` requests (the settle at 250 ms; a deferred reparse on documents of 200 KB or more at 120 ms; 150 ms while an IME composition is open); the page sets one timer. Passed over: a page-side `setInterval` poll.
- **Default reparse policy is the safety-valve one** (`Debounce`: skip while composing, and defer on documents of 200 KB or more). The spike left "reparse while composing" to Ben's IME run, which has not happened. Pick `Policy::Always` in `Model::default` if the run shows no trouble.
- **The plot is one `<path>` of zero-length segments with round caps**, not a `<circle>` per point: 216 points are 1.6 KB of patches instead of about 1,000 patch records, and 20,000 points stay one node. One scale for both axes (a round pattern is drawn round).
- **Download: the core asks, the page answers with its own bytes.** The click is an event; the core replies with a `NeedWasm` request; the page calls `bundle` with the wasm it holds; the next frame carries a `Download` request. Passed over: the core holding its own bytes (a wasm cannot) and the page building the HTML in JS (a second builder).
- **A panic is caught in the page**: the hook stores the message, the call traps, the page reads `panic_ptr`, starts a fresh instance (worker restarted), reloads the text the box holds and hands the message to `panic_notice`. Undo history does not survive; the notice says so.

> Corrected 2026-12-04 (page48): restarts are capped at 2 in 10 s, after which the notice shows (`stopped_notice`) and the text stays in a read-only box; a malformed frame and any trap that is not a stack overflow are faults that take this road; the page opens text with CRLF/CR as LF and lone surrogates as U+FFFD, as the core reads them. Downloads go through the viewer's `downloads.save` when `window.claude` resolves it, else the link.
- **Web modules are ES modules for `tsc`; `wb bundle` joins them** by dropping one-line imports and a leading `export `, so each module is checked as a module and the bundle is one script. Passed over: classic scripts with globals (no per-file checking) and a JS bundler (a dependency).
- **A new crate per concern** (`wb-abi`, `wb-bundle`, `wb-core`, `wb-wasm`), as the plan's table lists them; `wb-core` holds the text model and history now, as the plan's `wb-core` row says.
- **`wb bundle` needs `Host::read_bytes` and `Host::write_file`**, added to the trait; `wb-cli`'s disk host implements them, tests use in-memory hosts.
- **The grep test's word list is mine** (`crates/wb-bundle/tests/vocabulary.rs`): it names workbench words, the founding examples and domain words; extend it when a word slips through.

## What was checked, and what was not

Checked, headless: Rust tests for every crate (the frame round trip and `web/abi.js` staleness; the model, history and replace-document clearing; sessions and the demo end to end; the exports called natively; the bundle command on real files, with a `node --check` of its script); `node --test web/test/` (the page's decoder and patcher over the real wasm; the editor's event handling over a fake textarea; the page's whole boot, settle, plot, download and panic restart over a fake DOM with the core inline); typecheck of `web/` under `strict`.

**Not checked: anything in a browser.** No layout, no real `<textarea>` or IME (Japanese romaji composition, one undo step, no fight with highlighting is still open and is Ben's, at the machine), no blob Worker (the worker path is the spike's, proven in an artifact and from `file://` by the worker spike; here node ran the same driver inline), no SVG rendering, no `file://` open of the bundle, no published artifact, and no screenshots. Criterion `DT9` is open until the main thread publishes the page and Ben looks.

## Where things are

- Page, as built: `target/page-slice/optics.html` in the worktree (`wb bundle crates/wb-core/tests/fixtures/demo.bench --wasm target/wasm32-unknown-unknown/release/wb_wasm.wasm --out target/page-slice/optics.html`).
- Crates: `crates/wb-abi`, `wb-bundle`, `wb-core`, `wb-wasm`; the verb in `wb-commands/src/bundle.rs`; the thin layer in `web/`; measurements in `scripts/page-slice`.

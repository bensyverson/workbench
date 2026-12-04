# Editor spike: DOM text with the text model in the wasm

Date: 2026-12-04. Job leaf `prOQsT` (criterion kFY). Throwaway code under `spike/editor/`; nothing here is product code. Status: headless numbers and a design recommendation are in; **IME and in-browser latency are not measured yet** (see "To be filled from Ben's run").

## The question

Can the editor keep a plain `<textarea>` for input (so IME, selection and accessibility are the browser's) while the wasm owns the text model, the undo history and the highlighting? Each input event goes to the wasm as a UTF-16 range plus replacement; the wasm applies it, reparses with `bench-syntax`, and answers with highlight spans and diagnostics as a flat buffer, never a tree.

## What was built

| Path | What |
|---|---|
| `spike/editor/core/` | cdylib crate (`editor-core`, own `[workspace]`, outside the product workspace; depends on `bench-syntax` and `wb-base` by path). `model.rs`: UTF-8 text, `OffsetMap` at the edge, edits in UTF-16, reparse, spans. `history.rs`: undo grouping. `frame.rs`: the flat frame. `lib.rs`: raw exports with one local `allow(unsafe_code)`. 11 unit tests. |
| `spike/editor/index.html`, `editor.js`, `core-driver.js`, `corpus.js` | The page: a textarea over a highlight layer, a blob-URL Worker fed the wasm bytes (or the core inline on the main thread), timing readout and a result block in the worker-check style. |
| `spike/editor/editor.wasm`, `optics.bench` | The release build (253 KB) and the optics source (a copy of `scripts/bench-lang-trial/legs/round6/optics-haiku/optics.bench`, the largest optics file, 14,151 bytes, 347 lines). The 10,000-line file is generated in the page by `corpus.js` (optics repeated 29 times, every declared name suffixed `_k`; 10,064 lines, 418,374 bytes, 0 diagnostics). |
| `bench-node.mjs`, `core/examples/bench.rs`, `gen-large.mjs`, `fake-dom-check.mjs` | The timing and check tools (commands below). |

### The core's design, as built

- **Boundary:** `edit(start16, end16, ptr, len, now_ms)`: the page writes UTF-16 units straight into wasm memory (no TextEncoder); the core converts. `undo`, `redo`, `compose(on)`, `tick(now)`, `set_policy`, `set_window`, `text_units` (sync check). Every call returns a frame length; the page copies the frame out (`ArrayBuffer.slice`) and, in the Worker, transfers it.
- **Frame:** little-endian `u32` words: a 16-word header (flags, text length, line count, undo/redo depth, the undo or redo step to apply), line starts, spans (start16, end16, kind), diagnostics (start16, end16, code, message offset and length), then message bytes. Layout is in `frame.rs`.
- **Highlight:** kinds come from `bench_syntax::lexer::lex` (keyword, number, string, char, type-looking identifier, function name after `fn`) plus comments and doc comments found in the gaps the lexer skips. Diagnostics come from `parse`. The page underlines diagnostic ranges over the colors.
- **Window:** the core can send only the spans and line starts for a line window (the visible lines plus 60 above and below); the page asks again when the scroll leaves the painted range. The core still lexes and parses the whole file.
- **Undo, decided in the core:** a group is one net edit (`start`, `removed`, `inserted`). A typing run (single characters, each within 1000 ms of the last, at the end of the run), a backspace or forward-delete run, and backspacing over what the run typed, merge. A pause, a newline, a multi-character insert (paste), or a replaced selection closes the group. One IME composition is one group (the page tells the core `compose(1)` and `compose(0)`; `compose(0)` is deferred one tick so a late final `input` event still counts as part of it). Undo and redo return one net edit; the page applies it with `setRangeText`. The textarea's own history is cancelled: `keydown` for Cmd/Ctrl+Z, Shift+Z and Y is prevented, and `beforeinput` `historyUndo` and `historyRedo` are prevented.
- **Edits from DOM events:** the page diffs the box's previous and new value (common prefix and suffix, steered by the caret, never splitting a surrogate pair) rather than trusting `beforeinput` ranges, because textareas give no target ranges and IME events do not describe themselves. The diff is O(n) in the document and measured in the "diff" column of the breakdown.
- **Reparse policy, decided in the core** (`set_policy`): 0 on every edit; 1 not while composing (spans are shifted past the edit, the edited ones dropped, reparse at composition end); 2 as 1, and documents of 200,000 bytes or more reparse only after 120 ms of quiet (the page polls `tick` every 100 ms).

## Measured headless

Machine: this Mac (Apple silicon, Darwin 27.2), Rust release build (`opt-level 3`, LTO), Node 26.13.1 (V8) for the wasm. Each edit time is the median and p95 of 200 single-character inserts, each far enough apart in time to be its own undo group, covering apply + `OffsetMap` rebuild + history + reparse + highlight + frame build. No browser was available to me (only Safari is installed and `safaridriver` needs enabling by the user), so there are no browser numbers.

Commands: `cargo run --release --example bench --manifest-path spike/editor/core/Cargo.toml -- spike/editor/optics.bench <large.bench>` (native; `node spike/editor/gen-large.mjs spike/editor/optics.bench <out>` writes the large file) and `node spike/editor/bench-node.mjs` (wasm through the page's driver, frame decoded).

| What | Optics, 347 lines | Generated, 10,064 lines |
|---|---|---|
| Native, insert at middle (median / p95) | 0.24 / 0.30 ms | 6.50 / 6.64 ms |
| Native, insert at end | 0.20 / 0.23 ms | 6.54 / 7.03 ms |
| Node-wasm, insert at middle, window of 80 lines | 0.24 / 0.27 ms | 7.09 / 7.25 ms |
| Node-wasm, insert at end, window of 80 lines | 0.24 / 0.26 ms | 7.13 / 7.27 ms |
| Node-wasm, whole-file frame, insert at middle | 0.26 / 0.59 ms | 7.08 / 7.27 ms |
| Node-wasm, policy 2 (debounce), keys 30 ms apart | 0.24 / 0.27 ms | 0.65 / 0.68 ms |
| Native, 1 MB paste at the middle | 14.7 ms (1,004,721 bytes) | 25.5 ms (1,255,122 bytes) |
| Node-wasm, 1 MB paste at the middle (window) | 16.7 ms | 22.8 ms |
| Node-wasm, undo of that paste | 0.3 ms | 7.2 ms (a reparse) |
| Load (set text and parse) | 0.2 to 0.6 ms | 6.9 ms native, 7.8 to 8.1 ms wasm |
| Frame size, whole file vs window of 80 lines | 7.7 KB vs 68 B (empty window) | 222 KB vs 1.8 KB per keystroke (910 KB vs 160 KB after a 1 MB paste) |

Where the 6.5 ms goes on the 10,064-line file (native, `parts:` lines of the same example, 50 runs each): `parse()` 3.27 ms, of which the lexer alone is 1.98 ms; the rest of the 6.5 ms is the second lex the highlighter needs (`parse` does not hand back its tokens), mapping spans to UTF-16, comments, line starts, and the frame. `OffsetMap::new` is 0.24 ms. So the lexer is the single biggest cost and it runs twice per reparse.

The page's own code path, run in node against a fake DOM (`node spike/editor/fake-dom-check.mjs`, main-thread mode only): all text checks matched the core's text after 50 typed keys, a 1 MB paste, undo of the paste, redo, a three-update composition, and an emoji; 50 typed keys made 1 undo group, the composition made 1; on the large file the page's median keystroke through the core was 10 to 11 ms for the first 50 keys on a fresh instance versus 7.1 ms in the 200-key loop (not isolated: tier-up on a cold instance, or the diagnostics the typed letters cause). That harness has no layout, no Worker and no IME, so it says the logic runs, not how fast a browser is.

## Recommendation

1. **Build the slice this way: DOM textarea, wasm text model and history, highlight from a flat span buffer.** On the 10,000-line file the whole reparse-and-highlight is about 7 ms in wasm (under a 16.7 ms frame, and under the 8 ms line the brief set, though only narrowly). The "over a frame" branch of the leaf is not triggered by the headless numbers; whether Safari agrees is the first thing Ben's run answers.
2. **Send spans for the visible window only.** Frames drop from 222 KB to under 2 KB per keystroke; the page paints about 200 lines instead of 10,000. Painting every line of a 10,000-line file into the DOM per keystroke is the other half of the cost and the page has a "the whole file" switch to show it.
3. **Keep the debounce in the core as a safety valve, not the default.** Policy 2 turns a 7 ms keystroke into 0.65 ms for documents over 200 KB, at the price of the edited token losing its color for about 120 ms after typing stops. A file this size is already past what the slice needs; keep the switch because the decision lives in the core and costs nothing to keep.
4. **Reparse while composing only if Ben's IME run shows no trouble.** Policy 1 exists; the default is to reparse every edit.
5. **Cheap fixes still unspent, ranked:** (a) have `bench-syntax` return its tokens, so the highlighter does not lex twice (about 2 of 6.5 ms; a crate change, left alone here); (b) lex only the changed lines when the edit is inside one line and no string or comment opens or closes (a line-local relex; this is incremental lexing, not incremental parsing); (c) a 1 MB paste costs 23 to 25 ms because the cost is linear in bytes (about 2.1 ms per 100 KB); that is one dropped frame once, and the undo group is one step.

What each answer changes, per the leaf: under a frame on 10,000 lines (headless: yes) means the slice builds it this way; IME broken is not known yet and, if it is, is a decision for Ben (a contenteditable host, or the browser's undo kept).

## Ben's run (2026-12-04, Safari 27.2 over VNC)

Ben opened the published page (https://claude.ai/artifact/VKBnYyHHkErEEDzg8diVqc), ran the automatic checks and tried it by hand. His verdict: "basically I think we're good on the text editor." The figures below are the page's own, in ms, and Safari rounds its timer to 1 ms.

| Setup | Key to DOM, median / p95 | Wasm call | Worker trip | Decode and paint |
|---|---|---|---|---|
| Optics (347 lines), worker, visible spans | 3 / 6 | 1 | 1 | 2 |
| Optics, main thread | 3 / 4 | 0 | n/a | 2 |
| 10,000 lines, worker, visible spans | 38 / 39 | 8 | 37 | 1 |
| 10,000 lines, main thread | 16 / 17 | 8 | n/a | 8 |
| 10,000 lines, worker, all spans | 105 / 107 | 8 | 38 | 66 |
| 10,000 lines, worker, debounce policy | 40 / 41 | 1 | 38 | 2 |

- **Emoji input works.** The Japanese IME was not tried (VNC). That check moves to the first page slice (`96pzxU`).
- **Pasting 1 MB:** 55 to 200 ms in total, with 23 to 50 ms of that in the wasm. Undoing the paste takes 5 to 26 ms.
- **The text matched after every automatic paste and undo.** One manual check failed: after an undo, the core held 418,424 characters and the box 14,151. It came right after switching from the large file back to optics, so it is probably a history that survived a file switch. The slice clears history when the document is replaced, and tests that.
- **Visible-window spans are required.** Sending every span costs 66 ms to decode and paint per key on 10,000 lines. With the visible window only, that falls to 1 to 2 ms.
- **The open problem: the worker trip on the large file.** It is 37 to 38 ms against an 8 ms wasm call. The debounce policy, with a 1 ms wasm call, shows the same 38 ms, so the cost is not parsing. Small messages cost 0.03 ms ([worker spike](2026-12-04-worker-spike-findings.md)), so something document-sized is crossing the boundary or being copied per key, or keys are queuing. The slice must find it and keep the per-key message flat. It keeps a per-key trace (post, worker start, wasm, post back) to show where the time goes.

## Recommendation, after Ben's run

Build the slice this way: DOM textarea, with text, history, highlighting and diagnostics owned by the core in a worker. Spans go out for the visible window only. Parse returns its tokens, so the second lex goes. Fix the large-document worker trip before claiming the latency. On a typical file (optics) a key reaches the DOM in 3 ms. The 10,000-line case is acceptable at 16 ms on the main thread, and the worker figure (38 ms) is a bug to fix, not a limit of the design.

## To be filled from Ben's run

Open `index.html` (published privately as https://claude.ai/artifact/VKBnYyHHkErEEDzg8diVqc, or served from the folder with `editor.wasm` and `optics.bench` beside it). Press "Run all automatic checks" first (about 30 seconds; it types 50 keys, pastes 1 MB, undoes, and checks text for six configurations), then the person checks listed on the page. Press "Copy results" and paste the block back.

| Item | Result |
|---|---|
| Browser and version, input method | |
| Worker (blob URL) boots; core inline works | |
| Keystroke to highlight DOM, optics, median / p95 | |
| Keystroke to highlight DOM, 10,000 lines, visible window, Worker, median / p95 | |
| The same on the main thread | |
| The same with spans for the whole file | |
| The same with reparse policy 2 | |
| Next-frame time on the 10,000-line file | |
| 1 MB paste (synthetic): box set, total, page responsive | |
| 1 MB paste (real Cmd/Ctrl+V): responsive; one undo step | |
| Japanese IME: word appears in place; highlight steady; composition updates counted; Return did or did not add a newline; one undo step | |
| Emoji picker: caret after emoji; alignment; "Check the core's text" matches | |
| Undo grouping: 4 steps as listed on the page; redo; Backspace run is one step; Edit menu undo works | |
| Scrolling the large file: any blank bands or color lag | |
| Screen reader reads the editor as a text area | |
| Text checks that said MISMATCH (count) | |

## Known gaps and caveats

- Not run in any browser, so the Worker path of `editor.js` (modeled on `spike/worker-check/index.html`) is untested here; the main-thread path was exercised under a fake DOM only.
- A frame computed for older text is dropped, not painted (the page paints only when no newer input has arrived). With the Worker's 0.03 to 0.05 ms round trip, that should not show, but a 7 ms reparse during fast typing queues calls.
- `compose(0)` is deferred by one task so a trailing `input` event after `compositionend` (Safari) still lands in the composition group; if a browser sends the last `input` much later, the undo count after IME will show two steps instead of one.
- A lone surrogate in the box becomes U+FFFD in the core (one UTF-16 unit each way, so offsets agree); the page's "Check the core's text" would show a mismatch if that ever happens.
- The 1 MB paste test pastes repeated optics declarations at a top-level blank line; a real paste at a random point would make parse errors and more diagnostics (the frame carries all of them).
- Tests in the crate were written alongside the code, not red-first (a throwaway spike).

# Spike: audio out from a worker, in a published artifact and from file://

> **Corrected 2026-12-07, after Ben ran the published artifact (Safari 27.0.1, built-in output):** the artifact's column is answered. There `addModule` from a `blob:` URL works (42 ms) and a `data:` URL is refused (`SecurityError: Not allowed by CSP`), the reverse of file://. **So the worklet works in both places, and the audio leaf tries `blob:` and falls back to `data:` (or the reverse); scheduled buffers are needed only if both fail.** The artifact's numbers match file://: zero quiet underruns on every route; a 100 ms stall underruns the 2048 ring (18 to 20 quanta) and not the 8192 one; key to sound 48 to 53 ms at 2048 and 171 to 182 ms at 8192 by the ctx clock; `outputLatency` 20.7 ms there (5 ms under sleepy); no SharedArrayBuffer, not cross-origin isolated; wasm runs in the worklet. The scheduled-buffer anomaly recurred (the 60 ms lead run started about 400 ms ahead of `currentTime`), so the audio leaf primes the graph and schedules from a fresh read. Ben's one manual key press read 480 ms on the main-thread route, probably that same idle-clock lag; the audio leaf measures a real key press.

*2026-12-07, session 62, leaf `pgegYG` (blocks the audio leaf `hWZ0LG`). The test page is `spike/audio/index.html` (one file, no siblings), published privately at https://claude.ai/artifact/6bGCJjtVvtTsMivKKJuBBB. Run from `file://` with `sleepy` (headless WebKit, real audio output device on this Mac). **Not yet run in the published artifact, and not in Safari, Chrome or Firefox proper: the main thread asks Ben to click Run all in the artifact and paste the result block.***

## The short answer (from file:// only; the artifact column is open)

**Use an AudioWorklet fed from the run worker, loading its module from a `data:` URL, with a ring of about 8192 samples (170 ms) until the artifact run says otherwise.** Three findings drive that:

1. **From `file://`, a worklet module from a `blob:` URL is refused; one from a `data:` URL works.** `addModule(blobUrl)` fails with `AbortError: Cross-origin script load denied by Cross-Origin Resource Sharing policy` (the page's origin is opaque). `addModule(dataUrl)` takes 2 ms. This is the opposite of the Worker case in [the worker spike](2026-12-04-worker-spike-findings.md), where a blob Worker worked from `file://`. A single-file workbench should load its worklet from a `data:` URL, and the audio leaf should try `data:` first, then `blob:`. Whether the artifact sandbox accepts either is **unknown until Ben runs the page there** (the worker spike found the reverse there: `data:` Worker refused, blob fine, so expect to need both).
2. **The worker can feed the worklet, but not through a short ring.** Blocks of 512 samples (4 quanta) rendered in a blob Worker reached the worklet with zero underruns while the page was quiet, at a ring target of 2048 samples (43 ms), by either route. A 100 ms main-thread stall then causes 17 to 21 underrun quanta (about 45 ms of silence) at target 2048, and **zero at target 8192**.
3. **A MessageChannel handed straight from worker to worklet gives no protection from main-thread stalls in WebKit.** Direct and via-main routes underran alike (21 and 17 quanta at target 2048). The main thread is not on the direct route by design; the stall hits it anyway, so I infer WebKit dispatches the worklet's port messages through the main thread. I did not prove the cause (no Chrome or Firefox here); the plain reading is that the direct channel is worth nothing in WebKit and costs nothing, so a ring deep enough to ride out a stall is what protects playback.

`SharedArrayBuffer` is **undefined** and `crossOriginIsolated` is `false`, as expected; no ring in shared memory.

## Numbers

All from `sleepy dom file://.../spike/audio/index.html --click '#run' --wait-for 'js:...verdict...'`, 48 kHz, WebKit (the UA string is the bare `AppleWebKit/605.1.15`; the headless engine of this Mac's Safari 27.2 family). Run 3 times; figures that varied show a range. `ctx.baseLatency` 2.67 ms, `ctx.outputLatency` 5.06 ms (reported once at context start). `resume()` after the click took 8 ms and the context was `running`.

| Setup | Quiet underruns (563 quanta, 1.5 s) | After a 100 ms main stall | Worker 5 ms slow per block | Key to sound, ctx clock |
|---|---|---|---|---|
| worker -> worklet channel, target 2048 | 0 | 18 to 21 | 0 | 45 to 53 ms |
| worker -> main -> worklet, target 2048 | 0 | 17 to 18 | 0 | 43 to 54 ms |
| worker -> worklet channel, target 8192 | 0 | 0 | 0 | 171 to 181 ms |
| worker -> main -> worklet, target 8192 | 0 | 0 | 0 | 173 to 181 ms |
| AudioBufferSourceNode, lead 60 ms, 20 ms chunks | 0 late | 1 late chunk, 39 to 41 ms late | n/a | 59 to 79 ms |
| AudioBufferSourceNode, lead 150 ms, 50 ms chunks | 0 late | 0 | n/a | 146 to 188 ms |
| AudioBufferSourceNode, lead 250 ms, 125 ms chunks | 0 late | 0 | n/a | 246 to 313 ms |

**Key to sound** is the worklet's `currentTime` at the first nonzero output sample minus `ctx.currentTime` at the press. It is the software part only: add `outputLatency` (5 ms here, a value for built-in speakers; Bluetooth is far larger) and, in a real page, the key event's own delay. It tracks the ring depth almost exactly (2048 samples = 43 ms plus a block of render and transit; 8192 = 171 ms). **So the latency floor for the worklet path is the ring depth, and the ring depth is what buys glitch immunity: the two are one dial.** The scheduled-buffer path shows the same trade (latency about equals lead plus up to one chunk).

A render that costs 5 ms per 512-sample block (about half the 10.7 ms budget) never underran, so worker speed is not the risk; main-thread stalls are.

**Wasm inside the worklet:** `new WebAssembly.Module(bytes)` and `new WebAssembly.Instance` work synchronously inside `process`'s global scope when the bytes arrive on the port (a 41 byte add module returned 5). So "the run inside the audio thread" is possible in WebKit; its constraints are that the module must be posted in (no `fetch` or `import` in the scope), and `process` must finish in 2.7 ms per quantum with no allocation.

## Fallback: scheduled AudioBufferSourceNodes

Chunks rendered in the worker, posted to main, wrapped in `AudioBuffer`s and started at an exact `ctx` time worked, with no gap at a 150 ms lead and a 50 ms chunk even through a 100 ms main-thread stall, and one 39 ms late chunk at a 60 ms lead. The cost is allocation of a buffer and node per chunk (259 per 5 s at 20 ms chunks) and a lead of at least about 150 ms to be safe, so latency is about 150 to 190 ms, the same as the worklet's safe setting. It needs no module URL at all, so **it works whenever a Worker plus AudioContext work.**

One anomaly, unexplained: in two of three runs, the first scheduled run after a worklet run found its schedule 400 to 1000 ms ahead of `ctx.currentTime` (key-to-sound read 400 and 1000 ms), though the ctx clock itself advanced in step with the performance clock (0.3 ms drift over 1.5 s). I suspect WebKit's `currentTime` lags while the graph sat idle, then catches up; the pump over-fed until it did. The run order that avoids it puts the 60 ms run first; the later runs were normal. The audio leaf must not assume `currentTime` is live after an idle graph: schedule from a fresh read, and prime with a silent source on start.

## What each answer means for hWZ0LG

| Branch | Evidence | Design |
|---|---|---|
| **Worklet everywhere** | `file://`: yes with a `data:` URL. Artifact: **not yet known** | feed the worklet from the run worker's blocks, ring of 4096 to 8192 samples; accept 90 to 180 ms of key-to-sound |
| **Scheduled buffers** | works from `file://`, and needs nothing the artifact might refuse beyond a Worker and an AudioContext | use if the artifact refuses both module URL forms; lead 150 ms, chunks 50 ms |
| **Neither** | no case yet seen | audio waits |

The likelier outcome is "worklet on `data:` or `blob:` wherever one is accepted, scheduled buffers otherwise", one audio path behind a block-pull interface (the worklet asks for a block, the scheduler asks for a block). That keeps the run worker identical in both. **Low latency (under 50 ms) from a key is only possible with a short ring, and a short ring glitches when the main thread stalls; the page should not stall the main thread (the run is in a worker already) and the ring depth should be a setting.**

## What was not tested, and where a real browser was missing

- **The published artifact: no run yet.** Everything above is `file://` in WebKit. The artifact sandbox may refuse `data:` modules, `blob:` modules, or an AudioContext start; the page reports each addModule form separately so the answer is one paste. Ben: open the URL above, click Run all, turn the volume down, paste the result block. Pressing A during a worklet run adds hand-timed keys.
- **Safari proper, Chrome, Firefox: not run.** `sleepy` is WebKit only. Chrome plays worklet port messages from the audio thread without main-thread dispatch, so finding 3 may be a WebKit trait.
- **No ears.** There was an output device (the contexts ran and `currentTime` advanced) but nobody listened, so clicks and pops below the underrun counter are unchecked. Counted underruns are quanta in which the ring was empty.
- **Key event delay** (real keyboard to JS event) is not in the key-to-sound figures; they start from the `postMessage` call.
- `outputLatency` was read once; it can change when the device does.

## Reproduce

`sleepy dom "file://$PWD/spike/audio/index.html" --click '#run' --wait-for 'js:document.getElementById("verdict").textContent.length>0' --budget 250000`, sandbox off (see `scripts/preview-spike/README.md`). The `#out` block holds the JSON.

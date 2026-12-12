# Host conformance: survey for leaf `tPzlDR` (2026-12-12)

Survey by sonnet-conform, to detail `tPzlDR` into leaves. Ben's lens (2026-12-12): a test earns its place only if it helps the agent debug a runtime environment or check correctness; otherwise it is backlogged. Ben's ruling (2026-12-09): the browser's host capabilities are guaranteed by our own tests, not by an agent double-checking in a browser ([`JeBOAg`](2026-12-09-live-page-control-design.md) was canceled).

## (a) What browser-driven tests exist

Command: `grep -rIl -E "sleepy|webkit|puppeteer|playwright|safaridriver|chrome" scripts web crates --include=*.mjs --include=*.js --include=*.md --include=*.rs --include=*.sh --include=*.ts -i`. No puppeteer or playwright anywhere; the browser is `sleepy` (a headless WebKit CLI, `sleepy --version` 0.2.0, `/opt/homebrew/bin/sleepy`) or, once, Chromium over the DevTools protocol.

| Tool | Browser | What it drives | How it reads a value back |
|---|---|---|---|
| `scripts/gpu-parity` (`prerelease/gpu-parity.prerelease.js`, in `npm run test:prerelease`) | sleepy | the real `web/gpu.js` in a page built from `web/abi.js` + `web/gpu.js` joined as `wb bundle` does; draws the GLSL `wb gpu` emits | the page writes base64 `f32` into `#result` at load; `sleepy query <url> --selector '#result'`; `wb gpu --readback <file>` compares to the interpreter at 1e-3 (`crates/bench-gpu/src/compare.rs:19`, `TOLERANCE`; `compare` at `:309`) |
| `scripts/gpu-smoke` | sleepy | `web/gpu.js` against a fixture program | `#result` holds `SMOKE PASS` |
| `scripts/slow-probe` (prerelease) | sleepy | a bundled page, drags a slider, 25 s update | the driver spawns sleepy itself, reads a JSON report |
| `scripts/page-cadence`, `view-timing`, `page-slice`, `lens-bench-shots` | sleepy | a bundled `wb bundle` page, with instrument scripts at its head (every worker post and answer logged, the workers' own times) | report files written beside the page |
| `scripts/guide-trial/check.sh` + `prerelease/sleepy.prerelease.js` | sleepy | `sleepy console` (clean console) and `sleepy shot --size 1280x800` of a leg's page | exit codes, `shot.png` |
| `scripts/canvas-limit/chrome.mjs` | Brave 159.1.101.63 (Chromium), headless, DevTools over `--remote-debugging-port` and `WebSocket` | `probe.html` (canvas size limits) | polls `Runtime.evaluate` for `#out`; not in the prerelease suite |
| `scripts/loader-e2e` | none (a fake DOM in node) | the CDN loader | says itself it cannot show CSP, CORS or the blob Worker |
| `web/test/*.mjs` | none (`fake-dom.mjs`, `fake-gl.mjs`) | the web modules against recording fakes | in-process |

Facts that shape a driver:

- `sleepy` fails inside the Bash sandbox (it launches WebKit through macOS services): run it with the sandbox off. `sleepy eval` is refused in a worktree-isolated agent, so the working pattern is "the page does its work at load and writes `#result`; the driver reads it with `sleepy query --selector`" (`scripts/gpu-parity/README.md`, `scripts/gpu-smoke/README.md` Traps). `sleepy` has `load`, `shot`, `dom`, `query`, `console`, `wire`, `eval`, `click`, `fill` (`sleepy --help`).
- Headless Brave with `--dump-dom` never exits; the DevTools route works (`scripts/canvas-limit/README.md` Traps).
- The page-side pointer probe of the live-page design (`Request::Probe`, `elementFromPoint`) is **designed, not built**: `grep -rn "elementFromPoint\|Probe" web crates/wb-abi/src` finds nothing, and `wb run --live` does not exist (`grep -n "live" crates/wb-cli/src/run.rs` finds no flag). Its transport (a local server, SSE) is also unbuilt. A conformance suite therefore cannot reuse it; it must be self-contained: the page does its work at load and writes `#result`, as gpu-parity does. That is cheaper than the design's transport and needs none of its security decisions.
- The prerelease runner picks up `**/prerelease/*.prerelease.js` (`scripts/prerelease/README.md`, js part), so a conformance file placed in `scripts/host-conformance/<capability>/prerelease/` runs with no registration. Each file skips with a printed reason where its browser is absent, as `gpu-parity` does.

## (b) Can Chrome run here?

- `ls /Applications | grep -i -E "chrome|brave|safari|chromium"` finds `Brave Browser.app` and `Safari.app`; no Google Chrome. `which chromium google-chrome` finds nothing. Brave 159.1.101.63 (`"/Applications/Brave Browser.app/Contents/MacOS/Brave Browser" --version`) is Chromium-based and counts as Chrome for checks (memory ruling "Brave counts as Chrome"). Nothing needs installing.
- Headless Brave works over DevTools with `--headless --disable-gpu --remote-debugging-port=<p> --user-data-dir=<tmp>` (`scripts/canvas-limit/chrome.mjs`). With `--disable-gpu` its WebGL is a software rasterizer, so a GPU conformance run on Chrome measures the kit against SwiftShader-class float math, not Apple's GPU; whether a headless Brave exposes a hardware WebGL2 with float readback is an open question for the GPU leaf (try `--use-angle=metal` or `--headless=new` without `--disable-gpu`). AudioContext in headless Chromium needs `--autoplay-policy=no-user-gesture-required`.
- The prerelease suite has no browser step type; a browser step is just a `*.prerelease.js` file that spawns the browser (the existing pattern). The main thread runs it once a session; subagents run only a single named prerelease file (CLAUDE.md).

## (c) Each capability's headless contract

| Capability | Headless side (the answer the browser must match) | Browser side | Tolerance |
|---|---|---|---|
| Text measurement | `wb_panel::Monospace` (`crates/wb-panel/src/measure.rs`: `SIZE` 11 px, `LINE` 15 px, `NARROW` 0.62 em, `UNKNOWN` 1 em, `EMOJI` 1.37 em; `width` at `:188`, `unmeasured` at `:200`); `wb run --layouts` (`crates/wb-core/src/headless/layouts.rs:188` `measure`, `HEADER` at `:21`) says "text widths are the monospace upper bound: a panel that fits here fits in the page"; WB007 is the code (`crates/wb-commands/src/help_codes.txt:234`) | `web/measure.js` `createMeasure` answers a `MEASURE` request with `measureText` on a 2D canvas (kerning, ligatures, letter spacing off); face from `web/host.css:112` `ui-monospace, SFMono-Regular, Menlo, Consolas, monospace` | One-sided: browser width <= `Monospace.width` for every string (the trait says "never narrower than the face draws it", `measure.rs` `Measure::width`). A browser string wider than the bound is a kit bug (a false "fits"); narrower is fine. Report the slack too |
| GPU surfaces | `wb gpu <file> --grid <n> --set ...` interpreter reference (`crates/bench-gpu/src/compare.rs`) | `web/gpu.js` in real WebGL2, already run in WebKit by `scripts/gpu-parity` | 1e-3 per component, alpha exactly 1 (`TOLERANCE`); one recorded case overrides with a reason (`scripts/gpu-parity/cases.js`). **WebKit is done; Chrome is not** |
| Audio output | `Session::pull_audio(blocks)` (`crates/wb-core/src/session_run.rs:1069`) is the one source of samples; `wb run`'s `audio` verb reads peak, RMS (dB) and strongest partial (Hz, nearest note) from the run's window (`crates/wb-core/src/headless/audio.rs:19` `read_audio`, `:27` `audio`; `expect audio=` takes `within=` in dB and cents, `:77`) | `web/audio.js`: asks for blocks, plays them through an AudioWorklet fed from a ring (`RING_SECONDS`, `WORKLET_NAME`), fallback to scheduled buffers; a context opens only after a gesture; blob: vs data: module URL by origin | Worklet path: the samples played equal the blocks pulled, bit for bit (a `f32` passthrough). Page-level: the browser's peak/RMS/pitch of the first N seconds equal `wb run`'s `audio` row within the `expect audio=` tolerances (suggest 0.5 dB, 5 cents; the leaf settles) |
| Pointer hit testing | `wb run`'s element addressing: `names` lists each element and the point a gesture aims at; `press at=<x>,<y>` and `el=` resolve through `crates/wb-core/src/headless/hit.rs:152` `under` and `addressing.rs` | the browser's `elementFromPoint` / event target, mapped to a node by `web/dom.js`'s own table | Same node key path at every sampled point; transforms the core refuses (`Entry::refusal`) are excluded, not guessed. Tolerance is in pixels at an edge: sample points at least 1 px inside a box |
| Workers and wasm instantiation | The core's answer to a fixed script: `wb run <file>` state, console and checkpoint hashes (the headless host holds both cores as `web/relay.js` does) | the bundled page boots: `web/host.js` starts the core in a blob Worker (`workerSource`, `WebAssembly.instantiate`), the AudioWorklet module loads from blob: or data: | Page boots, console clean, both cores answer, and the end state of a fixed script (the run's hash or a printed row) equals `wb run`'s. Exact |

Existing probes that show how much of each is already known: gpu-parity (WebKit GPU, 16 planted faults, 13 caught on `Apple GPU`, 2026-12-07 per its README); slow-probe (worker watchdog, WebKit); page-cadence (worker and audio pull cadence, WebKit). Nothing holds Chrome except the one canvas-size probe.

## What the suite is, then

One shared driver (a Chromium engine beside sleepy, with one calling convention: build a self-contained page, read `#result`, return console lines), and one leaf per capability that adds a page builder, a headless side and a prerelease file under its own folder. GPU is mostly built: its leaf is "run the same cases on Chrome", which is why it is the smallest.

## Decisions made

- **Self-contained pages, not the live-page transport.** Option passed over: build `JeBOAg`'s page-side transport first and drive the suite through it. Un-pick when the transport exists for another reason; the engine interface keeps the swap to one function.
- **Chrome means Brave here.** Option passed over: require Google Chrome, which is absent. Un-pick if Ben installs it; `WB_CHROME` names any Chromium-family binary.
- **Text measurement is one-sided** (browser <= bound), because the headless bound is conservative by design and `layouts` promises only "fits here, fits there".

## Backlogged by this survey

See `project/backlog.md`, 2026-12-12 entries: browsers beyond WebKit and Chromium (Firefox, iOS Safari), and audio's device layer (latency and underruns under load).

# Stage 6, first proof of concept: a native macOS window (design)

*2026-12-15, leaf `p6EXn9` (parent `2LFMpF`), by o-six (Opus). Ben, 2026-12-15: "I would love to have native macOS as the first proof of concept for Stage 6." Inputs: [the chapter 2 converge](2026-12-08-chapter-2-converge.md) (stage table, rulings 1, 11, 12, 13), [the C export design](2026-12-12-c-export-design.md), [bench-export's README](../crates/bench-export/README.md) and its Traps, [bench-c's README](../crates/bench-c/README.md), [HOST.md](../bench/HOST.md), [MODULES.md](../bench/MODULES.md) (clocks, audio), [VIEWS.md](../bench/VIEWS.md) (`image`, Controls, `to:`, `shows:`), [the ESP32 platform plan](2026-12-14-esp32-platform-plan.md), the backlog entries "Chapter 3, native-feeling apps", "native libraries", "a page loader for a native record", and `examples/photo-filter`, `examples/chip8`, `examples/reaction-diffusion`, `examples/virtual-camera`. The tasks block at the end is **not imported**: import it under `p6EXn9` (or a new stage 6 container under `2LFMpF`) once Ben has read the section below.*

> **Ruled (Ben, 2026-12-15):** a native app is a picture plus a generated Controls panel (candidate B). **No web-view shell, ever** (candidate D is dead): "We did not build an entire compiler just to recreate Electron." Be bold and ambitious: the first slice builds the picture platform and the generated Controls panel together (leaves `macos` and `controls`), not a bare picture first. Questions 2 to 5 below stand as the design recommends unless a leaf finds a reason; the audio leaf and the display decision follow the dogfood.
>
> **Ruled (Ben, 2026-12-16):** an exported app behaves as a macOS app does. It does not quit while a save dialog or alert is up, and that is not a bug to work around.

## Needs Ben's eyes

1. **A native app draws pictures and a Controls panel, not Bench's views** (question 1). The views are HTML and CSS in Bench clothing (`el(.div, .(style: "display:flex;gap:16px"))`, SVG paths): drawing them natively is building a browser engine, which is Chapter 3's question, not stage 6's. The app shows a canvas that `main.c` fills from the state, plus a panel of native controls generated from the `ui` block's **Control declarations** (sliders, toggles, buttons, key bindings, file opens), which are already semantic. This is the seed the Chapter 3 backlog entry names ("Controls are already semantic ... may be the seed"); it is the one place this design reaches toward Chapter 3. *Pick another way* if you would rather stage 6 show a bare picture only (cheaper, a poorer photo filter) or a web view (below, candidate D).
2. **The platform file is Objective-C** (`platform_macos.m`), beside generated C11 and the person's C `main.c`; one `clang` line builds all of it warning-free (checked, below). Cocoa, QuartzCore and later Metal and AudioToolbox are **system frameworks, not dependencies**: nothing is downloaded or vendored. Plain C over `objc_msgSend` was passed over as unreadable. Swift was passed over: a second compiler and a module bridge for a ~600-line file.
3. **Two product changes to the C run**, both small, both found while designing:
   - **`open` clears the whole buffer** (`c/session.c`, `memset(x->mem, 0, room)`), so a desktop app that sizes its buffer for a large photo pays for every byte up front. Measured: a 1 GiB clear takes 48 ms here and makes the whole GiB resident (spike below). Proposed: a `wb_options` flag by which the caller promises a zeroed buffer (`calloc`), and the run skips the clear. The C export design's decision 10 said "a large `malloc`ed buffer costs nothing until touched": **that does not hold for the export's `open`**; it holds for bench-c's own `bench_begin`, which clears only what the last run used.
   - **The record must log `Decode` and `Encode` outcomes** before the photo filter can be recorded natively (`open` with a record sink answers `WB_BAD_CALL` today). A full-size decode puts its pixels in the record as a blob (a 12 MP photo is 48 MB, under the record's 256 MiB blob cap).
4. **`to:` Controls are left out of the app.** A Control with `to:` writes a literal into the source (a Grip; VIEWS.md `[control.to]`), and an exported app has no source. So CHIP-8's speed and style and reaction-diffusion's feed, kill, speed and brush do not appear in the app; they are the export's constants. A Program that wants a knob in its app gives it an Event input with `shows:` (as the photo filter does). *Pick another way* if you want `to:` targets that are `Param`s to become live in the app; that is a small later leaf (the composition already writes a param slot live, `<w>_slider_<name>`).

   > **Superseded 2026-12-16:** a `to:` Control is live in the app and drawn in its panel ([the live `to:` Controls design](2026-12-16-live-to-controls-design.md); built in `LYqkV9` and `0W8pUI`). Only a target that is not live stays at its exported value.
5. **The page record loader stays parked** (your 2026-12-12 ruling). A native record replays with `wb bench play --replay` on the tree, wasm and C engines, which is the core the page links. Nothing in this stage's dogfood needs to watch a native run in the page.

Everything else below is decided here, for review, with the options passed over.

## The goal, restated

Stage 6's row: *Native window and GPU — Cocoa and Metal first; textures from `Bytes` and `Blob`; dogfood: a photo filter on a picked image (non-game), the emulator as an app.* The proof of concept is that **one Bench source, exported, becomes a Mac app a person double-clicks**, that it behaves as the page does (same state, same hashes for the same inputs at the same instants), and that an agent can debug it without a screen: a record that replays headless, a trap that says where, a screenshot from the command line. Ben's test from the ESP32 plan holds here too: what gets built must help an agent debug a runtime or check correctness, or it goes to the backlog.

## Facts this rests on (checked 2026-12-15)

- **The single-Program export already steps `.tick` and `.frame` clocks.** Each `<p>_step` is the next instant (a frame is 1/60 s; README, "Time and the clock"). What the D3 scope note refuses is **a composition's** `.tick` and `.frame` parts (`ComposeError`), plus an audio output everywhere ("has no C form yet"). photo-filter (`.frame`), chip8 (`.tick(1/60)`) and reaction-diffusion (`.frame`) are export targets today (the parity corpus, README "The parity bar"). So stage 6 adds **real-time pacing**, not clocks.
- **What reaches C** is the hooks, the state, the ports and `text`; the views and Controls do not (the foundations' section 11, quoted in the ESP32 plan's screen leaf). The header already reads one thing from the `ui` block: each Control's `///` label and a `.file` Control's `accept` list (`header/api.rs`).
- **The views are HTML and CSS.** `darkroom.bench`'s `studio` is `el(.div, .(style: "display:flex;..."))` with `.input(kind: .range)` sliders; chip8's screen is an `.svg` `path` built as a string; reaction-diffusion's is an `image` node under an `.svg` `rect` that takes a `drag` gesture.
- **Controls are semantic.** `.file(accept:)`, `.number(shows:)`, `.toggle(shows:)`, `.record()`, `.triggers(count:, keys:)`, `.buttons(keys:)`, `.choice(shows:)`. `shows:` is a **key path on the state** (`st.look.bright`), not an arbitrary lambda (VIEWS.md `[control.shows]`), so the export can read it with the accessors it already generates; nothing new needs lowering.
- **Pictures in the run**: `<p>_Bytes_data` is a pointer into the run (zero copy), valid until the next step (`wb.h`, "THE LIFETIME RULE"). photo-filter's `shown`, reaction-diffusion's `px` are RGBA `Bytes`; chip8's screen is `pixels: [bool]`, 64 by 32.
- **The record**: `pacing: "nominal"`, checkpoints a second apart; `wb_run::replay` reads pacing from the record. The page's `.frame` run is `Pacing::Display` (frames logged as inputs, catch-up capped at 1/15 s; wb-run README); a nominal record and a display record both replay on every engine.
- **Requests are synchronous slots** (`host->save`, `decode`, `encode`), performed after the step commits; the C export design (decision 5) left an asynchronous "pending" answer to stage 6.
- **bench-c's recursion is C recursion**: "the host gives the thread a stack that holds the ceiling" (bench-c README); the macOS main thread has 8 MiB.
- **The GPU path emits GLSL ES 3.00** for view-side `surface`s (bench-gpu README). There is no Metal emitter, and views are not exported.

### The spike (throwaway, not in the repo)

`/private/tmp/claude-501/s/871361986210/scratchpad/o6-spike/spike.m`, 110 lines of Objective-C: an `NSWindow` whose layer-backed view gets a `CADisplayLink` (`-[NSView displayLinkWithTarget:selector:]`, macOS 14+) at 60 Hz. Each tick fills a W by H RGBA buffer with a moving pattern (standing in for a step) and blits it by wrapping a copy as a `CGImage` and setting `layer.contents` (nearest filter). It posts a key and a click into its own event queue and times their delivery.

    clang -std=c11 -O1 -ffp-contract=off -fobjc-arc -Wall -Wextra -Werror -o spike3 unit.c spike.m -framework Cocoa -framework QuartzCore -lm
    ./spike <w> <h> <seconds>

M5 Pro, macOS 27.2.1, Apple clang 21, an external 1920x1080 display at 60 Hz, 2026-12-15:

| Size | Frame interval mean / p99 / max | Fill + blit mean / p99 | Fill alone | So blit |
|---|---|---|---|---|
| 64 x 32 | 16.666 / 17.344 / 18.357 ms | 0.043 / 0.085 ms | 0.001 ms | ~0.04 ms |
| 256 x 256 | 16.666 / 16.699 / 21.075 ms | 0.112 / 0.180 ms | 0.033 ms | ~0.08 ms |
| 1920 x 1080 | 16.666 / 16.701 / 21.499 ms | 2.158 / 2.463 ms | 0.98 ms | ~1.2 ms |
| 3840 x 2160 | 16.666 / 16.680 / 24.271 ms | 8.871 / 9.364 ms | 4.09 ms | ~4.8 ms |

No frame was missed at any size (236 or 237 frames in 4 s). A posted key and click reached `keyDown:`/`mouseDown:` 8 to 18 ms after posting, i.e. at the next turn of the run loop after the display callback: within one frame. That is the dispatch path only, not keyboard-to-screen latency, which the spike cannot measure.

**What it says.** The CPU blit is negligible up to 256 by 256 and 1.2 ms at 1080p, under a quarter of a frame here; on the M1 Air (assumed, not measured, 2 to 3 times slower; Ben's rule: more than half a budget on the M5 Pro counts as failing on the M1) 1080p stays inside 8.3 ms and 4K does not. **So a software blit serves both dogfood apps and anything to about 2 megapixels; Metal earns its place past that, or when a GPU workload runs natively** (question 4). One `clang` line compiled a C11 file and the Objective-C file together under `-Wall -Wextra -Werror` (`-std=c11` is accepted for Objective-C), and the C file alone also under `-pedantic`.

A second throwaway, `clear.c` beside it, times what `open`'s whole-buffer clear would cost an app sized for a photo: `clang -O0 -fno-builtin`, `calloc` then `memset` of 256 MiB, 1 GiB, 2 GiB: 12, 48, 96 ms, and every page resident afterward (at `-O1` the compiler deletes the `memset` after `calloc`, so the number needs `-O0 -fno-builtin`).

## Candidate architectures

**A. Picture platform with seams in `main.c` (the ESP32 shape).** `wb export c --platform macos` writes the export's folder plus a kit platform file that owns `main()`, `NSApplication`, the window, the run, its pacing, the record, file opens and save panels. The person's `main.c` implements a few seams: fill a canvas from the state after a step, turn a key or a pointer event into gives. No language change. A stranger writes `main.c` from the header, which four stage 4 legs did for the CLI.

**B. A, plus a Controls panel generated from the `ui` block's Control declarations.** The export reads each Control (kind, record type, label, `shows:`, `keys:`, `accept`) and generates native widgets and key bindings that call the generated gives: `.number` an `NSSlider` with the record's range, `.toggle` a checkbox, `.record()` a button (a field-less record) or a small form, `.choice` a pop-up, `.file` an Open menu item and a drop target, `.triggers`/`.buttons` with `keys:` a keyboard table with the page's hold rules. `main.c` keeps only the canvas and the pointer, the two things nothing declares.

**C. Native rendering of Bench's views.** Lower the `ui` block's view functions to C and write a native renderer of `Node`: HTML elements, CSS strings, SVG paths, `image`, gestures. The full page, natively.

**D. A web view shell.** A Cocoa window holding a `WKWebView` that runs the page's own view layer (`web/` and the wasm core) with the C run underneath, bridged by script messages.

**E. A Program-declared display.** The Program says what is shown, a value output of a kit picture type found by type (as `WallTime` is), or a character grid; the platform blits it with no `main.c` drawing. The ESP32 plan's screen decision names the same idea as its option (c), to be designed "with the Game Boy, so the display model is designed against two devices".

### Weighed

| | A | B | C | D | E |
|---|---|---|---|---|---|
| Serves the photo filter | the picture yes; sliders only as keys main.c invents | yes: its seven Controls become native | yes | yes | the picture only |
| Serves the emulator | yes (main.c maps keys, converts `[bool]`) | yes, keys from `.triggers(keys:)` | yes | yes | needs a framebuffer field |
| Language or kit surface added | none | none (reads declarations already in the AST) | a CSS and SVG layout engine | a native-to-JS bridge into the run worker | a display type and its rule in two places |
| Vocabulary in the core | none: main.c is the declaration | none: the kinds are the kit's, the names the workbench's | none | none | none |
| Escape-hatch risk | none | none | none | JS runs in the app (kit JS, allowed, but the app is then the page) | none |
| Cost | ~1 platform leaf | A plus one leaf | months; it is Chapter 3 | moderate, but it proves nothing native | a design, best made with two devices |
| Agent-checkable (record, shot, trap) | yes | yes | yes | harder: two engines in one app | yes |

**C** is rejected for stage 6: the views are CSS strings, and a native CSS engine is the browser. It goes back to Chapter 3 as a finding (below). **D** is rejected as the proof: it is the page in a frame, and an artifact can already be installed as a Mac app from Claude. It stays the cheapest way to "every view, natively hosted" if Ben ever wants that, and it would need its own design for the run living outside the page's worker. **E** is right in the long run and wrong first: designing a display model against one platform is what the ESP32 plan warned against, and A's `main.c` drawing teaches what the model must hold (two pictures side by side, a `[bool]` screen, a scale filter).

## Recommendation: B, built as A first

**Build A as the first leaf, then B's Controls panel as the second, and leave E as a decision for when the CoreS3's screen or the Game Boy gives it a second platform.** A alone proves the window, the clock, input, the record and the agent path on the non-game picture-and-pointer app (reaction-diffusion) and the emulator; B makes the photo filter a real app.

### Answers to the seven questions

**1. What a native app draws.** A canvas the person's `main.c` fills from the state after each step that ran, plus (leaf 2) a native Controls panel generated from Control declarations. Not Bench's views. The canvas is RGBA, its size `main.c`'s choice (and changeable, when a picture's size changes), scaled to the window with a filter `main.c` picks (nearest for an emulator, linear for a photo). Finding for Chapter 3 (to add to its backlog entry): **drawing Bench's own views natively is not enough and not feasible as they stand**, since they are HTML and CSS; a native-feeling app needs semantic nodes, and Controls are the part that already maps.

**2. The platform shape.** `--platform macos` beside `cli` and `esp32-c3` (named for the place, not the framework, so `linux` and `windows` can follow; `--platform cocoa` passed over for that reason). One Program, not a workbench (a composition takes no native record; same rule as ESP32). The folder:

    <name>.h, <name>.c, wb.h, wb_app.h, hash.*, json.*, bench_math.* and the picture files when needed (as today)
    platform_macos.m        the kit's: main(), the app, the window, the run thread, pacing, record, panels
    wb_macos.h              the seam with main.c, and the canvas, key and pointer types
    controls_<name>.m       leaf 2: the generated Controls panel and key table (regenerated each export)
    README                  the build line, the seams, the flags
    main.c                  yours: never written, left alone by a second export; the folder builds without it

The build is one line from inside the folder, as for the CLI: `cc -std=c11 -O1 -ffp-contract=off -fobjc-arc -o <name> main.c <sources> platform_macos.m -framework Cocoa -framework QuartzCore -lm`. The generated C stays warning-free C11; the platform file is Objective-C with ARC (as ESP32's platform file is gnu17 for ESP-IDF's headers). An optional `--bundle` (or a `bundle.sh` in the folder) wraps the binary as `<Name>.app` with an `Info.plist`, so it has a Dock name and takes a dropped file on its icon; a bare binary already opens a window (the spike did). Signing and notarizing for other Macs is out of scope; a locally built arm64 binary is ad-hoc signed by the linker and runs here.

**What `main.c` writes** (names are the leaf's to settle): a setup (title, canvas size, scale filter), a draw (fill the canvas from the run's state through the header's accessors), and handlers for a key no Control binds and for the pointer in canvas coordinates (down, move, up, button, modifiers), each answering the give's status. Every seam is optional (a weak default in the platform file), so the folder builds and opens a window with no `main.c`. `main.c` never sees a thread: the platform calls every seam on the run thread, between steps.

**The run thread.** The run lives on its own thread, not the main thread, for three reasons: a step that takes longer than a frame (a full-size photo decode, a save's slices) must not freeze the window; recursion needs a stack sized to the frame ceiling (bench-c), which a `pthread` can be given and the main thread cannot; and a modal save panel on the main thread must not deadlock the run. The main thread queues raw events (key, pointer, file opened, control moved); the run thread drains them through the seams and the generated gives before each step, steps, calls draw into a back canvas, and hands it over; the display link presents the newest complete canvas. This is the ESP32 platform's own shape (the run in its own task).

**3. Clocks, input and audio.** *Pacing is nominal*: T is exactly the export's grid (a frame 1/60 s, a tick its period), and the run thread steps every instant whose nominal time has passed on the wall clock since the run began, woken by the display link. Behind by more than a catch-up cap (the page's 1/15 s), it steps the cap's worth and moves its wall anchor, so the app slows rather than jumps, as the page's run does; the record says `pacing: "nominal"` and replays exactly. A `.demand` Program steps when an event arrives (`WB_IDLE` otherwise). On a 120 Hz display a `.frame` Program steps every other vsync. *Passed over:* display pacing (a frame input per vsync, T following the wall clock, as the page's `.frame` run does), which needs a frame input in the C run (`advance(run, t)`, the C export design's decision 3 "Ben would pick (b) for a real-time host"). Pick it if 120 Hz motion judders at 60 steps a second or a Program wants `dt` to follow the display. *Input*: a give made between steps is stamped by the step that takes it, as today, so no new input machinery is needed; raw events reach the run only through the seams and the generated gives. The keyboard table follows the page's hold rules (VIEWS.md `[gesture.hold]`: every down has exactly one up, a key repeat sends nothing, losing focus releases every held key). *Audio* waits for its own leaf: an audio clock paces the run from an AudioToolbox render callback that pulls blocks from a ring the run thread fills (MODULES.md `[audio.pull]`, the same as the page's AudioWorklet), and the header must first give an audio output a C form (refused today).

**4. Metal.** Software blit first: the spike says it is free at the dogfood's sizes and fine to about 2 MP on the M1. Metal (or an `IOSurface`-backed layer, the cheaper step) comes when (a) a picture past about 2 MP must redraw every frame, or (b) a Program's GPU work (today only view-side `surface`s, GLSL ES) must run natively, which needs an MSL emitter from bench-gpu's GPU LIR and is a design of its own. Textures from `Bytes` and `Blob` then follow the converge's row 15: GPU resources are view-side, never hashed, a readback a logged input. Proposed as a backlog entry, not a leaf: un-park on (a) or (b).

**5. Record and replay.** The platform streams the record to a file (`--record <path>`; a menu item "Save Run Record..." for a person), whole once the run closes, including on a trap (the run is closed so the record replays to the trap) and on quit. `wb bench play <file>.bench --replay <record>` replays it on tree, wasm and C, the page's own core; that is what "the page and the native app agree" means here, and it is testable without a screen. The photo filter's record needs leaf `picrecord` (its decodes and encodes are inputs the C record does not log yet). A page record replays natively through `--engine c`. The page loader stays parked (Ben, 2026-12-12; its un-park condition is a person watching a device's run in the page, which no leg here needs).

For agents, the platform also takes `--frames <n>` (quit after `n` steps, closing the run and the record), `--shot <path>` (write the last canvas as a PNG, through the stb writer already vendored, or ImageIO), and `--memory <bytes>`. With those an agent checks a native app's drawing and replay from a script; a leg can look at the PNG.

**A trap** shows an alert with kind, file, line, column and function (the same five fields ESP32 prints), prints them to stderr, closes the run so the record is whole, and keeps the window on the last picture. *Passed over:* quit at once (loses the picture a person would want to see) and restart in place (buries the first trap, the ESP32 plan's reason).

**Requests.** `Save` shows an `NSSavePanel` as a modal sheet; the slot stays synchronous: the run thread waits on the main thread's answer, T does not move (pacing re-anchors after the wait), and the outcome is queued as today. Cancel is `.refused(.declined)`. So the "pending" answer the C export design deferred is not needed. Decode and encode use the vendored Wuffs and stb, as the CLI does, so the native and headless pixels agree. A HEIC photo (what Photos often hands over) is `.failed` until a later leaf answers the decode slot with ImageIO, a system framework; its pixels then differ from the oracle's, which a logged decode makes harmless for replay.

**Memory.** The platform `calloc`s one large buffer (default a generous size, `--memory` to change it) and opens with the proposed zeroed-buffer flag, so only touched pages cost (leaf `zeroed`). A `memory` trap's alert names `--memory`. *Passed over:* the C export design's grow callback (decision 10's option (a), which it said Ben would pick "for an interactive app whose data size is unbounded"): it is the fuller answer, but with a zeroed `calloc`, reserving 2 GiB of address space is free on a 64-bit Mac, and the flag is ten lines. Pick the grow callback if an app must pass 4 GiB or run where address space is dear.

**6. The first apps and what each needs.**

| App | Clock | Shows | Input | Requests | Needs |
|---|---|---|---|---|---|
| **reaction-diffusion** (non-game; the first reader, leaf `macos`) | `.frame` | `px`, 256 x 256 RGBA, copied straight from `<p>_Bytes_data` | pointer drag to `paints` (`Paint { at: point2 @ grid, phase }`) in `main.c`; pause, restart, clear are `.record()` buttons (leaf 2) | none | the platform; feed, kill, speed, brush are `to:` Controls, so constants in the app |
| **photo filter** (non-game; the stage's dogfood) | `.frame` | `original` and `shown` side by side, drawn by `main.c` at the decoded size | `.file(accept: jpg, jpeg, png)` from the Open menu and a drop; three `.number(shows:)` sliders, a `.toggle(shows:)`, two `.record()` buttons (leaf 2) | Decode, Encode, Save (a save panel) | leaves `zeroed` (a full-size photo held three times), `picrecord` (its record), `controls` |
| **CHIP-8** (the emulator) | `.tick(1/60)` | `pixels: [bool]` 64 x 32, converted to RGBA by `main.c` (2,048 reads a frame) | ROM from Open or a drop; the hex pad from `.triggers(keys:)` (leaf 2; `main.c`'s key seam before that); pause, step, reset from the `Command` record | none | the platform; speed and style are `to:` Controls, so constants; BEEP stays in the state until audio |

**7. A non-game second reader for every contract.**

| Contract | First reader | Non-game second reader |
|---|---|---|
| window, canvas, nominal pacing, `--shot` | CHIP-8 | reaction-diffusion (a `.frame` simulation), and epidemic for a Program with no step (one draw, no clock) |
| pointer seam | reaction-diffusion's paint drag | lens-bench's scene (`stage_give_tap`, a demand clock: a tap wakes it) |
| key table (from `keys:`) | CHIP-8's `.triggers` | virtual camera's lens (`.buttons(keys: [[.keyA], ...])` nudges the optics) |
| Controls panel with `shows:` | photo filter | virtual camera's lens (four `.number(shows:)` sliders, one log-scaled) and sequencer-studio's `.choice(shows:)` |
| file open and drop, save panel | photo filter | csv-explorer (opens a 20 MB file; a demand clock) |
| zeroed buffer | photo filter | csv-explorer's CLI export with a 20 MB file (its `CSV_MEMORY_FILE_MAX` of 160 MiB) |
| record of picture outcomes | photo filter | bench-export's thumbnail maker (`picwire.rs`) |

## Proposed backlog entries (for the integrator)

- **Metal or an IOSurface layer for a native window** — parked: the CPU blit is ~1.2 ms at 1080p on the M5 Pro. Un-park when a native app must redraw more than about 2 MP each frame, or a Program's GPU work must run natively (then an MSL emitter from bench-gpu's GPU LIR is a design leaf).
- **Display pacing in the C run** — parked: nominal pacing replays exactly and steps a `.frame` Program every other vsync at 120 Hz. Un-park if motion judders on a ProMotion display or a Program needs `dt` to follow the display.
- **HEIC and other system codecs on macOS (ImageIO in the decode slot)** — parked until a photo filter leg or a person picks a HEIC.
- **Chapter 3 entry, add**: stage 6 found that Bench's views are HTML and CSS strings, so drawing them natively is not a stage 6 option; the native app's Controls panel is the first semantic UI built natively and is the evidence for Chapter 3's choice.

## Build plan

Order: `zeroed` and `picrecord` are independent of each other and of `macos`; `controls` follows `macos`; the photo filter waits on all three; the dogfood closes the slice. `audio` and `display` are later and carry only what is known. Each leaf lists the files it owns, its tests and its non-game second reader. Scratch timings in each leaf are measured on the M5 Pro and held to the M1 rule (more than half a budget here fails).

```yaml
tasks:
  - title: "The C run opens a zeroed buffer without clearing it"
    ref: zeroed
    desc: |
      Why: a native app (stage 6, project/2026-12-15-stage-6-native-macos-design.md) sizes one buffer for the largest picture a person may open, and `<p>_open` clears the whole of it (crates/bench-export/c/session.c, `memset(x->mem, 0, room)` in `bs_open`). Measured: a 1 GiB clear is 48 ms on an M5 Pro and leaves the whole GiB resident, so an app that reserves room for a photo pays for every byte at launch. The C export design's decision 10 claimed "a large malloc'ed buffer costs nothing until touched"; that holds for bench-c's `bench_begin`, not for the export's `open`.

      What: a `wb_options` field by which the caller says the buffer is already zero (from `calloc` or `mmap`), so `open` clears only the run object and what the snapshot and init write, not the rest. Without the field, behavior is unchanged. wb.h says what the caller promises and what breaks if the promise is false (the allocator relies on zero past what it used).

      Already decided: one caller-supplied buffer, no allocation inside the run (C export design, decision 10). The grow callback (that decision's option (a)) is passed over for now: see the design's "Memory".

      Seams: c/session.c (`bs_open`), c/wb.h (`wb_options`), the generated header's prose if it mentions the buffer, bench-export README ("The run object", "Memory"), tests/it/memory.rs and tests/it/session.rs. ESP32's platform (c/esp32/platform_esp32.c) need not change.

      Out of scope: the grow callback; the macOS platform (leaf `macos` uses the flag).

      Second reader (non-game): csv-explorer's export opening a 20 MB file in a buffer of its `CSV_MEMORY_FILE_MAX` (160 MiB), and photo-filter.
    criteria:
      - "A run opened with the flag over a calloc'd buffer agrees with an unflagged run on every step's hash and text for csv-explorer and photo-filter (a test in tests/it/session.rs or host.rs)"
      - "With the flag, open touches only the pages it writes: a test or a measured run shows the resident size after open of a 1 GiB calloc'd buffer stays near MEMORY_MIN, not 1 GiB (README, with the command)"
      - "Without the flag, behavior and the goldens are unchanged (the existing suite)"

  - title: "The C record logs Decode and Encode outcomes"
    ref: picrecord
    desc: |
      Why: the photo filter is stage 6's dogfood app, and a native run an agent cannot replay cannot be checked. Today `<p>_open` with a record sink answers WB_BAD_CALL for any Program that pushes `Decode` or `Encode` (crates/bench-export/c/session.c, `bs_open`; README "The record", "Refused"), because their outcomes are inputs the C record does not log.

      What: a Program that decodes and encodes records natively, and `wb bench play --replay` of that record reproduces its hashes on tree, wasm and c. A decoded picture's pixels and an encoded file's bytes go in `blobs` once per hash, as a save's bytes already do; the outcome's JSON is wb-run's (`Effects::input`, crates/wb-run/src/effects.rs), so the C record matches wb-run's record of the same inputs.

      Already decided: every outcome is a logged input a millisecond after its request, carries the request, and a replay performs no request (bench/HOST.md `[host.outcome]`, `[host.decode]`); the record's blobs cap is 256 MiB, past which the record ends with a note and the run goes on (README, "The record"). The `saves` leaf of the ESP32 plan did the same for `Save`: follow its pattern and tests (tests/it/record_saves.rs).

      Seams: c/record.c, c/session.c (the refusal and the outcome path), wb.h's `record` comment, README "The record", tests/it/record.rs or a new tests/it/record_pictures.rs.

      Risks: size. A full-size 12 MP decode is a 48 MB blob, held until close; state the cost in wb.h as the saves leaf did, and measure what a recorded photo-filter session of one open and one save holds.

      Second reader (non-game): the thumbnail maker of tests/it/picwire.rs, beside photo-filter.
    criteria:
      - "photo-filter recorded by the C run (open a PNG, move a slider, save) replays with wb bench play --replay on tree, wasm and c with equal hashes (a test; the CLI part may be prerelease)"
      - "The C record matches wb-run's record of the same inputs in the entries it logs, for photo-filter and the thumbnail maker (a test)"
      - "A refused and a failed decode, and a refused encode, replay as the same outcome (a test)"
      - "wb.h and the README state what a recorded decode costs, measured (with the command)"

  - title: "wb export c --platform macos: a window, a run thread, nominal pacing, a record and a shot"
    ref: macos
    desc: |
      Why: stage 6's first proof of concept (Ben, 2026-12-15) is one Bench source exported as a Mac app that behaves as the page does and that an agent can debug without a screen. This leaf builds the platform; leaf `controls` adds the generated Controls panel on top. Design, with the options passed over: project/2026-12-15-stage-6-native-macos-design.md ("Recommendation", questions 2, 3, 5).

      What: `wb export c <file> --program <name> --platform macos --out <dir>` writes the export's folder plus `platform_macos.m` (the kit's, regenerated each export: `main()`, the app, a window, the run on its own thread, pacing, the record, file opens, the save panel, traps), `wb_macos.h` (the seam with main.c) and a README with the one build line: `cc -std=c11 -O1 -ffp-contract=off -fobjc-arc -o <name> main.c <sources> platform_macos.m -framework Cocoa -framework QuartzCore -lm`. It never writes or overwrites `main.c`, and the folder builds and opens a window without one (weak defaults). The person's main.c may define: a setup (title, canvas size, scale filter), a draw (fill an RGBA canvas from the state through the header's accessors after each step that ran), and handlers for a key and for the pointer in canvas coordinates (down, move, up, button, modifiers). Every seam is called on the run thread between steps; main.c never sees a thread.

      Decided in the design (restated): one Program, not a workbench. The run lives on its own pthread with a stack that holds bench-c's frame ceiling; the main thread queues raw events, the run thread drains them through the seams before each step, steps, draws into a back canvas, and the display link (CADisplayLink from NSView, macOS 14+) presents the newest whole canvas by setting the layer's contents (software blit; the spike measured ~0.08 ms at 256x256 and ~1.2 ms at 1080p). Pacing is nominal: every instant whose nominal time has passed on the wall clock since the start, a catch-up cap of 1/15 s past which the wall anchor moves (the app slows, never skips), `.demand` stepped only when something was given; the record says `pacing: "nominal"`. A File port is offered from an Open menu item (labeled with the Control's `///` label, filtered by its `accept`) and a drop on the window; the file is held in the platform's blob table and given with the generated `give`. `Save` shows an NSSavePanel as a sheet while the run thread waits (cancel is `.refused(.declined)`); Decode and Encode use the vendored Wuffs and stb when the Program asks for them. The buffer is one `calloc` opened with leaf `zeroed`'s flag, `--memory <bytes>` to change it. A trap shows an alert with kind, file, line, column and function, prints them to stderr, closes the run (the record whole) and keeps the last picture; quitting closes the run too. Flags for agents: `--record <path>`, `--frames <n>` (quit after n steps), `--shot <path>` (the last canvas as a PNG), `--memory`.

      Already decided elsewhere: no `unsafe` and no Rust in the C build (converge, Ben's 2026-12-09 ruling); the export writes no main.c, the platform file is the kit's and regenerated (ESP32 ruling, 2026-12-14, project/2026-12-14-esp32-platform-plan.md "Ruled"); Cocoa and QuartzCore are system frameworks, not dependencies; the generated C stays warning-free C11, the platform file is Objective-C with ARC.

      Seams: crates/bench-export/src/{export,platform}.rs, a new src/macos.rs beside src/esp32.rs, a new c/macos/ (platform_macos.m, wb_macos.h, README); crates/wb-cli/src/export.rs (`--platform` takes `cli|esp32-c3` today) and the export help in wb-commands; guide/topics/native.md; bench-export README (a "The macOS folder" section beside "The ESP32-C3 folder"). Read project/agents/cli-design.md first. A name the folder already uses (`main`, `platform_macos`, `wb_macos`) is refused as the CLI refuses its own.

      Open, yours to settle and report: the seams' names and types; whether the canvas may be resized by draw (the photo filter needs it); the default buffer size; `.app` bundling now (`--bundle`) or later.

      Out of scope: the generated Controls panel and key table (leaf `controls`), audio, Metal, display pacing, ImageIO, signing and notarization, a workbench.

      Risks: (1) a reaction-diffusion step compiled to C may not fit a frame on the M1 (its oracle is 0.33 s a step in the tree interpreter; the compiled cost is unknown): measure it, and if it does not fit the app simply runs slow (nominal pacing), which the README must say. (2) A window test needs a logged-in window server: the quick tests check the folder and the build; a prerelease test opens a window for a second; `--frames`/`--shot` must also work from a test run in this session's environment (find out whether an agent's shell can open a window; if not, say so).

      Second reader (non-game): reaction-diffusion (a `.frame` 256x256 picture straight from `px`, painted by a pointer drag through main.c); CHIP-8 is the game reader (a `.tick` clock, `[bool]` pixels converted in main.c, keys through main.c's key seam until leaf `controls`).
    blockedBy: [zeroed]
    criteria:
      - "wb export c --platform macos writes the folder, refuses a workbench and a folder-file name, and never overwrites main.c (wb-cli tests)"
      - "The folder builds as printed with -Wall -Wextra -Werror added, with and without a main.c (a test)"
      - "reaction-diffusion with a main.c that draws px and maps the pointer to paints, run with --frames 300 --record --shot, writes a record that wb bench play --replay accepts on tree, wasm and c, and a PNG of the dish (a prerelease test, plus a screenshot in the leaf's report)"
      - "CHIP-8 with a ROM given from a test file and keys from main.c runs at 60 steps a second within the M1 rule, and its record replays (a measured run in the README, with the command)"
      - "A Program that traps shows kind, file, line, column and function on stderr and leaves a whole record that replays to the same trap (a test)"
      - "The README and guide/topics/native.md document the platform, the seams, the flags and the build line"

  - title: "A native Controls panel and key table generated from the ui block's Controls"
    ref: controls
    desc: |
      Why: without it, a native photo filter has no sliders and a native emulator's keys are hand-mapped in main.c. Controls are already semantic declarations (VIEWS.md `[control.kinds]`), the header already reads their labels and `accept` lists, and the page's own generated form draws them; a native form makes the photo filter a real app and is the first semantic UI built natively, which Chapter 3's choice needs as evidence (backlog, "Chapter 3, native-feeling apps"). Design: project/2026-12-15-stage-6-native-macos-design.md, candidate B and question 1.

      What: the macOS export also writes `controls_<name>.m` (regenerated each export), which the platform shows as a panel beside the canvas: a `.number` an NSSlider over its record's range (an int range steps in whole numbers, `curve: .log` honored), a `.toggle` a checkbox, a `.choice` a pop-up of the enum's members, a `.record()` of a field-less record a button and of a record with fields a small form with a Send button, a `.file` the Open menu item and drop target leaf `macos` made. `shows:` (a key path on the state, VIEWS.md `[control.shows]`) is read after every step through the generated accessors and moves the widget, as the page's form does. Controls with `keys:` (`.triggers`, `.buttons`, `.toggle`, `.number`'s up and down) become a key table in the platform, with the page's hold rules (`[gesture.hold]`: every down has exactly one up, a repeat sends nothing, losing focus releases every held key). Labels are the Controls' `///` lines. main.c's key seam then sees only keys no Control binds.

      Decided in the design: a Control with `to:` is left out (it writes a literal into the source, VIEWS.md `[control.to]`, and an app has no source); the panel says nothing about it, and the README says why. Live `Param` targets are a later leaf if Ben wants them. MIDI and gamepad bindings are out (stage 7).

      Seams: crates/bench-export/src/macos.rs and a new src/macos/controls.rs; reading the Controls goes through what wb-ui and the header already read (crates/bench-export/src/header/api.rs), not a second parser; c/macos/platform_macos.m (the panel's place and the key table's dispatch).

      Open, yours to settle: the panel's layout (beside or below the canvas; the page's `.controls` pane is the reference); how a `.record()` form spells an enum or a number field.

      Second reader (non-game): the photo filter (three `.number(shows:)`, a `.toggle(shows:)`, two `.record()` buttons, a `.file`), and virtual camera's lens Program exported alone (four `.number(shows:)` sliders, one log, and `.buttons(keys:)` nudges); CHIP-8's `.triggers(keys:)` hex pad and `Command` record are the game reader.
    blockedBy: [macos]
    criteria:
      - "The photo filter's app, given a PNG through the Open path and moved by its sliders, reaches the same hashes as wb run of the same inputs (a prerelease test driving the panel's actions through the run thread's queue, not by clicking)"
      - "A Reset moves the sliders back through shows: (a test reading the widgets' values after the step, or a screenshot in the report)"
      - "CHIP-8's hex pad plays from the keyboard with no main.c key code; a key held across a focus loss is released (tests over the key table)"
      - "The lens Program's panel and key nudges agree with wb run of the same inputs (a test)"
      - "A to: Control is absent from the panel and the README says why"

  - title: "Stage 6 first slice dogfood: the photo filter and the emulator as Mac apps, from the folder alone"
    ref: dogfood
    desc: |
      Why: each stage closes on a blind dogfood with a non-game leg (converge, "The stages"; AGENTS.md "Dogfood our own designs"). Stage 6's row: a photo filter on a picked image (non-game) and the emulator as an app.

      What: blind legs (Sonnet and a Haiku; a Qwen leg through pi-run.sh per the ledger rule) each get an exported macOS folder, its README, the header and a task, and write main.c: (a) the photo filter (draw original and result side by side, scaled), (b) CHIP-8 (draw the 64x32 screen, ROM from Open), (c) reaction-diffusion (draw px, paint with the pointer). Each leg proves its app with `--frames`, `--shot` and `--record`, and its record replays with `wb bench play --replay`. Trial metrics on every leg (tokens in and out, wb calls errored and ok, wall). Findings go in a dated doc; design changes they call for are filed, then the slice reruns if large.

      Seams: scripts/guide-trial (the harness the stage 4 dogfood used), guide/topics/native.md.
    blockedBy: [macos, controls, picrecord]
    criteria:
      - "At least one leg per app reaches a running app whose record replays and whose --shot PNG shows the right picture (the findings doc, with the PNGs)"
      - "The findings doc lists each leg's metrics and every guess a leg made about the seams, with what changed"

  - title: "Native audio on macOS: an audio clock paced by the device"
    ref: audio
    desc: |
      Why: the emulator's BEEP and any sound-making Program (an FM voice, a sonification) need sound in the native app; MODULES.md "Audio out" defines the clock and the page plays it through an AudioWorklet.

      Known: the header refuses an audio output today ("has no C form yet"), so first the export needs a C form for an `inout Mono`/`Stereo` port (the step's f32 lists) and the audio clock's grid. Then the platform pulls blocks from an AudioToolbox render callback through a ring the run thread fills, as `[audio.pull]` describes; the render callback never steps the run (it is a real-time thread). A Program with audio and a picture is paced by the audio clock, and draws from the newest state.

      Open: detail this leaf from the slice's dogfood; the ring depth and latency targets come from the DMG audio design (project/2026-12-15-dmg-audio-design.md). Second reader (non-game): a sonification of a simulation, or fm-synth's voice exported alone.
    blockedBy: [dogfood]

  - title: "Decide how a Program declares its display, against two platforms"
    ref: display
    labels: [decision]
    desc: |
      Why: in the first slice main.c draws the canvas from the state (stage 6 design, candidate A). A display the Program declares (candidate E: a value output of a kit picture type found by type, or a character grid) would let an export draw with no C written, and the ESP32 plan's screen decision (option c) and the Game Boy emitter need the same model. Designing it against one platform is what the ESP32 plan warned against.

      Options: (a) keep main.c's draw; (b) a picture value output found by type; (c) a display model a device package brings (tiles and sprites for the Game Boy, a 320x240 panel for the CoreS3). What the slice's legs drew in main.c (two pictures side by side, a [bool] screen scaled up) is the evidence.

      Waits on: the stage 6 dogfood's findings, and the CoreS3 screen decision or the Game Boy un-parking.
    blockedBy: [dogfood]
```

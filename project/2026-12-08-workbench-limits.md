# What a workbench cannot do, and what would have to be true (2026-12-08)

A thought experiment Ben asked for: which use cases are impossible in the current workbench, whether a browser bridge could close each gap, and what would have to be true to enable it. The goal is either to plan functionality or to say the limits up front in the guide and `wb help`. Facts are from the docs and code as of `34f81537`, gathered by two read-only fact-finding passes and spot-checked. A cited rule id (`[gesture.send]`) or file names each one's source. Nothing here is decided.

> **Correction (same day, after publishing four workbenches as artifacts):** the Claude.ai artifact host offers declared capabilities this doc first missed: `db` (data kept outside the page, shared rows or per person), `room` (everyone who has the page open now), `mcp` (the viewer's own connectors), `assets` (uploads), `dictation`, `tts`, beside the `downloads` and `sample` the page already uses (`describe_capabilities`, contract 0.2.109). So in an artifact, persistence, other users and some outside data are host capabilities to port, not walls. The page must declare each one it uses (`declare_capabilities`), or it does nothing.

## The short answer

The binding limits are not CPU or memory. **They are the boundary: the only things that cross into a running Program are gestures, Controls, keys, MIDI-in and gamepad. What comes out is the drawn page, sound, downloads and edits to the Program text.** There is no network, no file a person picks, no store between visits, no other user and no wall clock. That boundary is on purpose (determinism, replay, lowering to any backend), and most "impossible" cases sit on it. Two hard limits sit inside it: **pixels** (no image, canvas or texture, so no framebuffer) and **GPU** (one fragment pass, no meshes, no compute).

## The environment, constraint by constraint

| Constraint | What is true today | Source |
|---|---|---|
| CPU | Counted budgets, not time: 10M steps (loop passes plus calls), call depth 372, per call. The page's watchdog kills a worker call after 10 s. The compiled engine runs at about JS speed (0.95x on the PEG bench); the IR interpreter is about 45x slower and is the fallback when a frame's widest stack is over 800 KB. One thread per part; parts step one after another. | `crates/bench-eval/README.md`, `project/2026-12-07-page-core-design.md`, `scripts/interp-speed/README.md` |
| Memory | wasm32 linear memory (a 24 MiB stack), 10M cells per call, no cap on state size beyond that. Values are copied on assignment (`inout` is the only in-place change). **Every instant that steps hashes the whole state** (sha256 of its binary form) for replay, so per-step cost grows with state size. | `LANGUAGE.md [values.copy]`, `crates/wb-run/README.md` ("The hash") |
| Numbers and text | i32 default, u8/u16/i16/u32, f32/f64, vectors. **No 64-bit integers.** Overflow traps unless written `+%`/`+|`. Strings, `Bytes`; no regex, case mapping or locale. | `LANGUAGE.md` types table, `[str.not-included]` |
| Data in | `file` constants read **at build time** from the workbench's own files, JSON or text only (`Bytes` refused), all decoded at load. Nothing is loaded at run time. The person can type into a `.text` Control (256 characters). | `MODULES.md`, `guide/topics/data-files.md` |
| Storage | No program store. Out: downloads (an action's `.text`/`.bytes`), and edits to the Program text (Controls, Grips, `.edits`). `localStorage` holds only the dock layout, and an artifact may refuse it. | `VIEWS.md [action.gives]`, `web/host.js` |
| Drawing | Views are DOM and SVG trees diffed into patches. A closed tag set: no `canvas`, no `image` (reserved, not built). No element-count budget measured. | `VIEWS.md` |
| GPU | WebGL2, one fragment pass per `surface`, `(vec2f) -> vec4f` lowered to GLSL. No textures or samplers, no vertex or mesh input, no multipass or feedback, no compute, at most 224 vec4 uniforms. Nothing is kept frame to frame. | `MODULES.md`, `guide/topics/gpu.md` |
| Audio | Per-sample DSP in Bench, 8-96 kHz, blocks via AudioWorklet, about 50 ms latency. No sample playback, no microphone, no MIDI out. | `guide/topics/audio.md`, `MODULES.md [audio.ring]` |
| Input | Pointer gestures (send, set, bind, play, grip, drag, over, hold), Controls with `KeyboardEvent.code` keys, text and number fields, MIDI-in, gamepad. No wheel, pointer lock, clipboard, file drop, camera. Touch is unhandled beyond pointer ids. | `VIEWS.md`, `web/devices.js` |
| Time | No wall clock and no ambient randomness: `t` is exact rational run time; `Rng` is seeded per run. A Program cannot know today's date. | `LANGUAGE.md [none.list]`, `crates/wb-run/README.md` |
| Concurrency | None in the language: no async, threads or shared memory (no SharedArrayBuffer). The GPU surface is the only parallelism. | `LANGUAGE.md`, `bench-eval/README.md` |
| Network | None from a Program. **In a Claude.ai artifact, the host's CSP allows `connect-src` only to its own origin and blocks WebRTC**, so even page JS could not reach a server there. | `project/2026-12-08-claude-ai-probe-findings.md` |
| Other users | None: no sync, no server. Sharing is a published artifact or a downloaded page. | (not found) |
| Hardware | MIDI-in and gamepad only. No WebSerial, WebUSB, WebBluetooth, File System Access. | `web/devices.js` |
| Size | Page about 4.2 MB (the core gzipped inside); artifacts capped at 16 MiB, so all bundled data shares about 12 MB. | `crates/wb-bundle/README.md` |
| JS | No package may run JavaScript (`MODULES.md`); the one UI exception, `unlowered view`, is parked. The page's own host JS (`web/`) is the kit's, and feeds the core through a byte ABI. | `AGENTS.md` ruling, `VIEWS.md [ui.unlowered]` |

## The eight cases

Each one has two halves: the application itself, and **a workbench about it** (the domain's language, live views and controls). The second half is what the kit is for, and it is usually possible today.

| Case | Verdict today | What blocks it | Workbench about it, today |
|---|---|---|---|
| 3D game | **Constrained, not impossible.** Software projection to SVG (low-poly, hundreds of faces), or ray-marching a signed-distance scene in a `surface` (real 3D look, game logic in `step` at 60 Hz). | Textured meshes: no vertex input, no depth buffer, no textures, no multipass. No sprites or images. No pointer lock or wheel. | A level or physics language with live 3D views: yes. |
| Multiuser database | **Impossible.** | Other users, a server, persistence, concurrency control; in an artifact, no network at all. | A query language over a bundled dataset (a SQL-like DSL, an index explorer): yes, and a strong fit. |
| E-commerce platform | **Impossible, and out of scope.** | A server, accounts, secrets, payments, inventory shared across users. | Pricing rules, promotions, a checkout-flow simulator: yes. |
| i386 emulator | **Impractical.** An 8-bit machine (CHIP-8, 6502) is feasible in principle. | No framebuffer (no image/texture: a 320x200 screen would be 64,000 SVG rects); the ROM or disk must be a JSON list (`Bytes` refused in data files) under about 12 MB; booting an OS needs JIT-class speed; a megabytes-large RAM in state is hashed every step; no 64-bit ints for 32x32 multiply (split by hand). | An instruction-set language with a stepping debugger, registers and memory views: yes, and the timeline and replay fit it well. |
| Video editing app | **Impossible.** | No media in (no file pick, camera, decode), no image or texture path, no video out, frames far past the memory and size budgets. | An edit-decision language with a timeline over procedural frames; a color-grade shader on a generated image: yes. |
| Social media app | **Impossible, and out of scope.** | As e-commerce: server, users, accounts, network. | A feed-ranking or moderation-rules language, run over a bundled corpus with sliders on the weights: yes, and a strong fit. |
| Training an AI model | **Toy scale only.** Logistic regression or a small MLP on a few thousand bundled rows, loss plot, live learning-rate slider: feasible on the CPU within the step budget, in slices. | No GPU compute or multipass (the GPGPU trick needs render-to-texture), JSON-only data under about 12 MB, no weights kept between visits but by download or Program edit. | A model-architecture language that trains small and exports the spec: yes. |
| Arduino flashing tool | **Impossible.** | No WebSerial or WebUSB; and those are Chromium-only (no Safari, which Ben tests on); the artifact iframe likely blocks them by permissions policy (not probed). | A sketch language that simulates the board (pins as views, a serial monitor as a log) and downloads the `.ino` source: yes, via an action's `.text`. |

More cases that hit the same walls: anything needing **today's date** (a calendar, a habit tracker: no wall clock); **user files** (a CSV explorer of the person's own data: build-time data only); **photos** (no image in or out); **voice** (no microphone); **real money totals in integer cents past $21M** (i32; f64 works); **text tools** (no regex, case mapping or locale).

## A browser bridge? (question 1)

A "call into JS" bridge from Bench is ruled out as stated: **No lasting JavaScript escape hatch** (`AGENTS.md`), because agents take an escape hatch every time and package code must lower to any backend. But the kit already has a bridge that keeps both properties: **MIDI-in and gamepad.** Host JS the kit owns (`web/devices.js`) reads the device and feeds typed events through the ABI; the Program sees a declared port; every event lands in the run log, so replay and hashes hold; and `wb run` can drive the same port headless.

So the honest answer to question 1 is **yes, as kit capabilities, never as package JS**: each outside thing becomes a typed port the kit implements once on the host side, declared by the Program, logged on the way in, and simulated in `wb run`. That is consistent with the ruling and with determinism. And the place limits it:

| Where the page runs | What a host capability can reach |
|---|---|
| Opened from disk (`file://`), or hosted by us | the whole browser: files, storage, fetch (CORS permitting), WebGPU, media, Serial/USB in Chromium |
| A Claude.ai artifact | no network (CSP); storage and files only through what the host offers (`window.claude.use(...)`: the page already uses `downloads` and `sample`; Claude's artifact tooling describes an artifact database and data kept between visits: worth a probe) |
| Headless (`wb run`, the agent) | whatever the port's simulation provides: a log or a fixture |

## What would have to be true (question 2)

One design idea carries most cases: **ports for the outside world.** An input port's values enter the run log (or, for something large, its content hash plus a cached copy), so a run stays a pure function of its record. An output port is a declared effect, like a download today. Each port has a headless form for `wb run` and the agent. Ranked by what it unlocks against what it costs:

1. **File in** (pick or drop; text, JSON, bytes): user data explorers, ROMs, images, model data. Logged by content hash. Works in every place (an artifact allows a file input).
2. **Pixels out**: an `image` node fed from a `Bytes` or `[u8]` RGBA buffer in state, or a texture uploaded to a `surface`. Unlocks emulators, image processing, sprites, cellular automata at scale.
3. **Binary data files** (`Bytes` at build time): ROMs, tables, samples, without the JSON bloat.
4. **A date port**: today's date as a logged input. Calendars, schedules, anything "now".
5. **A store**: values kept between visits (localStorage on disk, the host's store in an artifact), read as logged inputs, written as effects. Single-user persistence only.
6. **GPU growth**: textures and samplers, then feedback (a surface that reads its last frame), then vertex and mesh input with depth, then compute (WebGPU). Each keeps the CPU/GPU agreement rule. Unlocks the 3D game, GPGPU training, image filters.
7. **State hashing that scales**: hash incrementally or at checkpoints, so a large state (an emulator's RAM) costs nothing per step. Needed before 2 pays off for emulators.
8. **Media and devices**: sample playback and the microphone (audio), then serial/USB (Chromium, outside artifacts). Narrow and costly; only on demand.
9. **Network fetch**: outside artifacts only, responses logged. Opens many doors and the most risk; last.

**Out of scope, to say so up front:** anything shared between users (multiuser databases, social, commerce, chat, live collaboration), anything holding secrets, accounts or payments, video at scale and training at scale. A workbench is one person's page; the right offer for those requests is the workbench *about* the domain.

## For the guide and `wb help`

A short "What a workbench can't do" block, near the top of `guide/start.md` (the first read is at its gate, so the block must displace text) and a `wb help limits` page with the table above, so an authoring agent turns "make me a social network" into "a feed-ranking workbench" instead of a broken page. Proposed wording for the guide, about 60 words:

> A workbench is one person's page. It has no network, no other users, no files the person opens, no storage between visits and no clock date; data is bundled when you build. Images, video and microphone input are out. For a request that needs those, offer the workbench *about* it: the rules, the model, the simulation.

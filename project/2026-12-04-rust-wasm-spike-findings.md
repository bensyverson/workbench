# Findings: should the kit move to Rust compiled to one wasm module?

*2026-12-04, session 45, container `Gu9g76`. Ben asked whether the parser and the rest of the kit should move to Rust for performance, and liked the idea of a single wasm block with a thin JS layer for the DOM. Four legs measured it. Every figure was taken on a machine loaded by other agents (load average 7 to 25): trust ratios and counts, not absolute milliseconds.*

> **Decided 2026-12-04 (Ben), overriding part of the recommendation below:** everything the system needs moves to one Rust core (one wasm module, one native CLI), and the JS DSL and its kit retire instead of staying. "No to porting the existing kit" was about speed, and the measurements still stand. Ben's reason is the system's shape: one implementation in one checked language. Fixing the two JS hot spots is parked, because the code they sit in retires ([backlog](backlog.md)). Ruling: [delivery decisions](2026-11-23-delivery-decisions.md), *One Rust core*.

## The short answer

**Yes to the architecture, for new code first; no to porting the existing kit now; and fix two JS hot spots first, because they are where people wait.**

- **One wasm module plus a thin JS layer works and is the right target shape.** A published artifact loads a sibling `.wasm` all three ways (streaming, fetch then compile, inline bytes: Ben opened the check page). Rust ports matched JS exactly, bit for bit on the tracer and tree for tree on the parser, and both ran 1.4 to 1.9x faster inside wasm.
- **The boundary decides the speedup.** The parser parses 1.5x faster in wasm, but handing its tree back to JS as JSON makes the whole call about 3x *slower* than JS. So the wasm must own whole pipelines (parse, check, lower, emit; step and hash) and pass only flat values across: source text and events in; diagnostics, emitted code and a display list out.
- **Today's waits are not compute a core would take.** On the four gallery workbenches the scheduler, hashing and package step code are 1 to 6% of a load and about 17% of a 0.13 ms clocked frame. 82 to 86% of grotesk's load is the render check rebuilding the whole workbench once per value a view can send (806 rebuilds), and half of each rebuild is kit/define reading a stack trace per builder call. A 10x faster core saves about 20 µs a frame. Fixing those two JS spots saves hundreds of milliseconds per load and per commit.

## What each leg found

| Leg | Result | Where |
|---|---|---|
| Artifact loads wasm (`OOTSjv`) | All three ways work, including `instantiateStreaming`, so the content type is right | [check page](https://claude.ai/artifact/18GhicK7nRG49qYvLMTnAz) |
| Tracer in Rust (`XXm4ka`) | Bit-exact on 413,364 rays once `Math.hypot` is V8's algorithm (Rust's libm `hypot` differs in the last bits); wasm 1.4 to 1.9x faster than warm JS, part of it JS's per-ray allocation; native no faster than wasm; boundary a few ns a call; 14 KB gzipped; compiled first time | `spike/rust/optics` (deleted 2026-12-04 when [the ports](2026-12-04-bench-ports-findings.md) ran the tracer in `bench-eval`; the link to its README is removed) |
| Parser in Rust (`AOdEtb`) | 426/426 real inputs identical; parse alone 1.5x faster in wasm; whole path with JSON back to JS about 3x slower; 95 KB gzipped (71 KB at `opt-level=z`) against 16 KB of JS; untuned; no borrow-checker fights, the costs were tree design, the boundary and size | `spike/rust/bench-parse` (deleted 2026-12-04 when [crates/bench-syntax](../crates/bench-syntax/README.md) became the product; its README is in git history) |
| Frame profile (`7soE7c`) | The core a port could take is 1 to 6% of a load; the waits are the render check's per-value rebuilds and kit/define's stack reading; `wb` is ~18x worse because it loads modules from `data:` URLs | [the profile](2026-12-04-frame-profile.md) |

> Correction (2026-12-04, job `sJH1SA`): the parser spike's one-line tally above hid a gap. Its 7 mismatches in 4,000 mutants were all lone UTF-16 surrogates, which a Rust string cannot hold; the product parser reads UTF-8 and the boundary owns lone surrogates. The numbers (95 KB gzipped, 3x slower with JSON back to JS) were for the spike's JSON-shaped tree and are not the product's; the product tree is a typed arena ([crates/bench-syntax](../crates/bench-syntax/README.md)).

Two findings bear on Bench itself: math functions must be ported deliberately to give the same bits (hypot already differs), as `[decide.math]` plans; and much of what "stays in JS whatever we do" today (kit/define running an author's builder JS, acorn parsing package sources) is the JavaScript DSL path that Bench modules retire.

## Recommendation

1. **Now: fix the two JS hot spots** (leaves filed under `Gu9g76`): judge a view's send values without rebuilding the workbench per value (lazily, cached by text and value, or by bounds and types first), and read builder call sites cheaply (structured call sites, or capture one only when a diagnostic needs it); and load `wb`'s modules from short URLs. These are where people wait today.
2. **Decide (Ben, leaf `2dW008`, widened): Bench's compiler and runtime as one Rust crate compiled to one wasm module**, with a thin JS layer for DOM, WebGL, events, files and Claude calls. It fits the stage 1b design pass already waiting: Bench needs its own core IR anyway (the lowering spike), and that IR, its backends and the runtime are new code with a JS reference to check against. The JS parser and the coming JS checker become that reference, as the JS kit does for each piece it hands over.
3. **Don't port the existing JS kit.** Most of it retires with the JavaScript DSL path; port what survives piece by piece, each behind a parity harness, when the Bench pipeline reaches it.
4. **Open before any wasm build lands:** the editor's text input stays on DOM text (wasm owns the text model and history); download size, measured on the first real slice (naive scaling of the parser suggests 1 to 3 MB gzipped for a whole kit, unreliable); and wasm-generating-wasm for compiled Programs.

## Options passed over

| Option | When it would be right |
|---|---|
| Port the whole kit to Rust now | if the profile had shown the core dominating load or frame time; it shows 1 to 17% |
| Stay in JS for good | if the wasm boundary could not be kept coarse, or size proved prohibitive on the first slice |
| A Rust compiler that hands trees to JS | never: the parser leg measured it 3x slower than plain JS |

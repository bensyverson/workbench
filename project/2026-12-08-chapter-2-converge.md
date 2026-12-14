# Chapter 2 converge: one design from two takes (2026-12-08)

The converge of [the brief](2026-12-08-chapter-2-brief.md)'s two takes, [fable](2026-12-09-chapter-2-design-fable.md) (Fable, high) and [opus](2026-12-09-chapter-2-design-opus.md) (Opus, xhigh), for Ben's ruling. Main thread, session 75. Where the takes agree, that is the design; where they differ, each row says which side is taken and why. Facts are the takes' (cited there, at `91f7da80`); the two I rechecked are marked.

## Where both takes agree (the design, unless Ben overrules)

1. **Capabilities are the kit's host code behind one built-in `host` package**; no package adds one; package code runs no JS (ruling 7).
2. **Four kinds**: inputs (logged events and values), effects (event outputs performed after the instant commits, never on replay, never undone by a rewind), resources, and synchronous **calls** whose results are logged (ruling 4's regex and Unicode; fable calls them oracle calls).
3. **Every capability ships with a deterministic simulator, its row in the place matrix and a dogfood, or not at all.** Headless defaults are fixed (a fixed date, an empty store, nothing picked, requests refused) and `wb run` verbs vary them.
4. **No affine or linear types.** Handles are copyable ids; a stale one gets a failure value, never a trap. A `Blob` is an immutable content handle hashed once at birth, so a 40 MB payload adds 32 bytes to a state hash.
5. **`i64` and `u64`**, written as strings in JSON past 2^53; the GPU refuses them.
6. **No catchable traps.** Outside failures are values (`fails`, `try` and `match` already exist: opus corrects the brief's premise that errors are unrecoverable).
7. **State is hashed at checkpoints, not every step**; per-step hashing stays a run option for the parity suite and tests. Replay guarantees equal state at every recorded hash and at the end, on any engine and host, when the record is portable (every blob and call result stored).
8. **C is emitted from the LIR into the same 32-bit linear memory layout**, so state bytes, hashes and the codec are shared; the interface is idiomatic (a generated header of named structs, `open`/`init`/`step`/`close`, no globals, warning-free C11, Bench names and source lines), the body mechanical and not for editing.
9. **The published artifact's declaration is computed from the Program's capability set**; v1's `8vGG9N` is built as that function over a fixed set.
10. **v1 closes first; a paper dogfood of the contract runs beside v1's tail; language changes wait for the JS kit's retirement (`r5jDw0`); the C track runs in parallel.** File in is the first real capability.

## Where they differ, and the pick

| # | Question | fable | opus | Pick | Why |
|---|---|---|---|---|---|
| 1 | How a Program declares a capability | a `host` block binding ports, with options, as the manifest | by use: a `host` type, Control kind or call; the checker derives the set | **opus, by use; both drafts go to the paper dogfood** | it cannot drift, needs no new syntax and follows `t: Time` and `inout Stereo`; options live where the use is (a Control's arguments). Fable's own fallback is to fold the block into types if legs leave options at default. The paper run decides, which is what it is for |
| 2 | Refusing up front | hard by default, `optional: true` to degrade | hard for calls and essential resources; a *Run anyway* card for inputs and effects | **opus** | every effect's outcome already has `.refused` (a declined permission is the same path), so `optional` is a fifth concept for nothing |
| 3 | File pick | a host-bound input port | a `.file` Control kind and a `drop` gesture | **opus** | a browser opens a picker only inside the person's gesture; a Control is the existing model for person-initiated input |
| 4 | Request and answer | the Program picks ids | the outcome carries its request | **opus** | no id counter for an agent to get wrong |
| 5 | Large bytes | keep the representation; `file <c>: Blob` | pack `Bytes` in the interpreters (today a 16-byte `Val` per byte, rechecked: `crates/bench-rt/src/value.rs:30`), cells per 16 bytes, `file <c>: Bytes` | **opus, plus fable's `Blob` for host payloads and both accessor sets** | the 16x is real and the budget rule matches what a byte costs |
| 6 | A trap in a long-running app | a `recover` hook in the package | checked forms (`addChecked`, `toIntChecked`) and a per-part `onTrap: .stop \| .restart \| .skip` in a workbench | **opus** | no new hook; `.skip` is fable's discard-the-instant. If a Program needs to be told, an event can carry it later |
| 7 | Persistence | a store capability: a value in, a put effect | `persist` state fields, restored at start as a logged input, written from the live end | **opus** | it is the "like UserDefaults" Ben asked for in one word. Rewind (ruling 6): a scrub writes nothing; resuming from a rewound moment is a new branch and writes that branch's value |
| 8 | Date | a value input with a declared resolution, logged on change | `WallTime` found by type; origin logged once, corrections on drift | **opus** | one log entry per run, not one per change |
| 9 | Call results in the log | appended per instant in call order | a results table keyed by hash of function, provider version and arguments | **opus** | a regex in a loop over repeated input costs one entry |
| 10 | Regex syntax | our own subset, translated per host | a checked portable dialect (leftmost-first hosts only) | **one rule: a build-time-checked subset that means the same on ECMAScript and ICU, so no translation** | both take the same position; no translation keeps patterns pasteable |
| 11 | First stage | file in (the contract's skeleton) | Bytes, pixels and checkpoints (needs no contract), then the contract with file in, date and store | **opus** | pixels ship while the contract is still being broken on paper; checkpoints and packed `Bytes` must land before a framebuffer pays off anyway |
| 12 | The C engine inside `wb` | a child process over a pipe (no `unsafe`, crash-isolated) | `dlopen` behind one `unsafe` seam | **fable, the child process (Ben's ruling)** | safer: no `unsafe`, and a crash cannot take `wb` down. Per step it costs about the same, since the state stays in the child and crosses only at checkpoints. The cost is the bridge: compiled C calls back into Rust's string primitives (`split`, `format`, …), which in a child either cross the pipe or must be ported first, so row 13's porting moves ahead of the engine. The spike times the callback cost |
| 13 | Runtime for a standalone export | a static Rust library with a C ABI first | bench-math ported to C bit-exact; bridged primitives ported into the LIR or Bench by rank; an export refuses an unported one by name | **opus** | no binary to ship per platform, and porting the bridge also speeds wasm (compiled PEG's 300x was the bridge) |
| 14 | Images headless | our own PNG decode and encode in Rust | a PNG writer for `shot`; a `png` decoder written in Bench as a kit package; JPEG a host call | **opus** | a decoder in Bench is deterministic everywhere and a showcase |
| 15 | GPU resources | not addressed | view-side, never hashed; a readback arrives as a logged input | **opus** | keeps replay whole under `[gpu.agree]`'s tolerance |
| 16 | Checkpoint cost | a checkpoint as a counted reference, hashed later (unverified) | read out as today | **fable's, as a measured follow-up** | only if checkpoint cost shows on the M1 |

## The stages

Opus's order, with fable's stage dogfoods where sharper. Each stage closes on a blind dogfood with a non-game leg (Sonnet plus a Haiku; guide-trial arms add DeepSeek and Qwen), trial metrics on every leg.

| Stage | Ships | Dogfood (non-game in bold) |
|---|---|---|
| **0. Paper, spike, probes** (beside v1's tail) | the `host` package as draft Bench in two declaration drafts (by use; a `host` block); a LIR-to-C spike on the FM voice and the optics port, run as a child process, with a bridge callback over the pipe timed; artifact probes (`<input type=file>`, `db` per person, Web MIDI, `getUserMedia`, `desktop` files) | **a CSV explorer of the person's file**, **a habit tracker (date, persist)**, **a photo filter**, a CHIP-8 machine, each on paper against both drafts |
| **1. Bytes, pixels, checkpoints** | packed `Bytes` and accessors; `file <c>: Bytes`; the `image` node; checkpoint hashing; `i64`/`u64` | **reaction-diffusion at 256²**, **an image filter over a bundled image**, CHIP-8 with a bundled ROM; within budget on the M1 Air |
| **2. The host contract: file in, date, persist** | `wb-host`; `.file` and `drop`; `WallTime`; `persist`; blob store and portable records; simulators and `wb run` verbs; the artifact declaration from the set; `json`, `csv`, `date` in Bench | the stage 0 tasks built for real, headless and in an artifact; **the habit tracker reopened the next day**; a guide-trial arm |
| **3. The C engine** (parallel from the spike) | `bench-c`, `wb-native`, `--engine c`, the parity bar on clang and gcc, arm64 and x86-64 | parity is the bar; **a headless lens sweep** and an offline FM render, timed against the IR engine |
| **4. The C export: a command-line tool** | `wb export c`; the generated schedule; the CLI platform; ported primitives; strippable budgets; a native record that replays in the page | **the CSV explorer as a CLI**; a leg writes `main.c` from the header alone |
| 5. Text calls | the results table; page providers; the native and headless probe | **a log-file analyzer** |
| 6. Native window and GPU | Cocoa and Metal first; textures from `Bytes` and `Blob` | **a photo filter on a picked image**; the emulator as an app |
| 7. Devices and streams | MIDI out; microphone as a stream (`max` is the credit, `last <n>` for a source that cannot pause); location | **a sequencer to an external synth** |
| 8. Network and others | fetch where allowed; `room`, shared `db`, `sample`, `mcp` | **a shared whiteboard in an artifact** |

Stages 0 to 2 and the spike are detailed enough to plan now; 3 and 4 after the spike; 5 to 8 each open with a "detail this stage from the last dogfood" leaf.

## Open risk for Ben

**Ruling 4 versus headless testing.** Regex and Unicode go to the host, but Rust `wb` has neither without a crate or FFI, macOS's ICU headers are not public (unverified), and Linux has ICU or PCRE2 only if installed. Headless `wb run` and the native export may be unable to run a text Program at all, and `wb run` is how an agent tests. Stage 5's probe measures it; if the gap is large, the case is a kit regex engine for the checked subset. Not needed now: text is stage 5.

> **Superseded (Ben, 2026-12-14):** regex and case mapping are kit-owned Bench packages, not host calls, and deliberately small; no other Unicode. Ruling 4 and rows 2, 9 and 10 no longer apply to text ([the stage 5 plan](2026-12-12-stage-5-text-calls-plan.md)).

## Ben's rulings (2026-12-08)

- **1, by use.** "In other languages, you don't declare 'I'm going to use host capabilities now'." The paper dogfood still sees the `host` block draft, as friction data, not as a contender.
- **7, `persist` fields.**
- **11, pixels first.** Stage 1's surface is the CPU: the `image` node draws an RGBA `Bytes` from the state on a 2D canvas, a copy per changed frame (fine at 256², not at 1080p60); GPU textures are stage 6.
- **12, the child process**, reversing the pick (row 12).

The other picks stand as the main thread's; where the other take would be right is in each take's "Decisions for the converge".

**Ben ruled (2026-12-09, after [the C spike](2026-12-09-c-spike-findings.md)): a C build is 100% emitted C, linked to the libraries it needs, with no Rust in it.** The spike's bridge (a C child calling back into bench-rt's Rust primitives over the pipe, about 20 us a call) was scaffolding, not a design. So every bridged primitive is ported into the LIR or Bench before `--engine c` ships, not only the top-ranked ones; the spike's rank sets the porting order. bench-math goes to C bit-exact (six functions done in the spike). The only outside code a C build links is a library for what the host truly answers (text calls, ruling 4; the platform's files and clock). This widens row 13 from the export to the engine, and speeds compiled wasm too.

# Chapter 2 design brief: Bench from a toy language in a browser to a credible application language (2026-12-08)

This is the brief for the chapter 2 design run: two independent takes, then a converge with Ben. It records Ben's rulings from the 2026-12-08 conversation and the open questions. Facts about today's system are in [the limits doc](2026-12-08-workbench-limits.md) (read its correction first: the Claude.ai artifact host offers `db`, `room`, `mcp`, `assets`, `dictation`, `tts`, `downloads` and `sample` as declared capabilities).

## The narrative

Bench goes from a toy language in a browser to a credible application language. Chapter 2 is a fast follow to v1, planned now.

## Ben's rulings (2026-12-08)

1. **A host interface of declared capabilities.** A Program declares what it uses, so a person knows what they can compose where, and a place (artifact, file://, a native host, headless) can refuse up front. The first set: file I/O including binary; image I/O (framebuffer, image handling); date and location; simple persistence (like localStorage or UserDefaults); GPU (backends for WebGL2, Metal and OpenGL by platform); device I/O (USB, MIDI, controllers, sound); network I/O.
2. **Events are the semantics; streams are a handle.** What a Program sees stays discrete, logged and per instant. A stream is a typed port whose chunks arrive as events with flow control; large payloads travel by handle, logged by content hash.
3. **A second backend: emit C.** The user can build on the C, and the C compiler does the optimizing. `wb` uses the environment's compiler; the compilation and link pipeline is defined per OS (host libraries per capability). Direct machine code (x86, AArch64 from LIR) stays possible later; Ben's view is that it is not a big lift with LIR. No large dependency (no wasm2c or wasmtime) to save a little time.
4. **Regex and Unicode bridge to host capabilities**, not our own. A host-versioned result is logged as an input, so replay holds; that is an accepted, declared exception to "same answer on every backend".

   > **Superseded (Ben, 2026-12-14):** text is kit-owned and small, not a host call ([the stage 5 plan](2026-12-12-stage-5-text-calls-plan.md)).

5. **Replay is guaranteed across hosts; live state transfer is not.** Capability results are logged, so a record replays with no device; a handle whose content was not stored marks the record not portable. Per-step state hashing should give way to checkpoints (it costs O(state) every step today).
6. **Rewind is something we get for free, never something we work around** (Ben, later the same day). Three tiers: determinism always (the language's semantics, and the C backend's parity oracle); recording on by default in the page and `wb run`, bounded, with content-hashed payloads, and off by default in an exported app; rewind and hash verification as dev tools (checkpoints, not every step). Rewind never un-does an effect. A design choice that bends a capability or the language to keep rewind working is the wrong choice.
7. **No lasting JavaScript escape hatch** still holds (`AGENTS.md`): capabilities are the kit's host code, never package JS.
8. **A param edit made while scrubbed back is a point on the timeline, with no warning** (Ben, 2026-12-09, leaf `34EPQi`, case VBVcUa): before the edit a scrub shows the old value, after it the new one, and the edit discards the later history like any branch. The page does not warn on such an edit; scrubbing back and changing a param is the everyday use.

## What the design must answer

- **The host interface contract.** How a capability is declared, typed and versioned; the three kinds (inputs as events, outputs as effects, resources such as GPU and framebuffer); how each place (artifact, file://, native, headless `wb run`) provides or refuses each one; how every capability is simulated headless so `wb run` and the agent can test it; how the artifact host's capabilities map in.
- **Language gaps** the capabilities and "credible" need: opaque host-owned handle types; large bytes without copy-per-assignment and per-step hashing; handle lifecycle (affine or linear typing?); 64-bit integers; recoverable errors (traps are uncatchable today); text; anything else the design finds.
- **State hashing:** checkpoints, incremental or structural hashing, or hashing only when recording, and what replay then guarantees.
- **The C backend:** from LIR or from IR; the runtime (budgets, traps, copy semantics) in C; the per-OS pipeline; how capabilities link; what "idiomatic enough to build on" means.
- **Staging:** an order that ships value early (which capability first: file in? pixels out?), what each stage's dogfood is (the repo's rule: blind legs, a non-game leg), and how it sequences against v1's remaining items (the Book pane `cAtiGX`, the guide teaching the book `ypfWEI`, the Program picker `Z6tc9c`, the trimmed gallery, the JS kit's retirement `r5jDw0`).

## For the designer

Read `AGENTS.md` (the local rulings), `project/agents/planning.md`, the limits doc, `kit/bench/LANGUAGE.md`, `kit/bench/MODULES.md` and `WORKBENCH.md` (ports, clocks, budgets), `crates/wb-run/README.md` (logs, hashing, replay), `crates/wb-abi/README.md` (the page ABI, events), `web/devices.js` (MIDI and gamepad: the precedent capability), `crates/bench-lir/README.md` and `crates/bench-wasm/README.md` (the lowering a C backend starts from), and `project/2026-12-04-rust-core-migration-plan.md`. Dig into code where a claim needs it; cite file and line.

Write one dated design doc, `project/2026-12-09-chapter-2-design-<take>.md`: the recommendation first, then each question above with the options weighed and the one chosen, the risks, what would change the choice, and a staged plan whose stages each have a dogfood. Mark every fact you did not verify. Do not edit any other file, run `job`, or commit.

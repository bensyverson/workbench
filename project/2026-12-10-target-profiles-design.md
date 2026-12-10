# Target profiles: requirements by use, targets as data, and an ESP32 platform

*2026-12-10, session 88. From Ben's question: how does the kit handle a host's CPU, GPU and memory limits beyond "it has it", and what would bring back a Game Boy target, or an ESP32? Ben agreed to the model below the same day ("Let's generalize the profile check, and plan for an ESP32 target"). The plan is the `tasks:` block at the end, imported under `UMJPBs` as stage 5; the tracker holds its current version.*

## What existed before this doc

- **What the code asks of its target, by use.** `bench_ir::needs` (`crates/bench-ir/src/needs.rs`) works out a function's `Need`s, summed through every call, each with the span of its first cause and the call chain (`via`): `f64`, `heap`, `text`, `loop`, `recursion`, `trap`, `fail`, `small-int`, `wide-int`, `float-rem`, `saturating`. It descends from the JS kit's Tier and Need (2026-11-27). **Its one consumer is the `gpu` slot check** (`bench_ir::check_gpu_slots`, codes R001 to R009, bench/MODULES.md "GPU functions"), so the GPU is a special case, not the first of several targets.
- **What the Program asks of the place it runs, by use.** wb-host's `CapabilitySet`, derived from use (`[host.by-use]`; Ben's ruling 2026-12-08: "In other languages, you don't declare 'I'm going to use host capabilities now'"), compared with each place's offer and refused up front (N026).
- **Quantities.** Run-time budgets (steps, depth, cells) counted alike by every engine; sized integers and `[<T> max <n>]` in Bench. **Nothing checks a device's limits**: the Game Boy profile's checks (S401, J040 to J042) were deleted with Draw on 2026-11-29 (backlog, "a device package").
- **Targets as platforms.** Bench foundations §11: each kind of target is a platform written once per target (clock, inputs, outputs, display model), and an export is refused naming what it lacks. Game Boy: emit LoadHigh (Ben, 2026-12-04).

## The model

**Requirements are inferred from the code; targets are declared as data.** This keeps the by-use ruling (nobody writes "needs float" in a package, so it can't drift from the code) and puts the declarative statement where it is stable: on the target, written once by the kit.

A **profile** says, for one target:

| Part | What it is | What the check does with it |
|---|---|---|
| **supplies** | the needs it runs natively | nothing |
| **emulates** | needs it runs, slowly (an `f64` in software on an ESP32-S3, any float on an ESP32-C3) | a warning naming the need, its cause and the cost |
| (anything else) | needs it lacks | a refusal naming the need, its cause, the call chain and the profile's tip |
| **limits** | quantities: state bytes, stack depth, memory, uniform slots, code size | a refusal past a hard limit; a report otherwise |
| **backend refusals** | what its emitter has no form for (R003: a core function with no GLSL form) | found by lowering, joined to the same report |
| **platform** | clock, inputs, outputs, display model, what a trap does | the export's business, not the check's |

Three refinements over the needs that exist today:

1. **Floats split finer.** A new `f32` need (any float at all) lets a target with no float hardware report it; today only `f64` is a need, because every target so far has `f32`. The 32-bit `int` that a target cannot narrow (foundations §11, the SM83) is the Game Boy's to add, not this stage's.
2. **Costly is not refused.** An ESP32 runs `f64` and 64-bit integers, slowly. Requirements alone cannot say so; `emulates` can.
3. **Limits come from bounded code.** With no heap, no recursion and capped lists, a state's size is read off the LIR layout. Worst-case time per step is measured per platform and reported; only a limit the platform states as hard refuses (the compiler toolkit's rule, [the toolkit study](2026-12-06-compiler-toolkit-study.md): correctness gates, speed is reported).

> **Corrected 2026-12-10 (leaf `SSTB3o`, as built):** a capped list is not inline in the LIR layout: every list, `max` or not, is a pointer to a heap block, so the layout gives a state's *inline* bytes only. What the limits leaf built reads off the lowering the memory a run holds once it has opened (`bench_lir::footprint`: run block, constants, the session's homes and areas, the allocator's first chunk) and refuses past a hard limit (R011); a capped list's worst case is not computed. Of the table's limits, two exist: **memory** (hard on `esp32-c3`) and **stack** (a report: the depth budget times a measured bytes a frame). "State bytes" are part of memory, not a limit of their own; code size and uniform slots are not limits yet (code runs from flash on the C3; R008 stays the GPU backend's own). The region's chunk went from 64 KiB to 4 KiB on every engine, so a small Program needs about 8 KB, not 131 KB.

**A package may promise a target, never declare a need.** A package that must keep running on a target names it in its manifest (`targets: [<profile>]`) and `wb check` holds it to that profile. That is a test the author asks for, not a requirement the author restates. The `gpu` word on a function type stays: it is that promise for one function value.

**The GPU becomes profile one.** Its R codes become the profile-neutral refusal codes (R001 is "this target has no `f64`", whichever target), with the tip from the profile, so its tests keep passing and the next target adds data, not a check.

## Why ESP32 next, then the Game Boy

The two follow-ons test different halves of the model:

> **Corrected 2026-12-10 ([the C3 spike](2026-12-10-esp32-c3-spike-findings.md)):** "about 400 KB of on-chip RAM on a C3" below is the chip's SRAM. An ESP-IDF app gets about 328 KB of heap in four regions, and a run's linear memory must fit the largest single block, 188 KB (155 KB once a 32 KB task stack exists). The spike also found the generated C builds and runs bit-exact on the C3 with no change, so no freestanding option is needed.

- **ESP32 is one emitter, C, on a second architecture.** Its profile refuses almost nothing (it has a heap, text, recursion; it emulates floats or doubles), so it tests **emulates, limits and a platform**: about 400 KB of on-chip RAM on a C3 and 512 KB on an S3 (an S3 board often adds 2 to 8 MB of PSRAM), a stack the run must fit, a clock from a timer, buttons for Controls, a small display or a serial line. It also makes stage 4's C export prove it is portable C and not desktop C.
- **The Game Boy is a second emitter (LoadHigh) with hard refusals**: no floats, an 8-bit CPU, 8 KiB of work RAM, a tile-and-sprite display. It tests the qualitative half and a display model a device package brings. It follows ESP32 (backlog, "platform exports"), once the profile, limits and platform pieces exist.

**The workbenches they must serve beyond the founding ones** (local ruling): a sensor logger (a non-game: readings in, a chart and a CSV out, sampled on a timer) and a small game, both checked against `full` and an ESP32 profile from one source.

## Decisions made here (session 88)

1. **Requirements inferred, targets as data** (above). Passed over: a `requires: float` line in a package. It is the `host` block Ben ruled against, for the same reason; it would be right only if inference missed needs authors care about, which a dogfood would show.
2. **A manifest's `targets:` is a promise checked by `wb check`.** Passed over: no promise at all (an author learns of a refusal only at export), and naming targets in source.
3. **R codes become profile-neutral; warnings for emulated needs get R010.** Passed over: a new code family per profile, which would multiply codes per target.
4. **The profiles at first: `full` (the page, wasm, the C engine: supplies everything) and `gpu`.** ESP32 profiles come with the spike's numbers, not guessed now.
> **Ruled 2026-12-10 (Ben): QEMU for the tests and a board for the dogfood; Ben has no board yet.** Recommended to him, and taken as the plan: chip option (c), an ESP32-C3 profile first under Espressif's QEMU (no float unit, so `emulates` is exercised), then an ESP32-S3 profile on an **M5Stack CoreS3** for the dogfood (ESP32-S3, 8 MB PSRAM, 16 MB flash, a 2.0" 320x240 touch screen, an IMU, a microphone and a speaker, a battery and microSD: one board that serves a sensor logger, a game, a synth and later experiments). A cheap C3 board (an ESP32-C3-DevKitM-1 or a Seeed XIAO ESP32-C3) is optional, to check QEMU against real silicon. **Amended the same day:** the CoreS3 was out of stock, so the board is the **CoreS3 Lite** (M5Stack's page, read 2026-12-10): the same ESP32-S3, 8 MB PSRAM, 16 MB flash, 2.0" 320x240 touch screen, camera, proximity sensor, IMU, magnetometer, speaker, microphones and microSD as the CoreS3; only its battery (200 mAh, not 500) and back cover differ. Passed over: the CoreS3 SE, which drops the camera, sensors and battery. **Ben ordered the CoreS3 Lite (2026-12-10).**

5. **Which ESP32, and how to test it, is Ben's** (a decision leaf): it depends on the hardware on hand and on installing ESP-IDF, a large toolchain. Recommended: an ESP32-C3 profile first (RISC-V, no float unit, so `emulates` is exercised), held to the interpreter under Espressif's QEMU in a prerelease test, a real board for the dogfood; an ESP32-S3 profile second, for displays and PSRAM.

6. **Running out of linear memory is a Bench trap, `memory`, with a site** (Ben, 2026-12-10, leaf `ORX1SS`, option a). It is raised where the allocator's chunk request gets nothing. The engines that run the LIR (its interpreter, wasm, wasmi, C) see the same addresses, so they agree. The tree-walking interpreter (bench-eval) and the IR interpreter have no memory model, so this one trap is excused from "every engine counts alike" for them, and the parity tests carry the exception. Passed over: (b) leave it an internal error that the platform reports with no site; (c) charge every allocation in cells and give cells back on free, so a budget derived from memory is sound (the biggest change, to every engine's meter).

## Plan

Imported 2026-12-10 under `UMJPBs` (Chapter 2) as stage 5, container `3suVrF`; the detail leaf `GFDgRC` is also blocked on stage 4 (`awoeat`). After import the tracker is the plan.

```yaml
tasks:
  - title: 'Stage 5: target profiles, and ESP32 as a second C platform'
    ref: stage5
    desc: |
      The kit learns to say what a target can run, by requirement and not by architecture, and proves it with a second architecture for the C export: the ESP32. The design and its decisions: project/2026-12-10-target-profiles-design.md (read it first). The Game Boy follows as a second emitter (backlog, "platform exports").
    children:
      - title: 'Target profiles: the gpu check generalized, needs printed, emulated needs warned, a manifest promise'
        ref: profiles
        desc: |
          Why: the kit's requirement inference (bench_ir::needs) has one consumer, the gpu slot check, so the GPU is a special case. The ESP32 and the Game Boy each need to be data the same check reads, not a new check (project/2026-12-10-target-profiles-design.md, "The model").

          What: a profile type in bench-ir holding a name, the needs it supplies, the needs it emulates and a tip per need it lacks; two profiles, `full` (supplies every need) and `gpu` (supplies none, as the slot check does today). The gpu slot check becomes the profile check run with `gpu` on each function value in a `gpu` place, with every existing test and code unchanged in meaning. A new `f32` need (any float). The same check over a whole Program (everything its hooks run and call; not its views, which are UI) for a named profile: `wb check --target <profile>` refuses with the R codes, warns R010 for an emulated need, and lists the profiles in its help. `wb check` prints the Program's needs on a `needs:` line beside the existing `uses:` line. A package manifest's `targets: [<profile>]` makes `wb check` run the check for each named profile on that package's functions.

          Already decided (the design doc): requirements are inferred, never written in code; the R codes become profile-neutral (R001 means the target has no f64, whichever target) with the profile's tip; R010 is a warning for an emulated need; profiles are kit data, not something a package defines. Codes and messages for the gpu case stay as they are, so bench/MODULES.md's GPU section still holds.

          Seams: crates/bench-ir/src/{needs,gpu}.rs, crates/wb-commands/src/gpu_check.rs, wb check's output (wb-host's `uses:` line for the format), the package manifest in wb-package, bench/MODULES.md ("GPU functions" codes table) and bench/WORKBENCH.md or the package spec for `targets:`. Read project/agents/cli-design.md before adding the flag.

          Out of scope: limits (state bytes, stack, memory) and any ESP32 profile: later leaves, from the spike's numbers. Bench's own `gpu` keyword stays.

          Open (builder's call, report it): which functions count as a Program's (hooks and their callees; whether `check` and `describe` count, since they run at build time); whether a promise in a manifest is checked against every exported function or only those a Program can reach.

          Serves beyond the founding examples: a sensor logger checked against `full` and, once it exists, an ESP32 profile; the lens bench's per-pixel `gpu` view is the existing case.
        criteria:
          - Every existing gpu slot test passes with codes and messages unchanged (cargo test -p bench-ir, wb-commands, wb-cli)
          - wb check --target gpu on a Program using f64, text and a while loop refuses each with its R code, span and call chain (a wb-cli test)
          - A profile that emulates a need gives an R010 warning, not an error (a bench-ir test with a test-only profile)
          - wb check prints a needs line beside the uses line (a wb-cli test), and a manifest's targets promise is checked (a test)
          - bench/MODULES.md and the package spec document profiles, --target, R010 and targets
      - title: 'Decide which ESP32, and how the kit tests on it'
        ref: decide
        labels: [decision]
        desc: |
          Why: the spike and the profile numbers depend on the chip, and testing needs either hardware or an emulator. This is Ben's: it turns on which boards he has and on installing ESP-IDF (several GB, Espressif's toolchain), which is a new dependency for the dev machine (not the repo).

          Options: (a) ESP32-C3 first: RISC-V, no float unit (exercises `emulates`), about 400 KB SRAM, supported by Espressif's QEMU; (b) ESP32-S3 first: Xtensa, f32 in hardware, 512 KB SRAM plus PSRAM on many boards, the common display boards; (c) both, C3 for tests and S3 for the dogfood. Test path: QEMU in a prerelease test (no hardware in the loop), a board for the dogfood.

          Recommended: (c), with the C3 profile first and QEMU in the prerelease suite only (memory: CI only on release). What waits: the spike.
        criteria:
          - Ben's answer recorded in the design doc's decisions, and the spike leaf edited to match
      - title: 'Spike: bench-c units on an ESP32 under QEMU'
        ref: spike
        blockedBy: [decide]
        desc: |
          Why: the ESP32 profile's numbers and the C runtime's portability are unknown, and every later ESP32 leaf depends on them. Buy the information before building.

          Question: does bench-c's emitted C (crates/bench-c: one linear memory, a Cx with a jmp_buf, runtime.c and bench_math.c) build under ESP-IDF for the chosen chip and run a sample of bench-ir's corpus as the interpreter does? Measure, per program: code size, the linear memory a run needs, the C stack depth reached, and time per call against the M5 Pro's native C; and the cost of f32 and f64 math where the chip emulates them. Record what the runtime assumes of its host (setjmp, libm, malloc, stack size, printf) and what had to change.

          What each answer changes: a clean build means the ESP32 is a platform plus a profile; a runtime that assumes desktop libc means stage 4's export must take a freestanding option first; memory well under SRAM means limits can be reports, near it means refusals.

          Effort: one session at most. Code is disposable (scripts/esp32-spike/ with a README), the finding is a dated doc in project/.
        criteria:
          - A findings doc in project/ records the build, the parity sample, the measurements with the commands that reproduce them, and the runtime's host assumptions
          - The limits and platform leaves are edited from the findings
      - title: 'Profile limits: state bytes, memory and stack, checked against an ESP32 profile'
        ref: limits
        blockedBy: [profiles, spike]
        desc: |
          Why: an ESP32 differs from `full` mostly in quantities, not in what it can run (project/2026-12-10-target-profiles-design.md, "Why ESP32 next").

          What: profiles gain limits; the check reports a Program's static state bytes (from the LIR layout), the memory a run's budgets allow, and the stack it needs, and refuses past a limit the profile states as hard. The first ESP32 profile (the chosen chip's) with the spike's numbers, supplying, emulating and limiting as measured. A warning, not a refusal, where a quantity depends on the run.

          Open: which quantities are hard and which are reports (from the spike); whether the cell and depth budgets become the profile's memory and stack limits or stay separate.

          Seams: the profiles leaf's types; bench-lir's layout; wb check's output.
        criteria:
          - wb check --target <esp32 profile> reports state bytes, memory and stack for a Program, and refuses past a hard limit (tests)
          - The ESP32 profile's numbers cite the spike's findings doc
      - title: 'Detail the ESP32 platform and its export from stage 4 and the spike'
        ref: detail
        blockedBy: [spike]
        desc: |
          Write the leaves for the ESP32 platform once stage 4's C export (awoeat: header, open/init/step/close, the CLI platform) and the spike's findings exist, and import them under this stage. What they must cover, from the design doc: an ESP-IDF project the export writes (as the Xcode template in foundations §11 does for macOS), the clock from a timer, Controls from buttons or a serial line, output to serial and, if the chosen board has one, a display, and what a trap does on the device. Keep the display choice open until a board is chosen.
        criteria:
          - The platform's leaves are imported under this stage, each passing planning.md's read-as-its-builder check
      - title: 'Stage 5 dogfood: one workbench, two targets'
        ref: dogfood
        blockedBy: [limits, detail]
        desc: |
          Why: the stage's definition of done (a blind dogfood with a non-game leg).

          What: blind legs (Sonnet plus a Haiku, per memory dogfood tiers) build a sensor logger (non-game: readings on a timer, a chart, a CSV) and a small game, each promised to `full` and the ESP32 profile in its manifest, then export it to the ESP32 and run it under QEMU or on a board. Findings record what the profile check told them, what they had to guess, and every refusal or warning they met.
        criteria:
          - A findings doc records each leg's model, friction and metrics (memory trial metrics)
          - Each leg's workbench passes wb check for both targets and runs on the ESP32 path, with its record replayed against the interpreter
```

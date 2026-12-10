# Stage 3 plan: the C engine in wb, as a child process (2026-12-09)

Leaf `mAkYmK`, session 86, main thread. Details stage 3 (`BGtA3J`) of Chapter 2 from [the C spike](2026-12-09-c-spike-findings.md) and [the converge](2026-12-08-chapter-2-converge.md) (rows 8, 12 and 13, and Ben's rulings, which bind every leaf here).

> Imported 2026-12-09 under `BGtA3J`; the tracker is the plan from then on (`job show <id>`), not the YAML below.

## What binds it

- **C is emitted from the LIR into the same 32-bit linear memory layout** (converge agreement 8), so state bytes, hashes and the codec are shared with the wasm engine.
- **The engine is a child process over a pipe**, no `unsafe`, crash-isolated (Ben's ruling on row 12).
- **A C build is 100% emitted C, linked to the libraries it needs, with no Rust in it** (Ben, 2026-12-09, after the spike). So every primitive the LIR bridges to bench-rt today is ported into the LIR or Bench before `--engine c` ships, in the spike's rank order, and bench-math goes to C bit-exact. The spike measured why: a bridged call through the pipe costs 18 to 23 us against the interpreter's 2.4, so the optics call is no faster in C than interpreted.
- **What the spike settled**: parity with the LIR interpreter is exact (2,903 calls, 0 mismatches at -O0 to -O2 and with bounds checks), except NaN sign bits at -O1 and above, which the canonical state hash already folds; `-ffp-contract=off` is required (contraction breaks bench-math and FM parity); `-O1` is the cheaper pick (as fast as -O2 on FM, compile 0.19 to 0.30 s); the pipe costs 5 to 7 us a round trip.

## Decisions made here (main thread, session 86)

1. **Porting goes first and runs in parallel with the emitter.** The emitter refuses an unported primitive by name until the ports finish; the engine leaf ships only when the corpus bridges nothing. The alternative passed over: build the engine with the bridge and port after, which builds 20 us-a-call scaffolding Ben has ruled out.
2. **When the last primitive is ported, the bridge retires** (`bench-lir`'s `Bridge`, `rt_prim`, the page core's export): memory "smaller API surface". Its tests move to the ported forms.
3. **x86-64 parity runs locally under Rosetta** (`clang -arch x86_64` on the M-series machine) and gcc where installed; the release's GitHub Actions run covers Linux (memory: CI only at release).

## The order

Ports (two leaves, a chain) and bench-math in C run beside the emitter. The engine leaf needs all three. The dogfood closes the stage.

```yaml
tasks:
  - title: "Port the hot bridged primitives into the LIR or Bench: the playground's and Lens Bench's"
    ref: port1
    desc: |
      Why: Ben ruled (2026-12-09, project/2026-12-08-chapter-2-converge.md, "Ben's rulings") that a C build is 100% emitted C with no Rust in it, so every primitive the LIR hands to bench-rt through the bridge (crates/bench-lir/README.md, "The primitive bridge") must be ported before `--engine c` ships. Porting also speeds compiled wasm today, which pays the bridge on every such call (compiled PEG's 300x was the bridge).

      What: first, an inventory: every primitive name and type combination that the lowering bridges today (`Program::prims` over the corpus, `cargo test -p bench-lir --test it lower_corpus`, and bench-rt's core table), written into crates/bench-lir/README.md as the porting list. Then port, in the spike's rank order (project/2026-12-09-c-spike-findings.md, "The rank"): `get`, `String.chars`, `String.units`, `reversed`, `chars`, `contains`, `endsWith`, `trim`, `indexed`, `trimStart`, `toF64`, `slice` of a string, `join`, `last`, `split`, and the rest of the strings family this leaf can take. Each port lowers natively in the LIR (as `startsWith`, `replace`, `units` already do in lower/str_prim.rs and str_fn.rs) or becomes a Bench body (core_bodies.bench), whichever is simpler and fast.

      Already decided: a port counts and traps exactly as bench-rt's primitive does, on every engine (bench/LANGUAGE.md [decide.budgets]: a core function's own work charges no steps, only the cells it makes). Risk: a Bench body charges steps for its loops and calls by default; a port written in Bench must not change the step count a Program sees, so find how core_bodies.bench's higher-order functions avoid charging their own work and do the same, or lower natively.

      Seams: crates/bench-lir/src/lower/ (str_fn.rs, str_prim.rs, expr_heap.rs, bridge.rs), core_bodies.bench, the parity tests across tree, IR, LIR and compiled wasm. Measure the playground's compiled step before and after (scripts/lir-counts or the method of scripts/interp-speed/README.md).
    criteria:
      - "The porting list is in crates/bench-lir/README.md, and every primitive the spike's rank names is ported, each with a parity test across the tree, IR, LIR and compiled engines including a cut-budget trap"
      - "The spike's rank (c-spike rank 400) shows the playground and Lens Bench crossing the bridge 0 times, and the playground's compiled step time before and after is recorded with its command"

  - title: "Port every remaining bridged primitive, and retire the bridge"
    ref: port2
    blockedBy: [port1]
    desc: |
      Why: the C build carries no Rust (Ben's ruling, 2026-12-09), so the porting list must reach zero before `--engine c` ships; when it does, the bridge (bench-lir's `Bridge`, the `rt_prim` import, the page core's export) has no caller and retires (memory: a smaller API surface, one mechanism not two).

      What: every primitive left on the porting list the previous leaf wrote into crates/bench-lir/README.md (`show` and `format` of floats, `toInt`, `min` of a list, `first` of a list of strings, the `Bytes` accessors beyond count, index, slice and `+`, and whatever the inventory found), ported as that leaf did, with the same rule: counts and traps as bench-rt's own. Then delete the bridge, its tests (or move them to the ported forms), and the wasm export; the lowering refuses nothing it bridged before.

      Risks: float printing (`show`, `format`, `{<x>}`) is the shortest-round-trip algorithm (bench/LANGUAGE.md [str.shortest]) and `toFixed`'s exact rounding ([str.fixed]): port an algorithm known to be exact (Ryu or Grisu with fallback) and test it against bench-rt over a large random set, since a one-digit difference breaks parity silently. The i64 commit 0a1ace23 added 64-bit printing natively in str_fn.rs: reuse it.
    criteria:
      - "`lower_corpus` reports no bridged primitive in any corpus program, and the bridge's code and the rt_prim import are gone"
      - "Float printing ported natively agrees with bench-rt on at least a million random f64 and f32 values and the edge cases, tested"

  - title: "bench-math in C, bit-exact, as the C build's math library"
    ref: cmath
    desc: |
      Why: a C build calls Bench's math functions, which must give the same bits as bench-math's Rust on every engine (crates/bench-math/README.md). The spike ported six (sin, cos, exp, sign, hypot3, fmod) from the same V8 source and found them bit-exact over 12,823 golden cases with `-ffp-contract=off`; the other eight are log, tan, atan2, pow, hypot, roundHalfUp, roundHalfAway, roundHalfEven.

      What: all fourteen `host_math` functions as one C file (or a few) in the stage's C crate (the emitter leaf names the crate; create the folder if this leaf lands first, crates/bench-c/c/), checked against crates/bench-math/tests/golden by a test that compiles and runs them with the system `cc`. Start from scripts/c-spike/c/bmath.c and the extraction script the spike used. `-ffp-contract=off` is required; record which compilers accept it (clang, gcc; MSVC has no equivalent).

      Out of scope: emitting calls to them (the emitter leaf).
    criteria:
      - "Every golden case of crates/bench-math/tests/golden gives the same bits from the C library under clang -O0, -O1 and -O2, and under gcc if installed, tested"

  - title: "bench-c: C from the verified LIR, every form, with goldens"
    ref: emit
    desc: |
      Why: the engine and the export (stage 4) both start from one emitter. The spike's (scripts/c-spike/, outside the workspace, disposable) proved the shape: C over the same 32-bit linear memory, the prelude's regions and run block, so state bytes and hashes are the wasm engine's.

      What: a workspace crate, bench-c, that turns a verified bench-lir `Program` into C11 text: every statement and operation the LIR has, including what the spike refused (`f32`, `reinterpret`, `br_table`, `hold`, `settle`, `reserve`, live params, the remaining imports), warning-free under `-Wall -Wextra`, with Bench names and source lines in comments for a reader, and a `-DBOUNDS` mode that turns an out-of-memory access into the interpreter's internal error. Goldens: emitted C for a set of small LIR programs, checked in, so a change in the output is a reviewed diff (the repo's goldens are changed by hand with a reason). A primitive still on the porting list (the port leaves) is refused by name with a NotCompiled-like error, never bridged.

      Already decided: no Rust in a C build (Ben's ruling); the emitted interface (header of named structs, open/init/step/close, no globals) is stage 4's export, but write the body so that interface can wrap it without a rewrite: no globals now.

      Seams: crates/bench-lir (read its README; it is the input), the spike's emitter as prior art. Out of scope: running it as an engine (the engine leaf), the math library (its own leaf).
    criteria:
      - "Every program of bench-lir's corpus that bridges nothing emits C that compiles warning-free under clang -std=c11 -Wall -Wextra, tested"
      - "Goldens of the emitted C for a set of small programs are checked in and tested"

  - title: "--engine c: the child-process engine, compiler discovery, and the parity bar"
    ref: engine
    blockedBy: [port2, cmath, emit]
    desc: |
      Why: compiled C runs FM's voice 70 to 100x faster than the LIR interpreter and 8 to 11x faster than wasmi (the spike); a headless sweep or an offline render becomes cheap. It is also the run path stage 4's export is tested against.

      What: `--engine c` on `wb run`, `wb play` and `wb bench`: the run builds the Program's hooks with bench-c, compiles them with the discovered compiler (`cc`, `clang` or `gcc`, a conformance check at discovery: C11, `-ffp-contract=off` accepted, a tiny program whose float and 64-bit integer results are known), caches the binary by the program's shape (as the wasm path caches), and runs it as a child process over a pipe (Ben's ruling: no `unsafe`; a crash or a hang cannot take `wb` down; a cancel kills the child). A resident session: the state lives in the child between steps and crosses the pipe only at checkpoints, where the canonical state hash is computed (converge agreement 7) and must equal the other engines'; rewind and replay restore it. Traps come back with kind and site as the other engines report them. With no compiler found, `--engine c` says so and how to install one.

      The parity bar: the engine joins the existing cross-engine parity suites (tree, IR, compiled), at -O1 by default, and passes on clang arm64 (this machine), clang x86-64 under Rosetta (`-arch x86_64`), and gcc where installed; Linux is covered by the release's Actions run (memory: CI only at release).

      Risks: the spike measured only fresh calls, not a resident session, heap-valued arguments or `inout` state; the checkpoint read-out and the codec over the pipe are new. NaN sign bits differ at -O1 and above (the canonical hash folds them; anything that reads raw bytes would not).
    criteria:
      - "The cross-engine parity suites pass with the C engine on clang arm64 and clang x86-64 (Rosetta), and gcc if installed, with the commands recorded"
      - "A run with --engine c gives the same checkpoint hashes and record as --engine wasm on FM, Lens Bench and the playground, tested"
      - "A child that crashes, hangs or traps leaves wb running with the right report, tested"

  - title: "Stage 3 dogfood: a headless lens sweep and an offline FM render on the C engine"
    ref: dogfood
    blockedBy: [engine]
    desc: |
      Why: the stage's definition of done (a blind dogfood with a non-game leg; project/dogfooding.md). Parity is the bar; the dogfood shows what the speed buys.

      What: blind legs (Sonnet plus at least one Haiku, memory dogfood-tiers) build a headless lens sweep (non-game: a parameter sweep over Lens Bench's optics, written as a Program, run with `--engine c`) and an offline FM render (a song or a patch sweep rendered to a file), each timed against the IR engine and wasm. Trial metrics on every leg.
    criteria:
      - "A findings doc records each leg's model, friction, metrics and the timings on the C, wasm and IR engines with their commands"
```

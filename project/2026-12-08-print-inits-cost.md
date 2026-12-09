# What `print_inits` costs on a compiled-engine cache hit, on the preview path

*2026-12-08, leaf `mXysUC`, by Qwen4 35B-A3B via pi (qwen77b), on `00a127ee`.*

## The question

A reviewer suspected, without measuring, that `print_inits` runs on every compiled-engine cache hit
on the page's preview path, so a program with large initializers pays a print per hit. Two things to
settle: does it run on a hit (trace, then count), and does it cost enough against the page's preview
budget to matter — measured on the FM synth and Lens Bench, the two workbenches the preview tools
serve.

## The trace (line numbers at `00a127ee`)

- `crates/bench-wasm/src/cache.rs:85` — `Compiler::find`, the cache lookup. On any entry found it
  computes `let sig = print_inits(ir);` at **`cache.rs:100`**, compares it to the module's stored
  `init_sig`, and resets the init memo when they differ. There is no way to reach a `Found::Hit`
  without this line running: the only exits before it are `Found::Absent` (no entry under the key)
  and `Found::Stuck` (the rebase failed).
- The lookup runs from `ensure_with` (`cache.rs:66`), called by `ensure` (`cache.rs:60`), which the
  compiled engine calls per run (`crates/bench-wasm/src/engine.rs:375`) and a session open calls
  once (`crates/bench-wasm/src/session.rs:153`).
- A miss also prints, once, at `cache.rs:137` (`make_under`).
- `print_inits` itself: `crates/bench-ir/src/shape.rs:98`. It prints each top-level constant's
  initializer (`Program::inits`, filled per top-level `let` with a value in
  `crates/bench-ir/src/lower/constval.rs:519`) and every function those reach, with expression
  spans. With `inits` empty it prints the empty string: the cost is an empty `String` and a
  `BTreeSet` of the params' constants.

So the suspicion is **true about the path**: every hit prints. What the path does *not* say is what
the print costs — that needed measuring.

## The measurements

Machine: Apple M5 Pro (the budget's target is an M1 Air, about half this speed — see the verdict's
threshold). A shared machine: load averages ran 3.5 to 25 through the session, so every figure
below names the load at its run, and the A/B runs interleave the two builds round by round.

### 1. The print runs on every hit, once per preview — counted

A temporary patch on `find()`/`make_under` counted the path (counters in `bench-wasm`'s
`QWEN77B_COUNTS`, read from two `#[no_mangle]` exports; **reverted in full**, `git status` clean
after). The drivers are copies of `scripts/preview-cost/{preview-cost,program-cost}.mjs` in the
scratchpad with the instance's raw exports kept, printing the counters before and after the preview
loops.

| Run | Previews | `find` calls | hits | stuck | prints | **init-print output, total bytes** | Load |
|---|---|---|---|---|---|---|---|
| Lens Bench, `node scripts/preview-cost/preview-cost.mjs --n 30` (2 sliders × 2 passes) | 120 | 144 | 144 | 0 | 144 | **0** | 13 to 17 |
| FM synth, `node scripts/preview-cost/program-cost.mjs --n 30` (2 passes) | 60 | 60 | 60 | 0 | 60 | **0** | 17 |

(`--n 30` on the FM run counts 60 previews: two passes of 30. The Lens figure is 144 lookups for 120
previews — 1.2 per preview, the surplus from the measure rounds; not chased.)

The last column is the finding: **the cached program of both workbenches prints nothing.** Their
`Program::inits` are empty — no top-level `let` with a value in the program the run worker caches —
so `print_inits` allocates an empty string per hit and the comparison is empty vs empty. The
reviewer's premise ("a program with large initializers") holds for neither workbench.

### 2. The share of a preview is unmeasurable — skip-patch A/B, interleaved

A second temporary patch deleted the `print_inits` block from `find()` entirely (the memo keeps the
module's first signature; the sliders edit only a param's literal, which no initializer reads, so
behavior is unchanged). Both builds kept as `wb_wasm.wasm` copies and run round by round:

- FM synth, 4 rounds of baseline/skip (`program-cost.mjs --n 30`, pass-1 event medians): baseline
  25.2, 24.5, 25.2, 24.1 ms; skip 24.8, 24.8, 27.9, 24.5 ms. Load 12.5 falling to 7.5. The spread
  inside each build exceeds any gap between them.
- Lens Bench, 3 rounds (`preview-cost.mjs --n 30`, fnumber pass-1): baseline 42.0, 29.4, 27.7; skip
  30.9, 29.1, 27.0 ms. Load 13 to 16. The skip is never slower; the rounds agree within 0.7 ms
  once the load settles.

**Reverted completely** after these runs.

### 3. Calibration and mutation, to read the zeros

A zero from a harness that cannot see a real cost is not a measurement. Three probes, each a
temporary patch, each reverted:

- **Calibration:** `print_shape` × 51 in `ensure_with` (which runs per lookup) moves the Lens
  fnumber preview from ~30.5 to 82.3 ms (pass 1, load 5 to 7). The harness sees a per-lookup cost
  when there is one.
- **Mutation, 200×:** `print_inits` × 200 at the hit site: no change on either workbench, preview
  or FM commit (FM commit run job 5.0 to 6.0 ms baseline vs 5.2 to 5.5 ms at 200×, `--n 5`).
  Consistent with §1: 200 prints of an empty string is still nothing.

### 4. What a large-initializer program would pay — native scaling

The premise's hypothetical, timed natively (scratch crate over the worktree's `bench-ir`,
`cargo run --release`, 2,000 timed calls each, load ~17):

| init output | `print_inits` per call |
|---|---|
| 107 B | 1.1 µs |
| 2.0 KB | 25 µs |
| 21.5 KB | 240 µs |
| 245 KB | 2.37 ms |

About 10 ns per printed byte, native; the wasm runs about 1.5× the native cost on this comparison
(the ratio the preview design measured). Extrapolating: a program whose initializers print a
quarter-megabyte would pay roughly 3 to 4 ms per hit in the wasm — under a tenth of the 34 ms
target.

## The verdict

**Not worth fixing.** The path is real — `print_inits` runs on every cache hit
(`cache.rs:100`), once per preview on both workbenches, counted — but on the FM synth and Lens
Bench the cached program has no initializers, the print emits zero bytes, and the cost is
indistinguishable from zero: no gap in 7 interleaved A/B rounds, and a 200× mutation of the call is
invisible against a calibrated harness that sees `print_shape` at 51×. The budget it would have to
live under is the 34 ms preview target ([the incremental-preview design](2026-12-07-incremental-preview-design.md),
met at about 25 ms in wasm-dev); half of that on this machine is 17 ms, and the measured share is
below 0.7 ms — under half of *that*. Even the hypothetical program with 245 KB of initializer print
would pay ~3 to 4 ms per hit, still under a tenth of the budget; it would take on the order of a
megabyte of initializer output before the print alone reached half the budget here.

If a workbench ever shows large initializer print (a `Program` whose `inits` print kilobytes), the
smallest fix is the one the brief imagined: stamp each module with a cheap digest of the program's
inits (or a per-program stamp bumped on re-parse) so a hit compares the stamp instead of printing —
one `sha256_hex` of the init consts' ids instead of the full print. Do not build it now; nothing
measured asks for it.

## Reproducing

The counters, the skip patch and the 200× patch were temporary and are reverted; to rerun:

1. `cargo build -p wb-wasm -p bench-wasm-check --target wasm32-unknown-unknown --profile wasm-dev`
   and the `wb-run` wasm_replay example, then touch the three artifacts (a fresh worktree).
2. Baseline: `node scripts/preview-cost/preview-cost.mjs --n 30` and
   `node scripts/preview-cost/program-cost.mjs --n 30` (wasm-dev default; note Lens Bench now has
   two sliders, not the three the README names — the script prints the two it finds).
3. The counter patch: in `crates/bench-wasm/src/cache.rs`, count entry into `find`, a hit, the
   Stuck exit, Absent, and `make_under`; in `find` record `print_inits(ir).len()` into an
   accumulator; expose both via `#[unsafe(no_mangle)] pub extern "C"` f64 exports (bench-wasm needs
   `#[allow(unsafe_code)]` — the workspace denies it). Drive with a copy of the preview scripts that
   keeps `inst.exports` and prints the counters before/after the loops.
4. The skip patch: delete the `let sig = print_inits(ir);` block (cache.rs:99 to 104) and the
   `init_sig` store in `make_under` (cache.rs:137); build, run interleaved rounds of both builds via
   `--wasm`, `git checkout -- crates/` after.

## Traps met (for the record, in this doc, not a README)

- **`std::time::Instant::now()` panics in wasm32-unknown-unknown** — timing inside the core cannot
  use it; count and size instead, or time from the host around whole operations.
- **A measurement patch's own counters can confuse the reading** — two `count(2)` calls on different
  paths made "stuck = 144" and "stuck = 0" both true minutes apart; give each site its own slot.
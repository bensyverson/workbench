# Handoff, session 109 (2026-12-16 evening to 2026-12-17)

Commits `0980c3b2`..`ef003ab4` (`git log 0980c3b2^..`). Everything is pushed except what is committed after this file.

## Landed

- **Dual review of the live `to:` commits** (`FFx2k5`, [report](2026-12-16-live-to-dual-review.md)): Sonnet found a stepless clocked Program turned into demand in the C export (fixed `382d1bc6`); Qwen found nothing and missed it.
- **Top-level params adjustable in an exported C app** (`wyPlxM`, `592c9905` and the review fix `dd2d9d10`): `<p>_adjust_<param>` for a stepped Program, a `params` key in the C record listing every param, a 32-param limit. Ruling: a stepless Program's params are omitted (an instant plus `init` again, as the page's text edit does, would change how an old record replays; pick it if a person wants a param slider on a stepless Program). Dual review found a mid-range constant read missed by range sampling, a param in two builder fields reading stale, an alias not listed; fixed by dependence (bench-eval `Program::param_reads`) and by `<p>_builder` reading through the param table.
- A sub-3 px `wb run` drag says it was a click (`c1a2dc74`, `YNbs0n` half B). The memory sweep takes chip8 and the loan explorer and fails on an unlisted export refusal (`6fe23cfa`, `624fb27f`; `Z63PCn` was a wrong premise: `MEMORY_MIN` is a documented lower bound).
- **macOS legs, second round** (`cxxXNS`, [findings](2026-12-16-macos-legs-rerun-findings.md)): nine blind legs (CHIP-8, reaction, a new `loan-mac` task); none casts `run`; every record replays. Two false negatives in our checks and a loan explorer example bug are filed (`coY4Fa`, `gYb5Fq`).
- **Qwen blind-leg sandbox** (`97522fe7`): `sandbox-exec` profiles `blind-strict`, `blind`, `light` in `scripts/guide-trial/sandbox/`, on by default for Qwen legs in `run.sh` (which also writes a pending ledger row); `pi-run.sh` implementation runs are unsandboxed. The opt-in `--sandbox` patch for `pi-run.sh` is NOT applied (it lives in `localmodels`; text in the s-sbx report, summarized in `scripts/guide-trial/README.md`).
- **The ambition ladder** ([plan](2026-12-16-ambition-ladder.md), [test design](2026-12-16-ambition-ladder-test-design.md) with Ben's rulings at its end, [GPU CSG research](2026-12-16-gpu-csg-research.md), [data-texture sketch](2026-12-16-data-texture-capture-sketch.md)). Probes done: a CSG interval query lowers as a `gpu` function with a by-value stack (`fpAaIn`, `crates/bench-gpu/tests/it/csg_probe.rs`; the kit change that removes the workaround is a dynamic-index `Set` in the LIR); the 224-row uniform cap is 221 items for every list shape and both test browsers sample RGBA32F (`vA4Z1F`). Phase 0 harness for rungs 1 and 2 landed (`ef003ab4`): tasks `cad` and `lens`, oracles re-derived, a leak audit, the carry diff, smoke legs. **No blind leg has run.**
- AGENTS.md: host plumbing in JS is not an escape hatch (Ben, 2026-12-16); memory note saved.
- macOS README generator text (demand `--do 0:`, handle lifetime, no drawing helpers).

## Next

1. **Decisions for Ben before the blind legs run** (from the harness report): accept the rung 2 text format and the spot-radius rule (within 5% of the uniform pupil OR the 19-ring figure); replace `tasks/lens.files/glasses.csv` with Schott's published values (N-SF8's Vd is 31.31 against 31.18; the extra densities are unchecked; a web-research agent can do it); how a leg names the doublet's glasses; whether `adapter.sh run` is automated (it must run in a Claude sandbox like a leg).
2. **Run rungs 1 and 2** (phase 1 of the design: 8 legs, at most 3 Qwen at once, Qwen under `blind-strict`), then the adapter, then read. Measure phase 1's slowest leg: the design's day estimate was dropped as unmeasured.
3. `YT6JyQ` (f32 against f64 through a Sonnar-like stack) can start once rung 2's lens data exists.
4. The dynamic-index `Set` in the GPU LIR (design leaf, not filed); data-texture capture (sketch only); a leaf for reading the device's real `MAX_FRAGMENT_UNIFORM_VECTORS` (4.5x the 224 floor on both test engines) and the unverified std140 scalar packing (up to 4x for f32 lists).
5. Small: `coY4Fa` (two check false negatives), `gYb5Fq` (loan explorer `rate` adjust), `NoTFaG` is done; `GfzvOP` (a Program's display, a decision) and `UJIVsO` (audio) are open; `VvGb5n` (the slow prerelease suite) needs a quiet machine to time.

## Ben's eyes

- The ladder decisions above. Rung 4b deliberately fires the Metal trigger (b) (ruled: "rip the band-aid"); the statistical figure for a sampled GPU picture comes when the tracer exists.
- The `to:` panel and the dish and loan explorer were seen in windows (Ben, 2026-12-16); `0W8pUI` is closed. The loan explorer reference `main.c` draws a payoff curve.
- Old worktrees `agent-abe44c949b4db838b`, `guideline`, `sonnet-scrub` under `.claude/worktrees/` predate this session and were left alone.

## Qwen (trial report)

Fourteen runs this session (`pi-ledger.py report`; the ledger is committed and pushed in `localmodels`). Strong: an unknown-cause hunt that disproved its brief's premise and a small settled batch that corrected two brief figures (13 refused Programs not 4, a third silent skip); probes with a falsifiable prediction (the CSG interval probe, the texture probe). Weak: two reviews that declared a matrix cell covered by pointing at the author's own test while Sonnet found a defect in it (so briefs now say "do not count the author's test as coverage of a cell" and name a probe matrix), and an open design (params) that hit the one-hour wrapper twice and shipped a record that would not replay and an unmeasured size claim; a Sonnet finisher caught both. The Qwen blind legs found a real example bug and drew the cleanest loan app. Briefs that worked: "falsifiable prediction before each probe", "if the premise is false, change nothing", a thin brief whose bar is what a person sees, a RESUME brief with a ruling.

## Prerelease

`npm run test:prerelease` passed at wrap-up on `ef003ab4` (js 703 s, rust 543 s, doc 24 s, exit 0; the machine was at load 27 from other work, so the times are inflated). `lEwTFu` is closed on it.

## Traps

- **A zsh array index starts at 1** → a title list built with a leading `""` shifted three leaf titles (fixed). Use a function with explicit arguments.
- **`cargo build --release -p wb-cli` fails "the core was built from other sources"** → run `scripts/release-wb/build.sh` (it builds the wasm core, then wb-cli).
- **A reviewer that counts the author's test as coverage misses the cell** → name the matrix and say "do not count the author's test".

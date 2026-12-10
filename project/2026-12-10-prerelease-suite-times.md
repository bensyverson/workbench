# The prerelease suite, 15 minutes to 2.4 (2026-12-10, leaf vBvzoe)

Ben's ask: the prerelease suite takes 15 to 20 minutes a session, run once at wrap-up; bring it under 5 minutes on the M5 Pro, keep full coverage in a release tier, and replace each sweep with its extremes plus a seeded random sample of the middle.

## Before and after

All on the M5 Pro (18 cores), other agents building at the same time (load average 11 to 13 at the start), a fresh worktree.

| Part | Before | After | Command |
|---|---|---|---|
| Rust `--ignored` tests, one binary after another | 723 s wall, 1519 s user (two red probes fail it by design: `wall_clock::a_run_slower_than_the_clock...` and bench-c's depth probe; it also ran the measuring tools) | 77 s | before: `RUSTC_BOOTSTRAP=1 cargo test --workspace --no-fail-fast -- --ignored --skip red_probe_ -Z unstable-options --report-time`; after: `node scripts/rust-tests/rust-tests.js --prerelease` (inside `npm run test:prerelease`) |
| JS prerelease files | 254 s wall (cold release builds of `wb` and the core in a fresh worktree; session 87 measured 158 s warm) | 143 s | `node scripts/suite-times/suite-times.js --prerelease`; after: part of `npm run test:prerelease` |
| doctests | about 14 s | 9 s | `cargo test --workspace --doc` |
| Whole suite | 918 s in session 87 (the three parts one after another, 07:46:50 to 08:02:08); about 990 s from the parts above | **143.7 s** (`real 143.67`; the three parts at once, bound by the JS part) | `npm run test:prerelease` (twice: 176 s with one wall-time test failing under load, then 143.7 s green) |
| Release tier, the sweeps that changed, spot-checked in full | n/a | date 13.6 s, bench-c corpus 18.5 s, parity_gen 10.4 s, bench-query offsets 31.6 s: pass | `WB_SWEEP=full cargo test -p wb-cli -p bench-c -p bench-query -p bench-ir --test it -- --ignored <names>` |

The release tier as a whole was not run (the brief caps full prerelease runs at three): the two float tests alone are about 400 s each in debug, so it is bound at about 7 minutes. A full `npm run test:release` is the first thing to run at the next release.

## Where the time went (Rust, before; `--report-time`, seconds)

| Test | s | What it is | Fate |
|---|---|---|---|
| `float_text::to_f64_of_a_million_random_texts_is_bench_evals` | 405 | a million random texts, LIR `toF64` against bench-eval | sweep: 12,000 seeded (edge list kept) |
| `float_text::show_of_a_million_random_floats_is_bench_rts` | 375 | a million random floats, LIR `show` against bench-rt | sweep: 12,000 seeded (edge list kept) |
| `mem80_drag_growth` | 159 | a 60 s drag, two kinds, in child processes, growth under 100 MiB | fixed workload: 900 frames and a quarter of the budget (growth is linear in frames), the two children side by side; 17 s |
| `live_bench_memory::a_long_drag_on_a_package_literal...` | 102 | the same drag, Versions held, budget per Version | 600 frames (the budget is a ratio per Version, so it holds at any length); 7 s |
| `timeline::seeded_rewinds_reach_the_original_hashes_long` | 48 | seeds 0..600, 0..300, 0..300 on two engines | sweep: both ends and 38 / 18 / 18 seeded per range; 3 s |
| `headless_names_run::every_example_workbenchs_names_run_as_printed` | 41 | every example workbench's names, as printed | kept: a corpus of the shipped examples, not a sweep |
| `lower_seeds::a_long_sweep_agrees_where_it_compiles` | 27 | seeds 1000..6000 | sweep: both ends and 298 seeded; 1.7 s |
| `bench-query sweep::no_offset_of_any_example_file_panics` | 24 | every byte of the example files | sweep: both ends, the bytes beside them, a seeded sixth; 5.5 s |
| `fm_synth::every_preset_exports_the_samples...` | 21 | every preset against the JS renderer's goldens | kept: a golden corpus |
| `parity_ports::peg_default_budget_gives_up_alike` | 18 | one fixed program | kept |
| `headless_stacked_addressing` (two) | 17.5, 13.8 | every element address of the piano | kept (a fixed workbench) |
| `pass_runner::every_corpus_program_the_lir_compiles...` | 17 | each corpus program after each pass | kept: under 20 s, a corpus |
| `review64_listfuzz::fuzz_admitted_list_indexes_never_trap` | 15 | seeded fuzz, fixed count | kept: already seeded and small |
| `corpus::every_corpus_program_that_bridges_nothing...` (bench-c) | 11 | the whole corpus at three flag sets | sweep: first and last program and a seeded fifth, a new draw per flag set; 4.5 s |
| `date_package::roundtrip_years_*` (ten tests) | 7 each, side by side | every day of years 1 to 9999 on four engines | sweep: 21 calendar-rule years (4, 100, 400 multiples, both ends) each with a year either side, 14 windows of 20 years (both ends and 12 seeded), 4 engines at once; 1.2 s |
| `parity_gen::a_long_sweep_agrees` | 9 | seeds 1000..6000 | sweep: both ends and 298 seeded; 0.8 s |
| about 35 more | under 9 each | | kept |

JS (before, `suite-times.js --prerelease`, sum of test times 242 s): slow-probe 122 s (a real 25 s update, dragged and released in a browser; the 10 s watchdog is the thing under test), gpu-parity 111 s (every case through the real GPU path), the guide trial's check 8.8 s, three wasm review files under 0.1 s each. None is a sweep of the kind Ben named, and each is real time in a browser: kept, run side by side with the Rust half. They are now what the suite waits on.

## Decisions

**Which `#[ignore]` runs.** Chosen: read each test's reason from the sources (`scripts/rust-tests/ignored.js`) and `--skip` every test whose reason is not `"prerelease"` (or `"release"`, below). No name prefix to remember: a red probe lands `#[ignore = "to file: ..."]` as `review.md` already says, and is out of the run with no second step. Passed over: a `red_probe_` name prefix (the old `package.json` skipped that prefix, but the two newest red probes were not named so, and the suite failed by design on both; a convention nothing enforces drifts); a hand-kept skip list (rots); `cargo test -- --ignored` with a cfg feature (rebuilds every binary). The risk: `--skip` matches substrings, so a skipped name inside a prerelease test's name would silently drop that test; the script throws on it. Tests a macro names are not seen and always run (none today is ignored for another reason).

**What the filter skips now** (`node -e 'import("./scripts/rust-tests/ignored.js").then(m => console.log(m.skipsFor(".")))'`): 12 tests (review rev88d: the first count said 11). The red probes: `probes::a_recursion_deep_inside_a_large_depth_budget...` (bench-c, sc5btn) and `wall_clock::a_run_slower_than_the_clock...` (7PoNg8), the two that failed the old run, plus `red_probe_forged_gesture_case_is_refused`, `red_probe_a_record_from_before_part_keys_replays` and `red_probe_kit_seams_frame_cases`. The measuring and timing tools: `measure`, `init_check_cost`, `a_slider_preview_costs_what_it_costs`, `an_up_at_20k_inputs...`, `rebuild_counts_print`, `rebuild_counts_drag_loop`, `timing_of_the_gates_second_check`. The old run ran the measuring tools too (about 7 s of the 723).

**Parallel.** `scripts/prerelease/prerelease.js` runs the JS files, the Rust prerelease tests (the existing all-binaries-at-once runner of the commit hook, plus its `timed_*` phase) and the doctests at the same time. Before, `package.json` ran them one after another, and the Rust tests went through `cargo test`, one binary at a time. The Rust half is CPU-bound (1519 s of CPU on 18 cores), so the order of the cuts below mattered more than the parallelism: the Rust half alone fell from 723 s to 77 s.

**The sweeps.** A new crate `wb-sweep` (`Sweep::ints`, `indices`, `count`, `rng`; the seed from the clock or `WB_SEED`, printed when the test panics; `WB_SWEEP=full` asks for every case). A sampled prerelease run is the extremes (both ends, each rule change) plus the seeded middle; the fast suite keeps its own fixed samples (they gate commits and must not flake).

| Sweep | Extremes kept | Sample | Full form kept in release? |
|---|---|---|---|
| date, years 1 to 9999 | both ends, years 4, 8, 100 to 500, 1600 to 2800, 4000, 4800, 8000, 9996, 9999 and a year either side | 12 windows of 20 years | yes: the criterion's stated sweep, 14 s with 8 runs at once |
| float text, a million each | the edge lists (`edge_f64`, `edge_f32`, the parse strings: always run) | 12,000 | yes, but it is 400 s each in debug and dominates the release run; worth it before a release because a digit-for-digit shortest-text bug hides in 1 of a million |
| bench-c corpus, three flag sets | first and last program | a fifth, a new draw per flag set | yes (18 s) |
| lower_seeds, parity_gen (5000 seeded programs each) | both ends | 298 | yes (27 s and 10 s) |
| timeline seeds | both ends of each range | 38 and 18 and 18 | yes (48 s) |
| bench-query offsets | first, second, last, one past last | a sixth of each file | yes (32 s) |
| mem80, live_bench_memory | n/a (a fixed workload) | the same drag, shorter, the budget scaled | yes: 3,600 frames |

**Not changed, with reason.** The remaining Rust prerelease tests are each under 45 s and fixed workloads (golden corpora, shipped examples, seeded fuzz with a small fixed count), not sweeps; the JS probes are real time in a browser. With the cuts above the Rust half is 77 s, below the JS half's 143 s, so cutting more would not shorten the run.

**A wall-time test now named `timed_`.** `review64_probes::a_runaway_function_pick_does_not_hold_the_worker` asserts `took < 5 s` and failed at 9 s in the first parallel run (1.2 s alone). The repo's rule (`rust-tests` README) is that such a test is named `timed_<name>`; it was not. Renamed, with `log_clone_cost::a_cc_at_20k_inputs...` (a ratio of two timings).

## Traps found

- The old `test:prerelease` ran `--skip red_probe_`, which skips only tests named so; the two newest red probes were not.
- A fresh worktree's first `test:prerelease` builds `wb` and the core in release for the JS probes (about 100 s of the 254 s).

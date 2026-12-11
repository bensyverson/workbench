# Stage 3 dogfood: a headless lens sweep and an offline FM render on the C engine

2026-12-11, leaf `x9spNy`. Four blind legs: Sonnet and Haiku, two tasks each. All four delivered correct output on the C engine, and C was the fastest engine for every one. None of them learned from the shipped docs that `--engine` exists, none found a documented way from a computation to a file, and none wrote a `language`: each wrote plain `pub fn`s, ran them with `wb bench run`, and unwrapped the JSON outside `wb`.

## Setup

- **Harness:** [guide-trial](../scripts/guide-trial/README.md), arm A, with a headless variant added for this dogfood (no page; `LEG-NOTE-headless.md`). Legs ran in Claude Code's OS sandbox with no network; they saw the assembled guide (`0.2.0+36663959`), `wb 0.2.0` (release build, sha256 `c447c256…`) and nothing else.
- **Requests:** `scripts/guide-trial/tasks/lens-sweep.md` and `fm-render.md`: plain, no syntax. The note after the request **names the engine flags** (`--engine c`, and time `ir` and `wasm`), because the guide never mentions them (K1). So these legs do not test whether a model would find the C engine.
- **Results:** `~/wb-trials/2026-12-11-stage3/` (not in the repo).

## Did the guide say `--engine c` exists?

No. `grep -rn -- '--engine' <leg>/wb/guide <leg>/wb/SETUP.md <leg>/wb/README.md` finds 0 lines, and `reference/` and the `wb help` topic pages do not name it either. Only `wb bench run --help`, `wb bench play --help` and `wb run --help` do.

## The legs

    leg                   what it built                                      check  wall s  rated  GUESS
    lens-sweep, Sonnet    crown+flint, 161x161 designs, 29.2 M rays, CSV     3/3    512     2      13
    lens-sweep, Haiku     two singlets, 80x60 designs, 441 rays each, CSV    3/3    289     3      11
    fm-render,  Sonnet    15 patches, 121 s WAV                              3/3    242     2      11
    fm-render,  Haiku     12 patches, 120 s WAV                              3/3    316     3      12

Trial metrics (`scripts/guide-trial/tally.sh ~/wb-trials/2026-12-11-stage3`; columns as in its README). Sonnet lens's wall includes its own 337 s IR timing.

    leg                   in          ctx       out      wb-err  wb-ok  err%
    lens-sweep, Sonnet      939,451    86,302   20,486   2       5      29%
    lens-sweep, Haiku     2,536,798   132,090   54,378   2       8      20%
    fm-render,  Sonnet      782,901    73,933   16,436   1       7      13%
    fm-render,  Haiku     3,681,399   174,439   53,469   1      11       8%

`check` is the headless check: each `.bench` passes `wb bench check`, and `run.sh` and `REPORT.md` exist.

### What I verified

- **Reproduction.** Each `run.sh` (read first, then run in a fresh copy with an empty `WB_C_CACHE`) remade its leg's files byte for byte.
- **Engines agree.** For each work, `c`, `wasm`, `ir` and `tree` printed byte-identical output.
- **Lens, Haiku.** My own Python trace of the lens its report describes matches 51 sampled rows (RMS within 5e-7 mm, focus within 5e-5 mm). Its best design is on a corner of its grid; the report says so.
- **Lens, Sonnet.** My own trace (different intersection code) matches 21 rows including the best (RMS within 5e-5 um). Its best sits on the smallest gap it swept; the report says so.
- **FM, both.** Headers, 44.1 kHz 16-bit mono, 121.0 s and 120.0 s, no clipping, level and spectrum change patch by patch, and the strongest low partials are the phrase's notes. **Nobody has listened to either.** Haiku's highest-index patches have spectral centroids near 9.7 kHz and probably alias.

## Timings

Apple M5 Pro (18 cores), Apple clang 21. Other agents were building during the session, so each run records the 1-minute load before it. The figures are the median of a quiet pass (load 2 to 4) unless marked.

    work (seconds, wall)   C cold   C warm   wasm    IR       tree    quiet runs: c-cold/c/wasm/ir/tree
    lens-sweep, Haiku      0.50     0.20     1.52    29.8     14.6    3/5/5/3/3
    lens-sweep, Sonnet     3.40     2.69     12.85   400**    168     3/5/3/1/1

    fm-render,  Haiku      1.30     0.98     1.76    12.4     6.2     3/5/3/3/3
    fm-render,  Sonnet     1.66*    1.30*    2.86*   26.2*    12.7    3/5/5/3/3

`*` from the second pass, load 3 to 4. `**` one run while load rose from 3 to 23, so high; the leg's own run gave 337 s and a run at load 11 gave 495 s.

Commands, in the leg's folder, with `<engine>` one of `c`, `wasm`, `ir`, `tree` and `WB_C_CACHE` a new empty folder ("cold" empties it before each run):

    bin/wb.bin bench run lens_sweep.bench sweep '[80, 60, 25]' --steps 10000000000 --cells 1000000000 --engine <engine>
    bin/wb.bin bench run lens.bench sweep '[161, 161]' --steps 100000000000 --cells 1000000000 --engine <engine>
    bin/wb.bin bench run fm-sweep.bench wav '[]' --steps 40000000 --engine <engine>
    bin/wb.bin bench run fm.bench render --steps 4000000000 --cells 100000000 --engine <engine>

stdout went to a file and the time covers the whole process (check, lower or compile, run, print JSON).

Read these with care:

- **`wasm` here is wasmi, a wasm interpreter** ([bench-wasmi](../crates/bench-wasmi/README.md)), not the page's V8, which its README puts 6 to 14 times faster. These legs do not measure C against the browser.
- **The IR interpreter was the slowest engine on all four**, 2 to 2.4 times the tree walker's time. A request to "time against IR" compares C with the worst case; the default a user gets is `tree`.
- Under load the same runs took up to 2.5 times longer (IR, lens Haiku: 29.5 to 65.7 s across loads 3 to 22).
- The legs' own timings agree in order: C 0.22 / 2.67 / 1.0 / 1.16 s warm; wasm 1.67 / 12.86 / 1.8 / 2.84; IR 30.9 / 336.7 / 12.6 / 24.3.

What the speed buys: with C, a 25,921-design sweep or two minutes of audio takes 1 to 3 s, so a person can change a number and run again. With the default engine the same take 6 s to minutes.

## What helped

- **The error for an unwritable cache.** All four legs hit it, and all four fixed it from the message (`Set WB_C_CACHE to a folder you can write`) without help.
- **The language.** All four sources checked with little or no iteration; both lens legs wrote correct vector ray tracing in `vec3`, and both FM legs wrote a WAV header with `Bytes` and `setU32le`.
- **Budget traps** named the limit and the leg raised `--steps`.
- **Identical results across engines**, which both Sonnet and Haiku used as their own correctness check.

## Friction, as the legs reported it

- No page or section on computing something and writing a file. All four said so. `start.md` begins "Write the Program first", and all four, with no page to make, wrote functions instead.
- The only documented WAV export is a page action (`reference/VIEWS.md`). No leg found that a `step`'s `Save` plus `wb run --out` writes a file headlessly, although Sonnet's FM leg read `host.md`.
- `wb bench run` prints a `String` as one escaped JSON string and `Bytes` as a JSON array (Sonnet FM: 10.7 MB of audio became 37 MB of text). Each leg needed `jq` or `python3` to get its file.
- The default budgets, and no guidance on how many steps a job needs or the largest value allowed.
- The release tree names "the FM synth" in `reference/MODULES.md` and `VIEWS.md` but ships no FM source.
- `SETUP.md` and `README.md` assume a page (bundle, preview, Quick Start, "wait for their OK"); Sonnet FM noted that it set those aside to follow the request.

## Read as design research

Behaviors wanted, apart from any syntax:

1. Run a computation and have its result land in a file, as it is.
2. Make that fast without having to know there are engines.
3. Have the fast engine work where the home folder cannot be written.
4. Not have to guess a budget for a batch job.
5. Know which engine really ran.

Ways to get behavior 1:

- (a) Docs only: one topic page on batch work (`bench run`, `--engine c`, budgets, the cache, the JSON forms).
- (b) `wb bench run --out <file>`: a `String` or `Bytes` result written raw.
- (c) `bench run` returns `Save` or `[Save]` values and `--out <dir>` writes them, as `wb run --out` does.
- (d) Teach the route that exists: a `language` whose `step` pushes a `Save`, driven by `wb run --engine c --out`. It works (checked below), but needs a builder, State, a `ui` with a view, a `record` Control and a script, and `wb run` takes only `tree` and `c`.
- (e) `wb bench play --out <dir>`: the same `Save`, no `ui` or script gesture needed. Today `play` prints the request, bytes and all, and writes nothing.
- (f) An offline audio verb that plays a `.audio` Program for N seconds into a WAV. It serves instruments, not sweeps, and lets a render reuse a real synth Program instead of a rewrite.

Against the tests in [dogfooding](dogfooding.md): (a) adds no surface and should happen whatever else does. (b) is small, covers both works here (CSV and WAV), removes the outside tool, and is what an agent would try first. (c) covers the same and several files at once, but adds a second meaning for a return value. (d) and (e) keep one idea (`Save`) but ask a batch job to be a Program with a clock. (f) is a design fork of its own.

Recommendation, in order of cost:

1. **(a)**, with the lines for behaviors 3 and 4. Cheapest, and it should be re-run blind without the flags in the task note, to test discovery.
2. **(b)**.
3. **Behavior 3:** when `WB_C_CACHE` is unset and the default cannot be written, use a temporary folder and say so. Passed over: help text only (leaves every sandboxed agent one failed call); turning the cache off (pays the compile every time).
4. Behavior 2, a default of `c` for `bench run` when a compiler is there: not now. Results are identical, so it can be done later; it makes the default depend on the machine.
5. **(f)** is for Ben: whether offline rendering is a verb of its own.

Passed over for behavior 1: raw output whenever stdout is not a terminal (it changes what a legal command prints).

## Kit faults and gaps, with reproductions

`wb` is the release build above; `t.bench` holds `bench 1` and `pub fn f() -> int { return 1 }`.

- **K1. The shipped guide never mentions `--engine` or `WB_C_CACHE`.** The grep above.
- **K2. `--engine c` fails under Claude Code's Bash sandbox** until `WB_C_CACHE` is set: the default `~/.cache/wb/c` is not writable. Repro: `HOME=/nonexistent wb bench run t.bench f --engine c` exits 5.
- **K3. No verb's help names `WB_C_CACHE`.** `wb bench run --help | grep -c WB_C_CACHE` is 0; the same for `bench play`, `run` and `play`. Only the error and `crates/bench-child/README.md` (not shipped) do.
- **K4. `wb bench run --help` is stale about `wasm`:** it says "only where the host can instantiate wasm: the page's core". The native `wb` runs it: `wb bench run t.bench f --engine wasm` prints `1`.
- **K5. A `record` Control cannot be played when the `ui` block has no view.** A `language` with `step(…, go: [Go max 1], …)`, `use view { Node }` and a `pub ui` holding only `control go = .record()`: `printf 'control name=go\n' | wb run x.bench` gives `WB022: the form draws no input for go`, while `wb help run-verbs` says a bare `control name=<c>` plays a record Control. Adding any view function makes it work.
- **K6 (gap).** `wb bench play` writes no files: a `Save` is printed as `emit asks {...}` with its bytes as a list.
- **K7 (gap).** `wb run` takes only `--engine tree|c` (`--engine ir` is exit 2), so a file made through `Save` cannot be compared on `ir` or `wasm`.
- **K8 (gap).** `wb bench run` does not say which engine ran (`bench play --json` does). The Haiku lens leg proved C was used by setting `WB_CC=/nonexistent/cc` and getting exit 5.

K5 was found while checking route (d), not by a leg.

## Harness changes

`scripts/guide-trial`: tasks `lens-sweep` and `fm-render`, each with an empty `tasks/<task>.headless` marker; `LEG-NOTE-headless.md`; `deliverable.txt` in the run folder; `check.sh` on a headless leg checks the sources, `run.sh` and `REPORT.md` and renders no page; `test/headless.test.js`. The scripts never run a leg's `run.sh`.

Not kit faults: `guide`'s `COMMIT` file ended `+dirty` because the harness edits were uncommitted when the trial pinned it; a `mktemp` refusal in the Sonnet lens leg came from the trial sandbox.

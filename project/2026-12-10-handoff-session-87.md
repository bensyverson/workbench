# Handoff: session 87 (2026-12-10)

Start with `job orient`, then this doc. It is current only if nothing was committed after the commit that adds it.

## Headline

**Session 86's three unreviewed commits are reviewed and fixed. Stage 2 gained the wall clock, the first half of file in, binary package files in the page, and a standard library of four packages built into the checker (`png`, `csv`, `date`, `json`). Stage 3's hot primitives are ported to the LIR.** One wave of five Sonnet agents and three Qwen runs, then two capability builders, then three reviewers of the new work.

## What landed (f35bbf4b..HEAD)

| Commit | What |
|---|---|
| db28912a | review of 6c1c9b45 (the image node, revi87): the page refuses a pixels patch the blob does not hold; oracle probes of the image diff |
| 441dcf4c | review of 68d697ec (bench-c, revc87): a negated negative constant, a signed shift in `bm_pow`, clang's default `a*b+c` fusing (now a pragma) |
| 73c4a85f | review of 652c3249 (the host core, revh87): every edit is judged at the host gate (an in-place edit slipped through), a text with errors drops the hold, `?deny=` refuses unknown names |
| e6f7c5de, 15a7bb2d, 03883823 | `l5vkBM` csv, `ZRbJQp` date, `EXS398` json: kit packages in Bench (Qwen; main-thread fixes in date and json) |
| 56fbb69a | `Bh1ydX` package files as bytes through the run job, bundle and page file (base64 for non-UTF-8); `qyerVR` png, and then csv, date and json, built into bench-check (page87) |
| 05b7625c | `KgLeO2` the wall clock: WallTime by type, logged once and on drift, `now` and `--now`, the page's clock (date87) |
| d23f6d1f | `ksOMyy`, first half: Blob and File, the blob store, portable records (blobs stored), the `.file` check, headless `pick` (file87) |
| 8b6b0d90 | `G6V6hn` the hot bridged primitives lowered natively; the porting list (ports87) |
| 5d9a0bfc | review of 05b7625c (revclk87): a workbench part's clock stamp (N021, dropped silently), a paused run logging the clock every second, a two-sign zone |
| 1cb4b42c | review of 8b6b0d90 (revport87): a seeded differential fuzz, about 190k programs, no divergence |
| bc5f135d | review of 56fbb69a and the record `blobs` (revfmt87): a CRLF data file reached a run as LF; round-trip tests of the page file and record formats; size limits filed as `AYg9NI` |

**Reviewed and labeled:** PicRC4, 00oq1V, Lls1rQ, vjP0RS, KgLeO2, G6V6hn, Bh1ydX, qyerVR (and d23f6d1f's record `blobs`). **Unreviewed:** the rest of d23f6d1f (the blob store in bench-rt, `pick`, A096, A100, the finder; about 1,500 lines), and the three Qwen packages beyond the main thread's read of each diff.

## Decisions made this session (for Ben)

1. **Code reaching a native library (ffmpeg and the like)** (Ben, recorded in backlog 2026-12-10): kit-curated host capabilities now; later a workbench declares the capabilities or platform it brings.
2. **The standard library is built in, and its names are reserved** (you agreed for png; I extended it to csv, date and json). A program's own package named `csv` is now refused (A078), with a tip pointing at the kit's. Passed over: letting a local package shadow a built-in one (the footgun Python has). Cost paid: three old trial fixtures' `csv` package renamed `csvrows`. Revisit if agents often want a package of their own under a standard name.
3. **The host gate judges every edit** (revh87's finding): an edit that newly needs a capability the place lacks is held like an edit that does not check; the live run keeps its last text.
4. **C traps `depth` at the interpreter's frame ceiling** (`sc5btn`, blocks `ezkTAJ`): parity is the rule, so the emitted unit counts frames, and the child process sizes its stack to hold them.
5. **JSON prints an infinity or NaN as `null`**, as JSON.stringify does, so printed text always parses.
6. **The date package's full sweep is prerelease**, since it costs about 100 s of CPU; the fast suite sweeps the calendar's ends and 1900 to 2100.
7. **K024 now means a non-text file the manifest does not list.** A listed binary (a PNG a `file` constant reads) is the package's own and is hashed.

## Next, in order

0. **First, the prerelease suite (`vBvzoe`, Ben 2026-12-10):** it takes 15 to 20 minutes per wrap-up and should not. Measure where the time goes, then parallelize, replace each sweep with its extremes plus a seeded random sample of the middle (Ben; the seed printed on failure so it replays), and tier by area, keeping full coverage in a release tier. Target: under 5 minutes.
1. **Review the rest of d23f6d1f** before persist and Save build on the blob store.
2. **Stage 2's remaining capabilities**: persist `4xbe9f` (read revh87's note on bundle declarations) and Save `w84dDN`, in parallel. Then the second half of file in, `ksOMyy` (its note lists what is left: the generated row, `pick` and `drop` gestures, the page's input and drop with a core export for the blob store, the `drop` verb, the page-core parity test, screenshots).
3. **Issue `7PoNg8`**: a run slower than the clock logs a drift every few seconds. It has options and a recommendation; pick one.
4. **Stage 3**: `czgkt5` (the rest of the porting list, then delete the bridge; read its revport87 note), then `sc5btn`, then `ezkTAJ`.
5. **Stage 1's dogfood** `fwu9UV`, now that binary files reach the page and png is built in.
6. Issues: `N8DEz9` (a named type over u64), the canvas-side issue from revi87, `AYg9NI` (a cap on picked and recorded blobs, a bundle-size warning, and CRLF text in a loader page, where I recommend base64).

## In flight

Nothing: every agent is integrated, no worktree is left, and no leaf is claimed.

## Lessons

- **Standard library names collide.** Building in `csv` broke three test fixtures that had their own `csv` package. Before building a package in, grep the repo's fixtures for `use <name>`.
- **Qwen's best fit so far is a pure Bench package with a settled API**: three of three landed with small fixes. It missed the input domain's extremes, so name them in the brief (project/2026-12-08-qwen-delegation-findings.md, session 87).
- **A builder told not to edit one file gated in a scratch copy** rather than stopping; give a narrow exception up front when a brief's change of type will obviously ripple into a forbidden file.
- **The hook's Rust tests ran 31 to 59 s all session**, over the 30 s budget, with five to eight agents building. One alone is under budget.

## Prerelease

`npm run test:prerelease` at bc5f135d, 15 min 18 s, exit 101: JS 18 pass, 0 fail (158 s); Rust two failures, both the red probes of filed findings, not regressions: `probes::a_recursion_deep_inside_a_large_depth_budget_ends_in_c_as_the_interpreter_ends_it` (bench-c, SIGSEGV; `sc5btn`) and `wall_clock::a_run_slower_than_the_clock_does_not_log_a_drift_every_few_seconds` (wb-core, 376 entries; `7PoNg8`). The suite runs every ignored test, so a red probe fails it by design; `vBvzoe` fixes that along with the time.

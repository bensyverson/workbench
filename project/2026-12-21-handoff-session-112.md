# Handoff, session 112 (2026-12-21)

Commits `6b82e3b0`, `18d050df`, `4f77e609` and this one, all pushed. Prerelease: `npm run test:prerelease` on `4f77e609` **exited 1** after 1,052 s, on a machine running nothing else but one single-core check. What failed, each then rerun alone:

| Failed | Why | Rerun alone |
|---|---|---|
| `bench-c` corpus | **a real failure, mine**: a new `space` test was too long for the corpus's step budget | test shortened in this commit; 6 of 6 pass |
| `bench-export` | killed at its 600 s limit | 15 of 15, 510 s |
| `wb-cli` | killed at its 600 s limit | 20 of 20 in two runs; the 300-frame dish alone takes 298 s |
| js: `reaction-mac` | its tree-engine replay was cut off under load | 13 of 13 in its file |

The whole suite was not run again after the fix.

## Start here

Nothing is in flight. In the order I would take them:

1. **`pQVZNO`, the prerelease suite.** Do it first, on a quiet machine, before agents start. It failed on load again. Timings for `bench-export` are now in the leaf, and they overturn its guess: the time goes to one corpus built and run six ways, not to the macOS and ESP32 exports.
2. **`UK2Wfo`, before any place performs a real request.** Four gaps in fetch that nothing can reach today. It blocks slices 2 and 6 of stage 8a, because slice 2's `sample` on a page is the first real call. Two reviews.
3. **`uU1Bpx`, the last criterion:** one blind Sonnet leg adds an MIT package, edits it and bundles. What it needs is in the leaf's last note. Leftover gaps: `4VVU9L`.
4. **`5avxOo`**, guide and checker friction, now with rung 4c's: a package's example that uses a second package fails in a page (WB006), and the docs allow `.indexed()` where the GPU refuses it.
5. **`ApoLVo`**, what is left of rung 4c: Opus's readback, the speed check, the prism's spread, a marble count, and `check-tracer.js` reporting a timeout as "no surface".
6. `yCjs5e` (`roots` at very different scales; attempt on the local branch `wip/roots-tiny-roots`), `9H3fyr` (rungs 5 and 6).

## Landed

- **`space`, `march`, `chance`** (`6b82e3b0`), which closes the numeric toolkit. `scripts/numeric-stress/stress.py` checks them against references that share no formula: 0 failures. Only `space` was ever compared on a real GPU, once.
- **Package origin and license notices** (`18d050df`): `wb package add`, `mine`, `notices`, and the notices in every bundled page. License terms only warn.
- **Headless fetch** (`4f77e609`, stage 8a slice 1): endpoints and secret names made at build time, `Fetch` and `Fetched`, `Started`, `respond` and `wb run --responses`. Nothing reaches the network. Both reviewers found that a param could move a request to an origin `wb check` never printed; a run is now locked to the endpoints it opened with.
- **Rung 4c** ([findings](2026-12-21-rung-4c-findings.md)): Haiku 5.5 misses the caustics, Sonnet 5.6 gets them and runs out of time, Opus 5.6 delivers everything in 26 minutes. Its page: `~/wb-trials/2026-12-21-r4c/tracer-gpu-opus/page.html`.

## Decisions I made, and when to pick the other

| Decision | Instead, if |
|---|---|
| A run is locked to the endpoints it opened with; an edit never adds one | you want live authoring to call a new endpoint without opening again |
| `Secret(name: "<name>")` only; no `secret(…)` function | you want the shorter form |
| Plain `http` only for the local machine | a workbench must poll a device on the home network |
| `intBelow` stops the run on a count of 0 or less; `intBelowf` gives 0, as a shader cannot stop | you want the two to agree (0 in both) |
| A second arrival of a package also says what differed from the first; "modified" keeps its ruled meaning | the extra line is noise |
| A declared license is satisfied by any license text at the root (LICENSE-MIT, COPYING) | you want exactly `LICENSE` |
| Unreachable recovery code for workbenches removed | workbench runs become recoverable |

## Ben's rulings today

- **Qwen is on hold** until Ben says otherwise: he is testing it himself on the same server. Sonnet takes its leaves and its review seat. It is in memory, and a server that answers does not end it.
- **Rung 4c** is worth keeping because it separates the tiers. Don't put the hard step (light through glass) in the guide or the request.

## Waiting on Ben

- `JCiqAm`: how `wb` reaches the network for live runs (recommended: the system's `curl`). Needed at slice 6.
- Whether to run a Sonnet 5.6 leg of 4c on the guide of 2026-12-17: it would show how much the accumulation recipe helped, apart from the new model.

## Worth knowing

- **Dual review, both seats Sonnet:** each reviewer again found things the other missed, on all three features. The closing notes of `4Mqldn`, `uU1Bpx` and `wKkFqm` say who found what.
- **Qwen's one run** (`march` and `chance`, stopped at 19 minutes) is judged `mixed`: `chance` needed rework, and its test of independent streams passed on the known-broken draft. Ask for a test to be shown failing on the known-bad version.
- **`npm test` can fail under heavy load:** two download tests in `web/test/boot*.test.mjs` time out, and one then hung for 10 minutes. They pass on a quieter machine (`4VVU9L`).
- **An agent's worktree becomes the main thread's folder** if the main thread runs `cd` into it. Use `git -C` and absolute paths.
- The `guideline` worktree and the old local branches are still there, untouched.

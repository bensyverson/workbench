# Handoff: session 52 (2026-12-05)

Start with `job orient`, then this doc. It is current only if nothing was committed after the commit that adds it. Sonnet implemented and reviewed. Opus did the speed spike (`spike52`) and the first pass of wb-run (`run52`). Haiku and Sonnet ran the blind legs.

**A Bench package now runs: the first one, written by blind agents.** The stage 2 dogfood's four legs (two languages × Sonnet and Haiku) wrote packages that check and build with no correction. wb-run plays them with scripted inputs and replays the runs to the same state hashes, natively and in wasm. The IR runs the playground legs' hooks and agrees with the tree walker exactly. Last session's two prerelease failures are fixed, and so are every review finding and dogfood finding filed today. The prerelease suite is green.

## Next

1. ~~**Ben: open the [Generated wasm check](https://claude.ai/artifact/AypUXbtJWVk27AskJTeqhU)** while signed in (leaf `Ha9Pk0`, labeled decision). It should read "Generated WebAssembly compiles and runs here." The speed spike (`project/2026-12-05-interpreter-speed-spike.md`) found the interpreters 64 to 190 times slower than JavaScript. It recommends compiling to wasm (a bench-wasm leaf, not filed yet) if this page passes, and a register-bytecode interpreter if it fails.~~ **Passed (Ben, 2026-12-05):** the compiled-CPU path stands; leaf `5f7rUc` (bench-wasm), planned with a design doc first.
2. **`D2OwYp`: the data legs' hooks through the IR.**
   - Ruled: lambdas held in builder values lower as closure unions.
   - **Open, for an Opus design pass:** how a per-entry typed value is represented in the IR. low52's options are in the leaf. bench-rt's binary form already tags these values (schema tag 18).
3. **`HuGXBr`: hook bodies are never flow-checked.** Narrowing and definite assignment never run inside `check`, `step`, `init` and the other hooks. This is a real checker gap; fix it before more legs write hooks.
4. **`W9qdXg`: a per-case max on a merged event input.** Both playground legs needed one. It needs a spec pass to choose the spelling (in the port type, or on the union's cases), plus the MODULES.md docs items from the findings.
5. **wb-run's remaining leaves** under `pYWHkX`:
   - `52tP7u` `wb bench play` (lets a blind leg see its `step` run; do this first);
   - `Gd9hhF` the timeline;
   - `CDuNRA` rebuilds and Param fields;
   - `e8cGfo` the driver;
   - `D8IzOv` seams;
   - `9vjOPg` build keys.

   `s1wyR6` (workbench files in Bench) is unblocked.
6. **The JS fast suite is over budget:** 35.6 s quiet for 6,378 tests (`npm test`, nothing else running). The Rust suite is 24.6 s quiet (`cargo test --workspace -q`, after a warm build). Last session's 42 s Rust figure was load from other agents, not the tests themselves.

## Waiting on Ben

> **Settled after wrap-up (Ben, 2026-12-05):** the wasm check passes; run52's demand-clock decisions (no step at 0, a +1 ms step for held-back records) and the coarse cascade suppression are both kept, recorded in `crates/wb-run/README.md` and `crates/bench-check/README.md`. Nothing waits on Ben.

Nothing blocks except `Ha9Pk0`. The calls to look at first:

- run52's run-time decisions. A demand-clocked Program has no step at time 0. Records held back by a max on a demand clock get their own step 1 ms later.
- The coarse cascade suppression (`d2811e53`). One mistake inside a Program's chain hides the other findings in that chain until it is fixed.

## Decisions made without Ben

| Call | Passed over | When the other would be right |
|---|---|---|
| A program that checks must build: files and `let`s build in one dependency order (`KsKrdv`) | refusing such defaults at check time | — |
| `o?.push(1)` refused, A026 (`[decide.optional-chain-change]`); the IR's lowering of it retired | lowering it as a change to a copy (done briefly in `ece357f4`) | — |
| `use "<name>"` resolves to `packages/<name>/`, searched from the entry file's folder upward | a `--packages` flag, an environment variable | if packages must live in one fixed place |
| `check` (`site`, `reads`) is build-time only, on bench-eval, never lowered | a build-time prim in the IR; typed sites on every builder | if a compiled backend must run `check` |
| A builder's function field is specialized per Program where it is called (`lower_program`) | closure-typed fields; refusing | — |
| Lambdas in builder union cases, lists and maps lower as closure unions (`D2OwYp`) | refusing | — |
| A vector's lanes past its size are not part of its value (`with` clears them) | keeping the hidden lanes | — |
| One finding per mistake: arguments of a refused call and a poisoned chain's names report nothing (`d2811e53`) | per-kind precision | if users miss real second errors |
| A glob read by a data name: parked in `project/backlog.md` | a typed glob key and cross-kind conversion | a second task joins two kinds by text |
| The per-case max goes to a spec pass (`W9qdXg`) | choosing the spelling now | — |
| run52's run decisions (listed in `DlGHRP`'s done note and `crates/wb-run/README.md`): no step at time 0 on demand; a +1 ms step for held-back records; one Rng stream; refuse a program with two languages (N022) | kit/run's step at 0; waiting for the next input | a composed page needs a first frame (stage 4) |

## What landed (all on `main`)

| Commit | What |
|---|---|
| `a4b97e63` | rev52's review probes (5 findings filed); the stage 2 dogfood packet; the empty-glob rule corrected in MODULES.md |
| `794ea4a3` | The speed spike: interpreters 64 to 190 times slower than JS; generated wasm compiles from `file://`; `scripts/interp-speed/` |
| `70845d0c` | `wb bench build`; `packages/<name>/` found on disk; data reads kept inside the package (symbolic links) |
| `2eb68af4` | The formatter's demoted `///` comments (74VY3l, a bug older than the handoff's guess); `Name(text)` of Program-declared kinds; glob stem order; files in `const_order`; `nan` strings checked against ranges |
| `ece357f4` | Parity: record and `with` arguments run as written in the IR; vector lanes; builder constants; ranged constant fields refused cleanly (the 5,000-seed sweep passes) |
| `3d4bdf6a` | The dogfood round: four legs, findings `project/2026-12-05-stage2-dogfood-findings.md` |
| `de343d3e` | `?.` changing calls refused; package data keyed by package at the source (P001 and the A005 text match retired); `wb package hash` |
| `d2811e53` | One finding per mistake; the label and import fix-its; site paths through optional reads; lambda-declared names typed before their step |
| `0ec701c0` | Hooks lowered per Program (`lower_program`); the playground legs agree on both engines |
| `67323f2e` | wb-run: one Program's run, the log, seeded replay by state hashes (native and wasm); the four run-time rules; bench-rt encodes names and ranges |

## Reviews and tests

- **Reviewed:** rev52 reviewed `b1ad6d1d` and `2a3c98fd` (session 51's unreviewed commits). It found no way to reach an internal error or a panic; five findings were filed and all are fixed. Each integration since was read in full at the squash.
- **Not independently reviewed:** `67323f2e` (wb-run: about 3,500 lines; a new crate and bench-rt encoding changes) and `0ec701c0` (stage 2 lowering, about 1,400 lines). **Both are worth a review next session** (`project/agents/review.md`).
- **Prerelease at wrap-up** (`npm run test:prerelease`, on `67323f2e`, 1 min 58 s): JS 68 of 68 passed; every Rust binary passed, the 5,000-seed parity sweep and the formatter probes included.

## Open

- **From earlier sessions, unchanged:** `7D8NGV`, `px0Cfx`, `9fvyzh`, `iv5Apm` items 3 to 7, `RRM33h`, `vYDMiX`, `45JHYc`, `GRb4XQ`, `MtAuiy`, `0U1UjY`, `KVRwbA`.
- **Seen, not filed:**
  - a Program `let` whose chain starts at a qualified builder (`lib.An()…`) gets A034 (in `HuGXBr`'s note);
  - a param declared in a Program file is invisible to a module hook (in `tht9BZ`'s done note);
  - `DiskHost::file` still follows symbolic links for `use`d `.bench` files.
- **The dogfood legs' own bugs** (found by run52): langplay-haiku named its Program `playground`, though the task says `lisp`. The data legs disagree on empty-units rows at `minUnits` 0, which the task leaves ambiguous.
- **Stale worktrees:** the 15 from earlier sessions remain under `.claude/worktrees/`. This session's worktrees are all removed.

# Handoff: session 55 (2026-12-06)

Start with `job orient`, then this doc. It is current only if nothing was committed after the commit that adds it. Sonnet built, fixed and reviewed; Opus took the three leaves that carried design (live params `par55`, the primitive bridge `bridge55`, wb-run's engine seam `seam55`) and wrote the slice 2 plan (`plan55`).

**Stage 4 checks, the page core runs compiled code off the typing thread, and slice 2 has begun.** A workbench file now checks like any Bench file (typed handles, frames, tags, ports per declared name) and composes into a `Composed` record (crates/wb-workbench). The page's core hosts the compiler, and a second instance of the core (the run worker) checks, compiles and runs at the settle, so a run never stalls typing. Compiled Bench runs at 1.17x to 1.85x warm JavaScript (bar: 3x). Live params reach every engine. Slice 2 (`hgMskr`) is planned in 11 leaves; the primitive bridge (corpus 169 to 220 programs compiled), the encoder over a value reader, the PEG timing workload and wb-run's engine seam (tree and IR) landed.

## Next

1. **Review first** what has only had the integrator's read (below, "Reviews and tests").
2. **`8PaaPx`: the composed run** (wb-run runs a `Composed` record). Its note: wb-run cannot start a part by a non-`pub` `let` yet. Ride `fS5gMK` with it (wb-workbench copies wb-run's port reader: export one reader taking a `DeclRef`).
3. **Slice 2's bench-lir chain**, serial, one agent as far as it goes: `IoXK6F` (recursive types), `fdnNAQ` (equality, order, key hashing), `0ToOZQ` (maps and sets as counted layouts; it must settle bridge55's hold caveat in bench-lir's README before a primitive can sit inside a hold), `2V20fm` (corpus and the 5,000-seed sweep; `UfPvZX` rides). Then `efz4L8` (resident sessions), `4t2h3R` (hooks compiled), `hmeV71` (measured). The plan: `project/2026-12-06-bench-wasm-slice2-plan.md`.
4. **Issues found this session, small:** `rCXvqW` (an each-port Program fails IR verification, V302; red probe in wb-run's review55d_probes.rs), `Kn8AbZ` (a throw during a bridged call leaks the call's `Rc<Bridge>`), `5CQHE2` (the checker accepts a write through a Param's `.value`; recommend refuse), `UfPvZX` (the IR verifier does not check `Program::params`), `TnmUmg` (the composed record's part frames omit a qualified `use "units"` unit).
5. **`cTZfFJ`** (wb check, play, show over a workbench file) once the composed run lands; then the page (`4jWnye`).

## Waiting on Ben

Nothing. Ben's timing runs in his own browser (including `?trace` on a large file) wait until the workbench works as one unit (his call, 2026-12-06).

## Decisions made without Ben

| Call | Passed over | When the other would be right |
|---|---|---|
| A held Param is a `Val::Param(id, copy)` variant | an `Option<ParamId>` field on Rec | if the variant's arms became a burden (none did) |
| Compiled code reads params from a table at the head of the constants image, written by the core before each call | imported globals; a pointer in the run block; an import per read | — |
| The page's settled run defaults to compiled code (interpreter as fallback) | the tree walker as the page default | if compiled results ever diverge |
| The run worker is a second instance of the same wasm | a small editor-only wasm | if the 25 MB second instance's memory matters |
| Reports tagged by a job counter, not the text version | text version | — |
| Maps and sets as counted layouts in the region (plan55, from the docs) | core-held Val handles; a hybrid | — |
| The compiled module cache stays keyed by the printed IR (reverses slice 1's plan to key by build key: a param rebuild changes constants without moving the build key) | build key | — |
| The primitive bridge allocates with the module's own rt_alloc in a nested call | a Rust copy of the allocator | if nested calls cost too much |
| wb-run's redo restores a lost state by stepping again from a base (every 64 steps) | restoring a checkpoint and replaying (would re-push emitted records) | — |
| An edge to a frame no port uses is accepted | refuse it | if composers trip on it |
| B005 and B006 are the builder's own A064 | separate codes | — |
| `name_problem` made public in bench-check so bench-rt's decode calls it | a copy in bench-rt | — |

**Ben's rulings (2026-12-06):** optimizing compiled Bench is parked in `project/backlog.md` in his order (primitives first, then passes, after slice 2), starting from go-go-golems/compiler-toolkit. Small doc and job edits ride with a pending code commit.

## What landed (all on `main`)

| Commit | What |
|---|---|
| `1fef5794` | the page core hosts the compiler; compiled-Bench timings; the bundle had not started since a101dfd0 (compiled.js missing) |
| `22825628` `c49faf31` | the optimization backlog entry |
| `d2386bed` `4bc429d5` | live params in every engine; rev55a's set_param value test |
| `3f837d40` `92ed6534` | typed handles, frames, tags, ports per name; rev55b's two fixes (a plain value picked a union case in any file; handle type names visible everywhere) |
| `3a75825e` | slice 2 plan |
| `ad34f2d6` | the run worker |
| `8327ef77` | encoder over a ValueReader; lax decodes refused; PEG workload |
| `03c6accf` | the primitive bridge |
| `b147ef72` | wb-run's engine seam; IR `rng.next()` now advances |
| `0b6c2045` | the composition check and the composed record |
| `9e749701` | rev55e's two composition fixes; reviews 55c to 55e's probes; the stale-wasm check limited to the build closure |

## Reviews and tests

- **Reviewed:** `d2386bed` (rev55a), `3f837d40` (rev55b), `03c6accf` (rev55c, sound), `b147ef72` (rev55d, sound), `0b6c2045` (rev55e: two fail-open gaps fixed, a tagged field into a union case was never converted or checked, and S116 ignored a case's own max and a union input's shared queue; plus a checked-arithmetic guard in the queue bound).
- **Integrator's read only, review next session:** `1fef5794` (cmOko3, p0cCHa), `ad34f2d6` (Vd0SZh: the run worker, web/runner.js and the wb-abi job and report formats), `8327ef77` (5A20et, H0wn0y: the encoder refactor is pinned byte-identical; the schema-name change for clashing kinds is a format change).
- **Prerelease at wrap-up** (`npm run test:prerelease` on `9e749701`, 3 min 9 s): JS 483 of 483 passed; every Rust binary passed except rev55d's red probe, which was misnamed for the `--skip red_probe_` filter and is renamed in the handoff commit (rerun of that file with the filter: passes).
- **Fixed at wrap-up:** the stale-wasm check from `1fef5794` counted crates the check cdylib does not depend on, so any edit to such a crate failed every bench-wasm-check node test (g58Ws5, fixed in `9e749701`).
- **Disk:** Ben asked to clear caches: Xcode DerivedData (35 GB) and Homebrew's cache were cleared; the 15 stale worktrees from Dec 1 to 3 were deleted (Ben's go-ahead); `target/debug` (12 GB) kept.

## Open

- **From earlier sessions, unchanged:** `7D8NGV`, `px0Cfx`, `9fvyzh`, `iv5Apm` items 3 to 7, `RRM33h`, `vYDMiX`, `45JHYc`, `GRb4XQ`, `MtAuiy`, `0U1UjY`, `KVRwbA`, `wCaxl0`, `ZCn9yq`, `2l5qzg` (two items left: `max 0` in the checker, Param<int> saturation), `Tzsnle`.

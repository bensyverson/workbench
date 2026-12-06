# Handoff: session 54 (2026-12-06)

Start with `job orient`, then this doc. It is current only if nothing was committed after the commit that adds it. Sonnet built, fixed and reviewed; Opus wrote the workbench-file spec (`spec54`: frames and the units module were new design) and applied the dogfood's findings (`dogfix54`).

**The compiled path now runs in the core.** Lists, strings and copy-on-write compile (bench-lir); the core instantiates generated wasm and calls it through its own table, with a module cache and per-program fallback to the IR interpreter (`--engine lir|wasm`); 154 optics, spot, raw and FM cases agree with bench-eval inside wasm. Stage 4's spec (`kit/bench/WORKBENCH.md`, frames in MODULES.md, `kit/bench/packages/{workbench,units}`) was written and dogfooded by six blind legs; the design held, and the docs and three checker fix-its changed. Four reviews found and fixed four bugs, two of them silent (a mixed-type `!=` with NaN; a loop counter that double-freed list items), and a fifth bug (a stale build candidate after a rewind).

## Next

1. **`sm4O4Z`: bench-check: the workbench builder, parts and typed handles** (stage 4, now unblocked). Read `project/2026-12-06-stage4-dogfood-findings.md` first: it widens `[settle.program-def]` for part `let`s (A065 today), and the S102 case for `overflow:` into a `last <n>` input is spec only.
2. **`BBesb8`: live params in bench-ir and the compiled engines**, with a typed Param reference replacing na0iYd's interim storage (the id in a Record's `index`). Nothing diverges yet (no slider reaches the IR), but it will once wb-run runs hooks compiled.
3. **`cmOko3`**: the page's Session hosts no compiler, so the page core cannot run compiled code yet, though its help says it can; and the stale-wasm check misses root `Cargo.toml` and `rust-toolchain.toml`. A host building its env by hand must now provide `call` (deep54's import).
4. **`p0cCHa`: the 3x speed bar** (time.mjs's compiled column), now that the engine exists.
5. **Slice 2 of the lowering** (maps, sets, Bytes, string prims): seed parity compiles nothing until maps lower (every progen seed holds a map, set or Bytes).
6. **The next dogfood round** (gang with others): the camera task must say where the lens's first vertex sits relative to the camera, and its fixtures should import `mm` from `units`.

## Waiting on Ben

Nothing. Ben ruled the core's size this session (below).

## Decisions made without Ben

| Call | Passed over | When the other would be right |
|---|---|---|
| A Param held in a field is a reference to its top-level param (na0iYd, option A) | updating embedded copies on each move; keep restarting | — |
| A stopped framed run logs no frame unless a rebuild waits | log frames anyway | — |
| A depth budget past the LIR engine's frame ceiling traps `depth` at the ceiling; a second bound on stack words | internal error; one constant | — |
| The compiled engine's entry call goes through a thin-layer `call` import that catches a throw (the design doc's "no JavaScript on the call path" is amended for the entry only) | no catch, a conservative stack estimate | if many tiny entry calls make the JS frame cost show |
| The compiled engine falls back when depth budget x widest frame passes a measured stack (`STACK_BYTES` 800,000, 81% of node's main-thread stack) | a flat ceiling | if Safari or Firefox measure lower (unmeasured) |
| Cache key includes expression spans (trap places) | the printed IR without them | — |
| Top-level `param(<int literals>)` stays Param<int>; A007 names the `let` and offers float literals | inferring from the use site | — |
| A part `let` may be non-`pub` (spec); A065 offers `pub` until the handles leaf | change the spec to require `pub` | if legs keep tripping after the handles land |
| No `overflow:` on a wire into a `last <n>` input (S102); a frame may not be spelled like a unit it imports | allow both | — |
| Spec matches wb-run's exact seams; S206 retired; tally fixtures take `at` | kit/seam's leniencies | if composers hit exact matching often (backlog) |
| Kit Bench packages live in `kit/bench/packages/<package>/` | — | — |
| bench-syntax's parse-time probes are growth ratios, not wall-clock limits | a looser clock limit | — |
| Opus for the spec and the dogfood fixes | Sonnet | the spec carried new design (frames, units) |

**Ben's ruling (2026-12-06):** no size constraint for the core for now (it is 1,126,041 bytes gzipped after the compiled engine, past the plan's 1 MB); recorded in the migration plan's Size paragraph. `crates/wb-wasm/SIZE` stays a tripwire for unexpected jumps.

## What landed (all on `main`)

| Commit | What |
|---|---|
| `96886bd8` `10ff6a0d` | rev54a: a stale build candidate after a rewind; 0731Sg (rebuild init marks in the record, N024, parked-build pruning, run.rs split) |
| `6410ff2a` | rev54b's probes (NaN `!=`, MAX_FRAMES), a node run of 78,012 lowered corpus modules; bench-syntax probes as ratios, which found qdlxbx |
| `d1627e34` | stage 4 spec: WORKBENCH.md, frames and ports per name in MODULES.md, the workbench and units packages |
| `d87d6630` | heap lowering (lists, strings, copy-on-write, codec), memoized layout, the NaN fix |
| `a92f9a42` | linear parser recovery (qdlxbx), depth trap at the LIR frame ceiling (UIiTjC) |
| `515ac22e` | a Param held in a field by reference (na0iYd) |
| `69d7a29b` | rev54c: the stale loop counter in list `+`; concat's latent double release |
| `a101dfd0` | the compiled engine in the core (cpUjzz, c6jNlE) |
| `5c9e7c03` `e7809533` `9c8e6849` | the stage 4 dogfood kit, six legs, findings, three fix-its and the spec changes |
| `ea2af5d9` `3cead07f` | rev54d: cache key with spans; depth ceiling by frame width and the `call` catch (rWMg9M) |

## Reviews and tests

- **Reviewed this session:** every build commit above (rev54a to rev54d, plus the integrator's read). No unreviewed build commit remains; the dogfood fix-its (`9c8e6849`) had the integrator's read only.
- **Suite times, near quiet (load about 3 to 6, 2026-12-06 09:00):** `npm test` 33.5 s wall (user 263 s, 5,987 tests); `cargo test --workspace` 34.9 s. Both are a few seconds over their 30 s budgets: find the slow files next session (`node scripts/suite-times/suite-times.js`; the Rust hook prints its own).
- **Prerelease at wrap-up** (`npm run test:prerelease` on `9c8e6849`, 2 min 39 s): JS 483 of 483 passed; no Rust binary failed.
- **New trap:** after any Rust edit, `npm test` fails bench-wasm-check's node tests until `cargo build -p bench-wasm-check --target wasm32-unknown-unknown --profile wasm-dev` (the hook does it; in project/README.md).

## Open

- **From earlier sessions, unchanged:** `7D8NGV`, `px0Cfx`, `9fvyzh`, `iv5Apm` items 3 to 7, `RRM33h`, `vYDMiX`, `45JHYc`, `GRb4XQ`, `MtAuiy`, `0U1UjY`, `KVRwbA`, `wCaxl0`, `ZCn9yq`, `2l5qzg`, `Tzsnle`.
- **Stale worktrees:** the 15 from earlier sessions remain under `.claude/worktrees/`; this session's are all removed.

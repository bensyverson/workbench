# Handoff: session 56 (2026-12-06)

Start with `job orient`, then this doc. It is current only if nothing was committed after the commit that adds it. Sonnet built, fixed and reviewed; Opus took the composed run (`runwb56`), the wb-ui plan (`plan56`), the views spec (`spec56`) and the compiler-toolkit study (`study56`).

**A workbench runs, compiled Bench covers the heap, and views are specified.** wb-run plays a whole workbench (`WorkbenchRun` over the composed record: the instant at 0, wires with renames, frame conversions and sets, delay, overflow, a hash per part per instant, replay), natively and in wasm, on the tree and the IR. `wb check`, `wb play` and `wb show` run over a workbench file. bench-lir compiles recursive types, `==` and key hashing, maps, sets and `Bytes`: 264 corpus programs, the three ports, 696 stage 2 hook runs and all 5,200 progen seeds compile and agree with bench-eval. Ben ruled stage 3's forks (A1: keep `Node` and `Box`; B1: typed where the core reads it), the wb-ui plan is imported under `Apu7z9` (14 leaves), `kit/bench/VIEWS.md` and the `view` package landed, and `crates/wb-panel` ports kit/panel's solver. study56 found compiled PEG's 300x is the primitive bridge copying whole arguments (two `slice` calls are 97.6% of its time), not compiled code.

## Next

1. **Review first:** `9061ce3a` (wb-panel, a new crate, ~4,000 lines of Rust plus generated tables) and `140a1a7e` (lirfix56: an `unsafe` scratch in bench-lir's `Bridge`; the main thread read its SAFETY note, a fresh reviewer has not).
2. **The stage 3 dogfood `XhmmRr`**, whose kit (`scripts/bench-view-dogfood`, leaf `m1WBRI`) landed: dispatch per its README and LEG-PROMPT.md; Sonnet and Haiku legs (never Opus) write Lens Bench's and the playground's views in Bench; Opus reads them and changes VIEWS.md. The spec's riskiest call to watch: **Grips are not declared** (a Grip is the gesture on its handle, `[grip.handle]`), a departure from the plan's recommendation. Then the plan's lanes (`project/2026-12-06-wb-ui-plan.md`, "What runs at once").
3. **Native `slice` and the bridge's fixed cost** in `hmeV71` (decided this session, see its note): study leaves 1 and 2. Bench-lir is free now.
4. **Slice 2's rest:** `efz4L8` (resident sessions), then `4t2h3R`, `hmeV71`.
5. **Small issues filed this session:** `A3xl7c` (a kind's schema name qualified by any same-spelled private kind: a format choice), `qIDQrG`, `5R8SZu`, `aZTFgl` (the run worker's 9 page tests skip silently without a release wasm), `HNw3H8`, `R4mVUm` (a keyword cannot label a record literal field), `YJz224`, `Ntx2TB`.

## Waiting on Ben

- **The compiler-toolkit study's leaves 3 to 7** (string primitives, `wb bench ir|lir` and function names, local reuse, a pass runner checked per pass, a planning leaf): `project/2026-12-06-compiler-toolkit-study.md`, "Proposed leaves". Not imported until he reads it; leaves 1 and 2 ride in `hmeV71`.

## Decisions made without Ben

| Call | Passed over | When the other would be right |
|---|---|---|
| A write through a Param's `.value` is refused (A080) | a local copy, documented | if packages often want a scratch copy |
| An event input `max 0` is refused (A081); a Param<int> outside i64 is refused | accept; saturate | — |
| Wires cross as JSON (kit/run's carry.js ported), read by the consumer's own reader | a Val-to-Val path | if wire traffic shows in a profile |
| Delayed and param wires deliver at T + 1 ms (or a clocked part's next instant) | kit/run's next instant | — |
| A trap stops one part, not the workbench | stop the run | if a part's output is meaningless alone |
| The composed record lives in wb-run (`wb_run::composed`) | the run in wb-workbench | — |
| The checker's part frames follow WORKBENCH.md: a braced `use` gives only its names | the looser list (every unit through the qualifier) | — |
| `wb play` with a log refuses `--workbench` and `--seed` (the log holds both) | flags override the log | if replays under another seed are common |
| A constant map or set is always scanned (never indexed): its index would outlive the run | an index built into the image (`HNw3H8`) | when a profile shows constant-table lookups |
| Constant initializers run on the IR interpreter once per (program, budget), memoized | lowering the init functions | if a program's constants are heavy and budgets vary per call |
| The bridge's scratch is an `UnsafeCell` with a SAFETY note | a busy flag (a throw would leave it set) | — |
| Native list `slice` joins `hmeV71`'s allowance | strings only, as written | — |
| The hook touches the check wasm after a successful build (a new crate edits the root manifests but relinks nothing) | drop root manifests from the stale check (a test pins them) | — |

**Ben's rulings (2026-12-06):** stage 3 fork A1 (keep `Node` for web markup and `Box` for solved panels) and fork B1 (typed where the core reads it; `style`, `class` and `d` stay `String`), recorded in the wb-ui plan.

## What landed (all on `main`)

| Commit | What |
|---|---|
| `732b5511` | rev56a's run worker fixes (cancel during start, a died worker replaced, an unreadable report a stop, stricter decoders); rev56b's encoder probes |
| `a64e1edd` | small56: each-port Programs on the IR, V605, A080, A081, Param<int> range, the bridge's `Rc` leak |
| `1626d1c4` `d64fea4d` `44d3c25d` | the composed run; non-pub parts lower on the IR; one part-frames list; rev56c's non-finite carry fix |
| `94a4a49d` `e4288ac2` `0c7b6a2d` | bench-lir slice 2 chain; rev56d's optional-in-loop `==` fix and identical-pointer skip; rev56e's dangling constant-map index fix |
| `6296e4af` `8853f94b` | `wb check`, `wb play`, `wb show`; rev56f's warnings, place and sibling-frame fixes |
| `e670934b` `5dddcdc9` | the wb-ui plan with Ben's rulings; VIEWS.md and the `view` package |
| `cd7efb48` | the compiler-toolkit study and `scripts/peg-profile` |
| `9061ce3a` | wb-panel (and, unnamed in its message, the hook's touch of the check wasm) |
| (wrap-up) | the stage 3 dogfood kit `scripts/bench-view-dogfood` and this handoff |
| `140a1a7e` | lirfix56: initializers charged and memoized, the args leak, optional map keys, shared host DAGs, the pair memo |

## Reviews and tests

- **Reviewed:** the session 55 carry-overs (`1fef5794`, `ad34f2d6` by rev56a; `8327ef77` by rev56b), the composed run (rev56c), the bench-lir chain (rev56d, rev56e: two serious wrong answers found and fixed), the CLI verbs (rev56f). small56's and fix56's work had the integrator's read (small changes).
- **Not yet reviewed:** `9061ce3a`, `140a1a7e` (above).
- **Suite budget:** the hook warned on every commit (cargo test 45 to 91 s, npm test 36 to 43 s, against 30 s each), always with agents building at the same time. Measure on a quiet machine with `scripts/suite-times/` before moving anything to prerelease.
- **Prerelease at wrap-up** (`npm run test:prerelease` on `140a1a7e` plus the dogfood kit, 5 min 2 s, agents idle): JS 483 of 483 passed; every Rust binary passed (291 result lines, 0 failed).

## In flight

Nothing. dogkit56 (`m1WBRI`, the stage 3 dogfood kit) was integrated at wrap-up; its VIEWS.md friction is a note on `XhmmRr`.

## Open

- **From earlier sessions, unchanged:** `7D8NGV`, `px0Cfx`, `9fvyzh`, `iv5Apm` items 3 to 7, `RRM33h`, `vYDMiX`, `45JHYc`, `GRb4XQ`, `MtAuiy`, `0U1UjY`, `KVRwbA`, `wCaxl0`, `ZCn9yq`, `Tzsnle`.

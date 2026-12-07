# Handoff: session 57 (2026-12-06)

Start with `job orient`, then this doc. It is current only if nothing was committed after the commit that adds it. Sonnet built, fixed and reviewed; Opus read the stage 3 dogfood (`read57`); Sonnet and Haiku ran its four blind legs.

**Compiled Bench is 60x faster on PEG, the suites are under budget, and stage 3's build has begun.** Compiled PEG went from about 4,284 to 65 µs a statement: native list `slice` (the bridge had copied whole arguments), a bridged call cut from 288 to 93 ns, and locals reused by liveness (the port's widest frame 759 to 67 locals, so it runs compiled at the default depth). A pass runner holds each LIR pass to bench-eval and names the one that breaks. `wb bench ir|lir` print the stages and compiled modules carry function names. The Rust suite runs in about 18 s (one test binary per crate) and the JS one in about 28 s. The stage 3 view dogfood ran (four legs, all passing unmassaged) and read57 changed VIEWS.md where they strained; key paths and write-back, the `ui` block with typed Controls and gestures (the view package built in, every checker rule of VIEWS.md tested both ways), and wb-ui (nodes, frame landing, the keyed diff to DOM patches, wb-abi VERSION 5) are built.

## Next

1. **Review first:** `65db2bcb` (key paths and write-back) with `8f8535be` (the `ui` block, decls57), the plan's batch. Point the reviewer at two of decls57's calls: a `ui` block may sit in another file than its `language` (the dogfood's layout needed it), and a gesture's payload is declared `String` but holds the real value through a checker and interpreter special case (`Ee8oso`: replace with a typed payload before views lower to another backend). Also not built by decls: Controls with `to:`, Controls for union ports, `.buttons` duplicate keys, `[gesture.range]` (the render check's W009).
2. **Stage 3's next lanes** (`project/2026-12-06-wb-ui-plan.md`, "What runs at once"): `grips` (`YP5ln0`), `controls` (`7YYwSz`), `panel-page` (`fhQrx9`) together, now that decls has landed (after the review in 1); wb-ui's README says what each needs (`listens_of`, `View::holders`; a wb-wasm export for rich events is stage's).
3. **Compiled Bench:** `3C9XR8` (native string primitives: PEG's bridged calls are `replace` 34,000, `startsWith` 20,802, `units` 9,201, `show` 6,800 per 400 statements; `micro.bench bridged` measures `startsWith`, so move it to another primitive when that one goes native), then `FqoENH` (plan the passes from the profile). Dynamic-argument bridged calls are ~123 ns: the rest needs a primitive id resolved once (bench-ir `call_prim`, bench-rt), not a trim. Slice 2's rest: `efz4L8`, `4t2h3R`, `hmeV71`.
4. **Measure the suites on a quiet machine** and tick `Tk9EGB`'s criteria (closed with them pending: every figure was taken at load 15 to 40).
5. **Small issues filed this session:** `Ee8oso` (above), `S4d5jm` (a box that stops being marked stays marked: an unmark opcode, wb-abi VERSION 6, rides with panel-page), `58T7Gs` (an `at` inside a lifted element is dropped silently: W007 or lift recursively), `Fnnkuq`, `sOLdwY` (kit/panel bugs), `fVLRCw`, `tgRyi4`, `tGdPim`, `9paduC` (checker tips the legs wanted).

## Waiting on Ben

Nothing blocks. Calls he may want to see, each easy to undo now: read57's y runs down unless an extent says `y: .up` (the kit flips) and `viewBox`/`Rect` retire (a drawing in a package's own units is a framed view); decls57's `ui` block may sit in another file than its `language`.

## Decisions made without Ben

| Call | Passed over | When the other would be right |
|---|---|---|
| One integration-test binary per crate (`tests/it/main.rs`) | cargo-nextest (a dependency) | if a crate's tests need separate processes widely |
| The web tests load a wasm-dev build of wb-wasm that the hook builds, and fail (never skip) when it is missing or stale | build the release wasm in the gate; keep skipping | — |
| A refusal for room (state memory, image, any instantiator code but -2) is not cached | distinguish a full table from a broken module (the page answers -1 for both) | if a broken module's retries show in a profile |
| A keyword labels any argument (`parse_args`), not only `.(…)` | record literals only | — |
| `wb play --json` reports fallbacks as a per-part `fallbacks` list; `engine` stays a word | one `engine_json` object | — |
| `wb bench ir|lir` print the whole lowered program of the entry | one function | — |
| The name section is on in compiled modules (`Names::Functions`, +2.7% on PEG); bare encoders stay free of it | a flag | if module size matters somewhere |
| A param held by a top-level `let` is a computed argument for write-back (H011) | write the `let`'s literal | if Lens Bench's Programs hold params in lets |
| The bridge's chunk lists are a flag-free `UnsafeCell` wrapper (a stack throw inside a RefCell borrow poisoned every later call) | RefCell | — |
| Write-back is a module of bench-eval | its own crate | — |
| A view's dropped property is written back to its empty state | leave it | — |

**From the dogfood (read57, recorded in the wb-ui plan's "Decided after the dogfood"):** Grips stay undeclared (Ben's ruling; the evidence supports it); `play(<input>, <value>)`; `gridRow`; `[land.y]`; `viewBox` retired; the stand-ins spelled out; VIEW-CODES.md split out.

## What landed (all on `main`)

| Commit | What |
|---|---|
| `b30b02d3` | web57: web tests on a fresh wasm-dev build, never skipping (aZTFgl); a stale run answer after a core restart dropped (5R8SZu) |
| `df8cb5c3` | rev57b's probes of 140a1a7e (no serious defect) |
| `6f7ff152` | small57: kind names always qualified, binary VERSION 2 (A3xl7c); keyword labels (R4mVUm); wb play replay and flags (YJz224, Ntx2TB); refusals for room not cached (qIDQrG) |
| `d48274f3` | slice57: native list and Bytes `slice` (hRb0Jg); the bridge's fixed cost, first half |
| `22e99bd6` | rev57a's wb-panel fixes (a scroll-fix panic, text measuring, deep props) and the hook's swallowed build failures |
| `dee05911` | the four legs, read57's findings doc and the view design changes (XhmmRr) |
| `da74664f` | see57: `wb bench ir|lir`, the name section (MKFADA) |
| `65db2bcb` | paths57: key paths, targets and write-back (Slwxcq) |
| `d7563d3c` | bridge57: a bridged call under 100 ns (UGO1tU) |
| `dea81c2c` | suite57: one test binary per crate, slow tests to prerelease (Tk9EGB) |
| `fafa74e1` | locals57: locals reused by liveness (UTWNC0), the pass runner (JkU0ws) |
| `4293c8d2` | nodes57: wb-ui and wb-abi VERSION 5 (GAEzSC) |
| `f2c44b2a` | rev57e's wb-ui fixes |
| `f993261e` | rev57c's bridge probes (no bug; two comments corrected) |
| `4a000203` | rev57d's differential fuzz of reuse-locals (no wrong result; the seeded test missed a loop range cut two short) |
| `8f8535be` | decls57: the `ui` block, typed Controls and gestures, the view package built in (ISmgvO); map keys quoted in path addresses |

## Reviews and tests

- **Reviewed:** `9061ce3a` (rev57a), `140a1a7e` (rev57b), `d48274f3` and `d7563d3c` (rev57c), `4293c8d2` (rev57e), `fafa74e1` (rev57d).
- **Integrator's read only:** `65db2bcb` and `8f8535be` (next session's first review), `6f7ff152`, `da74664f`, `dea81c2c` (mechanical), `dee05911` (docs).
- **Prerelease at wrap-up** (`npm run test:prerelease` on `8f8535be`, 195 s at load 5 to 7): JS 707 of 707 passed; every Rust binary passed except two of rev57e's ignored red probes, named without the `red_probe_` prefix the run skips by; renamed in the handoff commit (`cargo test -p wb-ui --test it -- --ignored --skip red_probe_`: passes).
- **Suite times:** Rust 18 to 19 s per commit after `dea81c2c` (it was 50 s quiet, 55 to 99 s under load); JS about 28 s at load 23 to 25.

## In flight

Nothing. Every agent was integrated; no worktree is left.

## Open

- **From earlier sessions, unchanged:** `7D8NGV`, `px0Cfx`, `9fvyzh`, `iv5Apm` items 3 to 7, `RRM33h`, `vYDMiX`, `45JHYc`, `GRb4XQ`, `MtAuiy`, `0U1UjY`, `KVRwbA`, `wCaxl0`, `ZCn9yq`, `Tzsnle`, `HNw3H8`.

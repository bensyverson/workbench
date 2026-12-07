# Handoff: session 59 (2026-12-06)

Start with `job orient`, then this doc. It is current only if nothing was committed after the commit that adds it. Sonnet built, fixed and reviewed; Opus profiled (`prof59`, `fmspike59`) and built the map lookups (`maps59`) and the uniqueness-test hoist (`hoist59`).

**Lens Bench now lives in the page, and compiled Bench reached JavaScript's speed on PEG.** The render check (no build per send value), the live views (a Grip drags through the run and commits one undoable edit), panels, Controls on panels and devices (wb-abi VERSION 8) landed, each reviewed. Compiled PEG runs at 0.77x to 1.09x warm JavaScript; map lookups now hash once and a `default:` change looks its key up once. The FM spike found the gap to JavaScript (the uniqueness tests' copy arms in FM's loop), and the `unique-loops` pass (`5ee8dfcc`) hoists them: FM with `sin` replaced takes 0.46 of its old time, `fm.bench` 0.76.

## Next

1. **The live page's memory: `AwBTjS`** (HIGH). Every preview frame keeps its checked texts until the Live drops (~2.6 MB a frame; a 10 s drag ~1.5 GB, which wasm never gives back). wb-run's `Store` is append-only and `Run` parks every rebuilt epoch. page60 proposes an `unsafe` `Store::release` plus `Run::release_parked` for epochs nobody can rewind to, keeping only the text in force, the drag base and the preview; a design call for an Opus leaf (the alternative: the run and cache owning their `Checked` by `Rc`). Red probe: `crates/wb-core/tests/it/live_review.rs` `red_probe_a_long_drag_does_not_grow_memory_with_every_frame`.
2. **The rest of `p8UBsO`** (its latest note): the generated controls view, a panel `bind` slider's range (`target_of` is `None`), a caller for `visibleOf`, and a published-artifact screenshot (pLS: no agent here can view a published page; Ben, or the next session with a browser). Then `9JSkO1` (a Control's preview is not dropped on a view change) and `tAlsUn` (device gestures never open: `Control.to` is unset in Live; a device commit would log twice).
3. **Compiled Bench:** `hmeV71` (slice 2 measured), with the steady-state tools. The parked candidates re-measured on the hoist branch read ticks 0.94 and index checks 0.96 of `fm.bench`, under the 0.90 un-park bar (O1KieL's note). `1xSV57` (session modules never mark their use: eviction among them is arbitrary).
4. **Issues filed this session:** `6XtG2t` (int constants as a param's `in:` bounds refused with A007), the three above, `1xSV57`.

## Waiting on Ben

Nothing. Ben ruled on the core's size this session (migration plan, "Ruled again 2026-12-06"): 1.88 MB gzipped is reasonable; keep one module, keep the size down, revisit if it grows much beyond 2 MB. After page60 it is 1,930,213 bytes.

## Decisions made without Ben

| Call | Passed over | When the other would be right |
|---|---|---|
| A bound panel slider's range comes from its Control (`play`); a `bind` slider from the host's `target_of` | one source for both | — (a `bind` has no Control) |
| One `Literal` in wb-base for the player and the write-back | f64 only | — (int knobs need Int) |
| A write-back past the place's width, `in` range or 2^53 is refused (H012, `OutOfRange`), never clamped | clamp | if kit/page's H012 ever clamps |
| Each compiled session keeps an image of its module's run block (lir59) | close the old epoch's session first | if sessions of one module never interleave (they do: trial, parked builds) |
| The render check's build counter lives in bench-eval (thread-local) | wb-run | — |
| Timing tools re-exec under `node --no-liftoff` by default (`--liftoff` for the old) | in-process flag (aborts node 26) | — |
| The page's own codes are `WB` (WB001: views could not open) | a one-letter family | if a registry wants one letter: all are taken |
| Device payloads are JSON in `Event.value` (ABI 8) | a typed DeviceEvent | if devices grow |
| `unique-loops` hoists the test to the loop's entry (one extra copy where the loop never writes) | versioning the loop (exact copies) | if copy counts or memory must match bench-eval exactly (versioning cost V8 most of the gain: 0.86 vs 0.48) |
| A finished agent's claimed leaf is closed with `job done <id> --as <agent>` | wait for expiry | — (Ben's tip) |

## What landed (all on `main`)

| Commit | What |
|---|---|
| `dbcf0dc3` | rev59: `units` read past a string block's end; probes for 459c2ba1, 1c92f2f8 |
| `4a08c925` | ui59: integer `.number` (4Ul5sN), typed param range (PnbgJI), panel slider from its Control (iItdV9), one Literal (B7rkXy), Held::route releases (CTO0kg) |
| `a8980a42` | render59: preview samples with no size (S7DSZO), the render check (4P8z8U) |
| `28c0888c` | lir59: `rng.next()` lowered; the parity bar through real wasm (4t2h3R); run block per session (SRn2lN); checkpoint writes (PbAbwX) |
| `cc3a2984` | ui59: write-back refuses past width, range, 2^53 (CH9uEh, mBUyxP) |
| `a1ca0bc7` | prof59: the re-profile and four leaves (zLuoKO) |
| `42ed78b9` | steady59: steady-state timing tools (T0zqn3) |
| `51a26c2e` | rev59b: a discarded session's live count; interleaving and rng probes |
| `1b31c44f` | w009: W009 for a bound input (RebHKl); one param-range reader (ExBlkp) |
| `302d3f2f` | page59: live views, Grip commit, Lens Bench (`examples/lens-bench-live/lens.bench`), WB001 (part of p8UBsO) |
| `b9da5ce0` | maps59: map_slot hashes once, index grows from stored hashes (W1lvFU); `default:` one lookup (3QzFpt); Ben's size ruling |
| `86689e04` | rev59c: four live-view faults; files AwBTjS |
| `0f4e6acc` | rev59d: a `default:` window per statement |
| `515c6ddb` | fmspike59: FM's generated-code costs (YndkFZ), leaf O1KieL |
| `c61cbb80` | page60: panels, Controls, devices (ABI 8), bundler fix (part of p8UBsO) |
| `3d653ddd` | rev59e: gamepad buttons, a device gesture's wake |
| `5ee8dfcc` | hoist59: the unique-loops pass (O1KieL) |

## Reviews and tests

- **Reviewed:** 459c2ba1 and 1c92f2f8 (rev59), 28c0888c (rev59b), 302d3f2f (rev59c), b9da5ce0 (rev59d), c61cbb80 (rev59e).
- **Integrator's read only:** `4a08c925`, `a8980a42`, `cc3a2984`, `1b31c44f` (wb-ui, bench-eval write-back, render check) as one surface, and `5ee8dfcc` (the unique-loops pass, bench-lir) as another. Review these first next session.
- **Prerelease at wrap-up** (`npm run test:prerelease` on `5ee8dfcc`, load 7.8): passed, exit 0; JS 707 of 707, every Rust binary green.
- **Suite times:** under three to five agent builds the hooks ran Rust 33 to 56 s and JS 45 to 56 s, over both 30 s budgets; not measured quiet.

## In flight

Nothing. Every agent was integrated; no worktree is left.

## Open

- **From earlier sessions, unchanged:** `7D8NGV`, `px0Cfx`, `9fvyzh`, `iv5Apm` items 3 to 7, `RRM33h`, `vYDMiX`, `45JHYc`, `GRb4XQ`, `MtAuiy`, `0U1UjY`, `KVRwbA`, `wCaxl0`, `ZCn9yq`, `Tzsnle`, `HNw3H8`, `58T7Gs`, `Fnnkuq`, `sOLdwY`, `fVLRCw`, `tgRyi4`, `tGdPim`, `9paduC`, `Ee8oso`, `Tk9EGB`.

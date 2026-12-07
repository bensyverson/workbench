# Handoff: session 58 (2026-12-06)

Start with `job orient`, then this doc. It is current only if nothing was committed after the commit that adds it. Sonnet built, fixed and reviewed; Opus planned the passes (`passes58`) and built the borrow rules (`borrow58`).

**Stage 3's wb-ui leaves before the live page are all built and reviewed, and compiled Bench is about 2.5x faster again.** Grips, Controls, panels in the page, the record drag and `wb preview` landed, each reviewed, with one fix round (six gaps) after the first review; wb-abi went to VERSION 7 (MEASURE and UNMARK_BOX at 6, a typed `under` list on `Event` at 7). Compiled PEG went from about 60 to 15 µs a statement: native `replace`, `startsWith`, `units` and `show` (bridged calls 71,605 to 802), then `inline-rc` (the fast paths of dup, drop and unique in the LIR, 0.63x) and the borrow rules in the lowering (0.91x; null drops 947 to 0). Resident compiled sessions keep a running Program's state in compiled memory, hashed where it lies, and wb-run plays on `--engine lir|wasm`.

## Next

1. **The live page** (`p8UBsO`): every piece it wires now exists as a library with no host. Its notes list what to wire: `Session::measured` and a wasm export for the panel widths, a `GripHost` adapter (lift `crates/wb-ui/tests/it/grips/rig.rs`), a `Seams` adapter for Controls, a dispatcher that routes pointer events by pointer id and keeps a Cancel whose node it no longer knows, a wb-abi device event for `web/devices.js` (and the lock for MIDI and gamepad), CSS for `wb-disabled` and the `.wb-panel` host, and fhQrx9's moved criterion Ln7 (a browser screenshot of a panel). The render check (`4P8z8U`) comes first: it is unblocked now that drag and panel-page are done.
2. **Compiled Bench:** `zLuoKO` (re-profile after the two passes and detail the next; the plan's leaf results name map lookups, `parseExpr`'s inout moves, FM's `sin`, and a last-use move worth about 250 dups a statement). `4t2h3R`'s two open criteria: the seeded scenario runs compiled (needs `rng.next()` lowered) and the legs and cut budgets through wb-run on wasm. Then `hmeV71` (slice 2 measured).
3. **Issues filed this session**, by surface: wb-ui (`B7rkXy` play::Literal twin, `PnbgJI` param range read from text, `iItdV9` slider range, `CTO0kg` a second press by one pointer drops a trigger's release), `4Ul5sN` (int-valued `.number`: a design call), `S7DSZO` (preview samples tied to no view: a design call for the spec), `PbAbwX` and `SRn2lN` (resident sessions: a failed checkpoint write ignored; an epoch rebuild of an unchanged program always falls back). `Ee8oso` is wider than known: a view can construct `Gesture.send` with a String record by hand (rev58a's probe).
4. **Measure the suites on a quiet machine:** every commit this session ran Rust 30 to 50 s and JS 47 to 55 s with three to five agent builds at once (`Tk9EGB` is closed with its criteria pending for the same reason).

## Waiting on Ben

Nothing. Ben ruled on both design calls after the wrap-up (`70dd4493`, `67281a92`, and this doc is still the starting point): `4Ul5sN`, yes, an integer knob and slider (`.number` takes `int in`); `S7DSZO`, a preview sample is a situation with no view and no size (`preview <sample>()`, sizes per view). Both are spec changes recorded in VIEWS.md and on the leaves; the checker and `wb preview` still take the old forms until those leaves are built.

## Decisions made without Ben

| Call | Passed over | When the other would be right |
|---|---|---|
| No curve-following Grip kind yet | a circle-through-vertex kind, or a Bench function from travel to value | once Lens Bench is live and a radius drag feels wrong |
| Write-back follows the place's type, read from the held value: an Int into a float place writes `3.0`, a whole F64 into an int place `8`, a fraction there is H012 | refuse every mismatch | — |
| `.triggers` velocity's range lies inside 0...1; at most `count` keys (kit/define's rule) | exactly 0...1; exactly `count` keys | — |
| Generated buttons and triggers send down and up (an internal Hold gesture no package can write) | one record per click | if VIEWS.md gains a held-press gesture |
| A person's commit ends a device gesture it overtook | kit/page's behavior (the device settles over it) | — |
| The node ids under the pointer are a typed list on wb_abi's Event (VERSION 7) | a space-separated string in `value` (the agent's first take) | — |
| Controls round with grip_math's `round_number` (JS `Math.round` ties) | Controls' own copy (Rust's half away from zero) | — |
| A panel's slider range comes from `PanelOptions::slider_of` for now (filed) | read from Bench, which has no field for it | — |
| `wb preview` takes a Bench file only | a workbench part's view | when the composed run exists |
| inline-rc inlines every site (+41% module) | a shared out-of-line fast path | if module size or compile time matters |
| EMITTER_VERSION not bumped for inline-rc or borrow | bump | if a module cache is ever persisted |

## What landed (all on `main`)

| Commit | What |
|---|---|
| `79b3f197` | rev58a's fixes to paths and decls: list elements, a comment after a minus, a second ui block in another file |
| `459c2ba1` | prim58: native `replace`, `startsWith`, `units`, `show` (3C9XR8) |
| `9047bcbe` | controls58: Controls (7YYwSz) |
| `1c92f2f8` | fix58: write-back by the place's type (n7uMsB); `.triggers` checks (INB4gg) |
| `fe010f8b` | grips58: Grips (YP5ln0) |
| `02930ff7` | panel58: panels in the page, MEASURE, UNMARK_BOX, VERSION 6 (fhQrx9, S4d5jm) |
| `4da4407c` | rev58c: a click during a width wait sent the next state's gesture |
| `63ae12b9` | passes58: the passes plan, scripts/lir-counts (FqoENH) |
| `34176a3e` | rev58b: optional fields refused, toggle keys held after a blur |
| `105741f8` | rc58: inline-rc (wN6DSr); parity_passes checks live blocks |
| `967a7aca` | preview58: `wb preview` (Eur5Yi) |
| `945c2453` | wbfix58: six Grip and Control gaps |
| `f79c269d` | resident58: resident sessions (efz4L8), wb-run on lir and wasm (4t2h3R, partly); the hook builds wasm_replay |
| `2e2b60c0` | drag58: the record drag, VERSION 7 (4bnedq) |
| `0b30393d` | borrow58: the borrow rules (MbfPxK) |
| `4f240e6d` | rev58d: a stale session id released a newer session's module |
| `279b1437` | rev58e: a stale device gesture settled over a person's commit |
| this commit | rev58f's 21 borrow probes (no bug found), and this handoff |

## Reviews and tests

- **Reviewed:** `65db2bcb` and `8f8535be` (rev58a), `02930ff7` (rev58c), `fe010f8b` and `9047bcbe` (rev58b), `f79c269d` and `105741f8` (rev58d), `2e2b60c0`, `945c2453` and `967a7aca` (rev58e), `0b30393d` (rev58f).
- **Integrator's read only:** `459c2ba1` (native string primitives, parity-tested at every cut budget), `1c92f2f8` (write-back kind, `.triggers`). Review these first next session, with the next bench-lir change.
- **Prerelease at wrap-up** (`npm run test:prerelease` on `279b1437` plus the rev58f probes): passed, exit 0; JS 707 of 707, every Rust binary green.

## In flight

Nothing. Every agent was integrated; no worktree is left.

## Open

- **From earlier sessions, unchanged:** `7D8NGV`, `px0Cfx`, `9fvyzh`, `iv5Apm` items 3 to 7, `RRM33h`, `vYDMiX`, `45JHYc`, `GRb4XQ`, `MtAuiy`, `0U1UjY`, `KVRwbA`, `wCaxl0`, `ZCn9yq`, `Tzsnle`, `HNw3H8`, `58T7Gs`, `Fnnkuq`, `sOLdwY`, `fVLRCw`, `tgRyi4`, `tGdPim`, `9paduC`.

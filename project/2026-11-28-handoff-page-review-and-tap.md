# Handoff: the 599bf88 review, the page's four reports, and sleepy

*2026-11-28, end of session 10. Picks up after [the host page handoff](2026-11-27-handoff-host-page-wired.md) (`608a09a`). This session's commits are `4c6b802..` HEAD.*

## Needs Ben's eyes

- **One report was not reproduced: "Diagnostics: 1 badged, but not listed."** The count and the list agreed on the draw page at load, after the old slider error, with the Gameboy profile, with the particles preset, on the URL profile, and on the lens page. A screenshot or the click sequence would let the next session chase it; there is no issue filed for it.
- Nothing else in kit/page/host needs a hand check any more: **`sleepy` is installed** (`/opt/homebrew/bin/sleepy`), a headless WebKit browser with `load`, `open`, `shot`, `eval`, `fill`, `click`, `press`, `query`, `console`, `dom`, `ax`, `wire`. Agents can drive the page themselves. See "Using sleepy" below.

## What happened

1. **`599bf88` reviewed** (reviewer-drift-86, worktree removed). It found a **medium, fail-open**: `run.jumps` counted *calls*, not moves of `run.T`, so a no-op `step`, `runUntil`/`advance` already reached, or a refused `advance(-1)` still reset the driver to a preview's 1 ms stamp: 120 frames of 1/60 ended at T = 2.159 again, and at sub-`MIN_FRAME` wall the display stalled. Confirmed independently; fixed in `e2b63c4` (leaf `iIwALj`): each run-control call raises the count only when `run.T` moves, and a rewind to the same T (still a branch that drops logged-ahead inputs) counts nothing. Reproductions kept in `kit/run/test/jumps.test.js`; `jLEeBY` marked reviewed.
2. **The two lows** closed in `4c6b802`: `9gOw7t` (a same-key rebuild of a stopped demand part made an empty instant; `reachesDemand` now needs a running part or a changed content key) and `A1eqGG` (non-finite write-back values are H012; `writeBack`/`writeBackAll` take no `step` option, since the caller rounds with bounds).
3. **Ben's page review** produced four reports. Three reproduced and fixed in `4e3a063`:
   - **The time scrubber's LOAD error** (`D7Pxuk`): `toQ` accepted a float only when a continued fraction approximated it with a denominator ≤ 1e6, so `0.932803702893797` threw. A finite number with no simple fraction now snaps to the nearest microsecond; exact times are unchanged.
   - **No D-pad / S120** (`wRILOW`): the recorded glue never wired the maze's declared `pad`. The host README's example is now `playable.js` (the same composition plus `page.out.pad → dungeon.in.pad`); the hand-in `workbench.js` stays untouched because `scripts/m4-trial/test/check.test.js`'s T022 case and the host session tests read it.
   - **S401's from/to** (`0Ti4Tf`): when the shown output's own builder writes the refused kind, both sides named one output; `formatDiagnostic` now prints no side lines in that case.
   The fourth, the diagnostics badge, is the open item above.
4. **"Sometimes the game ignores arrow key or d pad input"** (`Jz0VaJ`, `293b72c`): a press and its release shorter than the maze's 1/8 s tick both apply at one instant, and the runtime kept only the last pad record, so the release won. The maze runtime now counts any direction true in an instant's pad records as held for that step, while the pad it carries forward is the last record: a tap moves one cell and does not stick. Reproduced and verified with sleepy; manifest rehashed; `scripts/draw-trial/README.md` records it as a playability fix to the hand-in package.
5. **Stale-page report**: the server needed no restart; a browser can keep an old `wb-package.json` and an old module that still match each other. The host now fetches packages and glue with `cache: "no-store"` (`4139580`), and the host README says which URL is playable and that the editor header (`PLAYABLE.JS` vs `WORKBENCH.JS`) names the glue.

## Decisions made by the integrator

1. **The recorded hand-in stays evidence.** `workbench.js` and its packages are not re-wired for the demo; `playable.js` sits beside it. Only the maze runtime gained the tap latch, documented as a playability fix (the trial checkers hold directions for seconds and are unaffected).
2. **A finite time is never refused for its denominator.** Any finite number is a run time (nearest microsecond when no simple fraction exists); this is the kit's contract for a host's slider or clock.

   > **Corrected 2026-11-29** (leaf `5Srndk`, reviewer-ledger-87): the rule as built was not monotone. A float with no simple fraction went to the nearest microsecond while a float within 1e-12 of a fraction kept it, so `toQ(0.3333334)` (333333/1000000) came before `toQ(1/3)`; `runUntil(0.3333334)` stopped before the 1/3 tick, an input at it after `runUntil(1/3)` was refused, and a tiny negative float with no fraction got the "finite number" message. The contract now is: any finite time of at least 0 is accepted and the map is monotone. A float within 1e-12 of a fraction with a denominator up to 1000 is that fraction; any other goes to the nearest microsecond held strictly between its two neighboring such fractions (`kit/run/seconds.js`). Fractions with a larger denominator (up to a million before) are no longer kept from a float, and are still exact as rational text or `{ n, d }`.
3. **The run's jump count follows the place, not the call.** A no-op call and a same-T rewind count nothing, because resetting the driver to an unchanged (or preview-shifted) T is what caused the drift.
4. **The host fetches fresh.** The page is a development tool; no-store on its package and glue fetches. Kit modules are ordinary imports and still want a hard reload after a kit change.

> **Corrected 2026-11-28** (leaf `0w5Phr`): a hard reload was not enough in practice — Ben's page still ran the pre-fix `scheduler.js` and reported the old `toQ` error at its old line 58. [scripts/serve](../scripts/serve/README.md) now serves the repository root with `Cache-Control: no-store` on every response, and the page READMEs point at it; `python3 -m http.server` stays the alternative that needs a hard reload after a kit change.

## What landed

| Commit | Leaves | What |
|---|---|---|
| `4c6b802` | 9gOw7t A1eqGG | No empty instant from a same-key rebuild of a stopped part; non-finite write-back H012, no step option |
| `e2b63c4` | iIwALj | `run.jumps` counts only moves of `run.T`; no-op calls cannot restart the preview drift |
| `4e3a063` | D7Pxuk wRILOW 0Ti4Tf | Float times snap to the microsecond; `playable.js` demo with the D-pad; S401 prints no self-side |
| `293b72c` | Jz0VaJ | The maze latches a direction pressed within an instant: a tap moves one cell |
| `4139580` | | Host package/glue fetches bypass the cache; README says which demo is which |
| `1c0d8b1`, `180fa7c`, `d561dfa` | | Job-log records |

## Review

- **Reviewed:** `599bf88` (reviewer-drift-86).
- **Unreviewed:** `4c6b802..HEAD` — the two lows, the jump fix, the three page fixes, the tap latch, the cache change, and this handoff. **Review that range first next session.** The subtle ones: the jump rule (movement, not calls; a same-T rewind), the tap latch's one-step/not-stuck semantics, and the write-back API change (a stale caller's `step` is now ignored).
- The page fixes were verified in sleepy by their author; that is not independent review.

## Prerelease

`npm run test:prerelease` at `4139580`: 19 tests, 19 pass, 37 s. The planted faults are unchanged: JS 24/26 and GLSL 21/24, the same five escapes. The fast suite is 3,401 tests in about 12 s; `AGENTS.md`'s figure is updated.

## Using sleepy

Serve the repo root (the session's server may still be on 8765; check and kill if not wanted), then:

```
sleepy open 'http://127.0.0.1:8765/kit/page/host/index.html?workbench=/scripts/draw-trial/massaged/2026-11-26-compose/playable.js' --name demo --wait-for canvas
sleepy query --session demo --selector '#controls' --format text     # the D-pad
sleepy eval --session demo --file probe.js                          # read the State pre, dispatch keys
sleepy console --session demo
sleepy close demo
```

A page opened in a session starts paused for a scrub; click `#pause` to play, and `#lock` first if the "Click to start" overlay is up. `sleepy press` sends real keys but cannot hold one; dispatch `KeyboardEvent`s from `eval` (with a `setTimeout` wait) to hold a key. The **closing page dogfood** (the 11-27 handoff's next item 2) no longer needs a browser decision: a leg can check the DOM-free modules and a human (or an agent driving sleepy) can check the page.

## Open

- The diagnostics badge report (above).
- **CPU tier stage 1**: not started; the draft's stages and rulings are ready ([the CPU tier draft](2026-11-27-cpu-tier-draft.md)). It is the next substantive unit.
- **`layoutOf` in `main.js`** (the 11-27 handoff's item 3) is still not wired; the screenshot in the host README still shows the old hand-in page.
- The 11-27 handoff's known limits stand (a param preview redraws at the part's next step while paused; `main.js` fixed columns; the pick's `map` and a points `curve` are not built; a trackpad two-finger drag is a wheel).
- The backlog is unchanged; nothing there was un-parked.

## Next

1. Review `4c6b802..HEAD`, then fix what it confirms.
2. Ask Ben for the diagnostics-badge state.
3. Start **CPU tier stage 1** (designed, ~1,200 production lines plus ~700 test lines across lower/ir/interp/emit-js), with Knuth–Plass as its test.
4. `layoutOf`, and the closing page dogfood with sleepy.

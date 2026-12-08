# Handoff: session 67 (2026-12-07)

Start with `job orient`, then this doc. It is current only if nothing was committed after the commit that adds it. Ben asked to push as fast as possible toward a fully functional workbench and to fan out wide (same file is fine when methods differ). This session ran three waves of agents (about 20) and landed everything below on `main`.

## Headline

Lens Bench works end to end: 21 of 22 COMPLETE.md items were shown by screenshots in one page build (project/2026-12-07-lens-bench-screenshots-findings.md), and the 22nd (Presets in the Run pane) and the five issues it found are fixed. The artifact is republished (private) at f655556d: https://claude.ai/artifact/YCU7EBwPc3ZgUhpN6pBW2Z (later commits are not in it: rebuild and republish next session; command in the session 65 handoff, and `scripts/lens-bench-shots/` checks a build headless).

## What landed (all on `main`, from 402073f0)

| Commit | What |
|---|---|
| b30a54f1, fe9e6f28 | reviews of 460fb195 and fb66fead/553a7ca8/3aa2229a: `to: none` dead Control; write-back into a nested record's call |
| a23ba0d6 | a refused preview keeps the drag; a pick replay is not an input; two releases compose (RLUfC1) |
| 842221cb | the agent's `play(until, inputs)` and `wb play --input` (DyX5m2) |
| aa8bf90f | the Lens Bench screenshots run (fZPWjP) |
| ff4365bd | a trapping `label:` falls back, findings track a held gesture (bjU3w5, CMWhb8) |
| 6786d3f2 | bench-gpu closed (AB2Tus) |
| b35b515a, 07edbe13 | the control-to dogfood: kit, four legs (all pass, difficulty 1-2), findings; a `.button` may `send` |
| 7285c806 | the Run pane shows Presets and Tests (lQh6js) |
| 0ff460ea | `param(…, curve: .log)`; continuous linear sliders (AE6U9Q, lNuiU0 in part) |
| 8f018996 | parts compiled in the run worker, shared check, build-key memo: preview ~105 → ~37 ms wasm-dev (7ifUxY) |
| 71a3ee55, d0aaf608 | heartbeats, watchdog on silence, "updating" mark (UMQGmf) and rev67d's fix |
| aca1d8a8 | the LIR's declared-key read: the FM synth's N004 (vQIVVL, measurement) |
| 2a858137 | a package `page` entry for a Program's layout; a composed workbench plays sound; S122 retired (bZwztV) |
| abe1ae4d, (rev67c) | a `to:` Control writes a package file: commits are file lists, ABI 17 (vv4Gs1); rev67c's mid-drag text job fix |
| f655556d | tab strip wraps; Lens Bench plots laid out for the smallest cell (sFaWEs, QQvpsr) |
| b630047f | `.points` on a record's list commits; builder lists keep `max` (TEdKgK) |
| 17a6a572 | `shows: (st) => st.<path>` on a Control; a Control's slider honors `curve:` (Mgvthk) |
| 0bcaa0ac | a Grip and a bound input write a package file's literal (N1gler) |
| 883d5323 | the compiled engine's cache keyed on a program's shape: preview ~37 → ~25 ms wasm-dev (load 11-13), 7ifUxY closed; the FM synth's edited open 48.6 → 10.6 ms |
| b748a6be | a single Program's live run on the compiled engine (FM synth: 74 ms of work per second of audio, six keys); LirSession verifies at open (vQIVVL) |

## After the first wrap-up (Ben was still testing)

| Commit | What |
|---|---|
| 235eeeb8 | the updating mark follows the oldest owed call's age, not "anything owed" (loRuJ5, fmlag67) |
| cb53d01f | a `to:` Control may target an optional place: `none` is auto, a value an override; an auto checkbox; `.<f>(none)` on an optional builder field (vbO7WN, Ben ruled yes) |
| 4f83fcab | a live view is redrawn only when the state fields it reads moved (`Checked::view_reads`, `drawn_on::DrawnOn`); display frames paced to at most half the run worker (`web/frame-pace.js`): FM frame 10.3 → 2.8 ms (loRuJ5, frames67) |
| dda67e28 | Lens Bench's sensor and the FM synth's fixed Hz use the auto (vbO7WN, auto67) |

Both pages are republished at dda67e28: Lens Bench https://claude.ai/artifact/YCU7EBwPc3ZgUhpN6pBW2Z and the FM synth https://claude.ai/artifact/TMrgS3upHiaDMeYtZy9fke (private). Ben tests on an M1 Air (this machine is an M5 Pro): the FM synth fell behind there before 4f83fcab; whether it keeps up now is his test (loRuJ5 stays open for it).

## Rulings made by the main thread (for Ben to check)

- **A `.button` may `send`** (both Haiku legs drew a div because VIEWS.md said no; no code refused it). `send` on input/select/textarea is now W007.
- **`shows:` on a Control** for a form value that follows state (Lens Bench's Image plane after Best focus). It is its own binder over the state, not a `Path`.
- **A trapping `label:`** falls back to `readable()` per member and reports WB008/W001; the Control is never dropped.
- **A Preset opens the example alone** (as before), leaving the workbench; a preset that replaces the workbench's design is the alternative.
- **One audio part heard**: the first in `.part` order; others silent without a finding.
- **Program layout** is a `page` entry in the package's `ui` block, not a one-part workbench (B020 would refuse the FM synth's 13 patches).

## For Ben

- `.number(to:)` on an optional target (`f64?`) is A086 today: allow it?
- The 34 ms preview target is met (~25 ms wasm-dev, measured at load 11-13 by cache67); no low-load figure was taken.

## Next, in order

1. **Hear Ben on the M1** (loRuJ5): if the FM synth still drops out, read the status line's underrun count; `scripts/page-cadence` measures at a slowdown.
1. **Review the unreviewed commits** (review.md triggers: 883d5323 is fail-closed, a cache hit must never run a stale module): 883d5323 (shape cache and `rebase`: a hit's tables, param copies in the image, pinned modules), b748a6be (Live on the compiled engine, recovery), 0bcaa0ac (Grip `Basis`, versions held per preview frame), 17a6a572 (`shows:` checker and forms), b630047f (`.points` write-back), 07edbe13 (W007 for send on input/select/textarea), and after the wrap-up 4f83fcab (view_reads: a missed read is a stale view), cb53d01f and dda67e28 (optional targets, write-back of none), 235eeeb8. Reviewed this session: everything before them (rev67a-d).
2. **Gul247**: give the slow probe a workbench that stays slow (the interpreter fallback), and un-skip it.
3. **jcBBA5**: the heartbeat counts steps per call; recommendation in the leaf (a thread-wide running count).
4. **The duplicate generated pane in a page entry** (rev67c finding 2, red probe in rev67c_probes.rs).
5. Rebuild and republish the Lens Bench artifact from `main` (it is at f655556d), and publish an FM synth page now that it plays compiled.
6. **8Nsqmz** (packages by bare name) when the language is next touched; **r5jDw0** (retire the JS kit) is the container's last step.

## Open

- **Auto follow-ups** (auto67): a sensor drag writes a builder literal, not a param: check it still hits the compiled engine's shape cache (a miss is a recompile per preview, ~10 ms); the format menu keeps showing the last preset while an override is in force (the readouts say custom); the FM fixed-Hz row shows "auto" twice (value label and button).

- **Prerelease at wrap-up** (`npm run test:prerelease` at b748a6be): test:kit 5,270 (5,243 pass, 27 skipped, 0 fail); prerelease JS 710 with 2 failures, both premises the session's own changes overturned, fixed in the handoff commit: review55a's "programs that differ only in a param's start do not share a module" now holds that they share one (the shape cache, 883d5323); the slow-probe test is skipped naming Gul247 (examples/slow runs compiled since b748a6be, 168 ms an update, so it no longer outlasts the watchdog). Rust ignored tests: no failures.

- **Nothing in flight**: every agent of this session is integrated; no worktrees remain.
- **Filed this session**: jcBBA5, rev67c's duplicate-pane leaf. Not done and noted: a sensor slider moved under a preset does not switch to custom (lNuiU0's note); an omitted points field in a step refuses (TEdKgK's note); `Drawn::same` treats -0 as 0 (CMWhb8's note).
- **Flakes under load** (load 20+ from many agents): bench-syntax `many_lambda_probes_are_not_quadratic`, web `host-page` "work a call left…", wb-core `review64_probes::a_runaway_function_pick_does_not_hold_the_worker`. Each passed alone.
- **Worktree agents report npm failures** from missing wasm-dev artifacts in a fresh worktree; the hook on main is the gate.

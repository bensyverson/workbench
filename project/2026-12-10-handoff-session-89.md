# Handoff: session 89 (2026-12-10)

Start with `job orient`, then this doc. It is current only if nothing was committed after the commit that adds it.

## Headline

**Stage 2's host contract is built: file input, `persist` and `Save` all landed.** What is left of it is hand checks in a real artifact, a review of the last commits, and its dogfood (`TLEmW5`). The primitive bridge is retired, so stage 3's `--engine c` (`ezkTAJ`) is unblocked.

## What landed (2ce44cae..980f955c)

| Commit | What | Reviewed |
|---|---|---|
| df138d4b | `OU29KE`, `yQpEC6`, `1j3grZ`, `r14QsO` (Qwen and the main thread) | integrator read |
| 70d20002 | file input in the page and `wb run` (`ksOMyy`); the slow-run drift log (`7PoNg8`) | rev89a |
| 73b22a77 | `persist` (`4xbe9f`) | rev89b |
| 31ddc47b, 847bea81 | review fixes | integrator read |
| d462fe3b | the bridge retired, C's depth ceiling (`czgkt5`, `sc5btn`) | rev89c (nothing serious) |
| 7580f7e1 | `persist` data loss: six paths (`zPxHfW`) | **not reviewed** |
| 980f955c | `Save` (`w84dDN`, left open for 77w) | **not reviewed** |

## Next, in order

1. **Review 7580f7e1 and 980f955c** (both write outward: a store, a file). Also give 847bea81's new refusal (a drop on a part whose Control is hidden) a fresh verifier.
2. **Hand checks in an artifact** (needs a browser, and Ben for the download dialog):
   - `4xbe9f` uGB: a persist value survives a reload, and a first visit with an empty store saves. `web/keep.js` treats a `db` read with `metadata.fromCache` as unreadable; if a real first visit answers that way, no new person ever has anything kept.
   - `w84dDN` 77w: accept gives `done`, decline gives `refused declined`, a refused extension is offered zipped, and a plain page still downloads (the download now starts after the worker round trip, not inside the click).
   - File input: the Safari app, an artifact, a 22 MB file. Brave counts as Chrome (Ben).
3. Then: `TLEmW5` (stage 2 dogfood), the new issues (`job ls --issues`), `ezkTAJ` (read its note: two blob platform functions, thread-stack sizing), `cVHMi6`, stage 1's dogfood `fwu9UV`.

## Decisions made this session (for Ben)

1. **A run writes a `persist` field only if its log says the store was read for it.** The `host.store` entry lists every field consulted. Passed over: tracking this in the page's keeper only, which a replay could not see.
2. **Slow-run clock:** time the run itself loses to slow frames is not drift, so such a run's `WallTime` lags real time until something else logs. The leaf's suggested rule would have frozen the clock on an idle run. Passed over: a minimum spacing between log entries.
3. **Picker rule:** the files of one pick or drop are taken or refused together, and a file named `.csv` matches `.csv`.
4. **`persist` is capped at 64 KiB of JSON per document**, checked where it is written, because a type cannot bound a value's size (`iYdQYE`: a map's `max` is enforced nowhere).

**Open for Ben:** `LL3qNw` (a `.csv` may be refused on Windows, where the browser reports Excel's media type; recommended: a media-type `accept` matches the reported type or the extension's). The `deny cap=` script verb in HOST.md is not built and has no leaf: build it or drop it.

## Qwen

Back online. Three runs: two landed (one fix rewritten), one discarded because the problem was unreachable. **Ben approved the brief line "if the fix needs a public signature change, stop and report"**, after a run reshaped `check_manifest` for a one-line fix. The standing lines for every Qwen brief are in [the findings doc](2026-12-08-qwen-delegation-findings.md), "Lines every Qwen brief carries". Ben does not want every run listed there.

## Lessons

- **I removed a worktree and closed an issue after a commit that had failed**, because the chain used `;`. The staged changes survived. Gate cleanup on the commit's exit code (`if git commit …; then …`).
- **One agent per two leaves was too much:** keep89 passed its context line after the first.
- **Independent review earned its cost:** it found two ways to overwrite a person's stored values, a clock that froze, and a workbench record that did not replay, all with green suites.
- The hook's Rust run was 36 to 57 s against its 30 s budget, at load averages of 15 to 38; `bench-lir it` took 13.7 s alone on a quiet machine at the session's start. `QKJrOP` is a wall-time assert that fails under load.

## Prerelease

`npm run test:prerelease` at 980f955c: exit 0 in 180.5 s (js 180.5 s, rust 60.6 s, doc 10.5 s), load average 30 falling to 6.

## In flight

Nothing: no agent, worktree or claimed leaf is left.

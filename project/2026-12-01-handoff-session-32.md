# Handoff: the commit seam fixed, and the page's panel work no longer grows

*2026-12-01, session 32 (main thread; every implementer and reviewer Sonnet at Ben's word). Commits `f3a41ff..` through this file.*

## Next

1. **The live page is current** (https://claude.ai/artifact/QwfbA39PhfUMwaHmD6va6n, private; version 5, at `9b4327d`). Ben ruled: republish whenever what an artifact is built from changes. Build with `node scripts/slice-artifact/build.js <new folder> --json`; a republish needs only the changed files (`git diff --name-only <last published commit> HEAD`, intersected with the build's list).
2. **Record Ben's try** in a dated findings doc (`DbO0ak`). Still no request results. N001 piles are fixed twice: one line that counts (`03970b9`), and the cause measured and removed (below). Whether that was the cause Ben saw is **not established**: [the stall findings](2026-12-01-stall-findings.md) end with a no-devtools check (copy the `T` and N001 line at 1, 5, 10 and 15 minutes in the real artifact).
3. **Composition is untried.** No blind leg or person has asked the agent to add a part or rewire. Offered to Ben: two sites, two rovers, two tallies; take the tally off the map; unwire the points.
4. **Review the unreviewed code** (below).
5. **Delete the probe artifact** (https://claude.ai/artifact/547sW6ST8Fd3cCPoigTVLD) once Ben agrees. Asked twice, unanswered.

## What landed

- **Review of session 31's commits** (nothing serious), then four findings fixed.
- **S128** (`2ed7053`): a part whose runtime `clock(record)` cannot be read is a build diagnostic at the part's `.part`.
- **One commit point** (`1f2a8ef`, `1621712`, `595a47f`; the source of many bugs, per Ben): a write, undo, redo or open either succeeds with text, history, `core.loaded`, diagnostics and run agreeing, or is refused with nothing moved and listed. The history moves only as the run takes the text; in place the run takes every record or none (`run.rebuildNow`, rolled back through `settler.attempt`); a refused edit in place falls back to a new run, which judges the text whole; undo and redo put back any text that was in force, a stopped part included; `Core.open` lists why no run could be made instead of rejecting; a listener's throw is listed and changes nothing. Two reviews of it found no state corruption. [`kit/core/test/commit-point.test.js`](../kit/core/test/commit-point.test.js) throws at each step.
- **The stall probe** (`f38dfd6`): [`scripts/stall-probe`](../scripts/stall-probe/README.md), and [the findings](2026-12-01-stall-findings.md): the trace charts redrew every point each draw, and the why text copied the whole input log.
- **Panel work independent of the run's age** (`9b4327d`): a closed Traces pane draws nothing, the why text is built only when the builds change, trace charts draw a bounded min/max decimation of the whole history. Probe, 10-minute idle run: trace time per frame 0.29 to 6.59 ms before, 0.00 after; open pane 0.04 to 0.08 ms for 8 minutes. The series store still holds every point (a memory limit, in the host README).
- **A lost input** (`9b4327d`): the first millisecond after T is found in exact rationals; `32.3 * 1000` made it T itself, so a key or Control input threw and was lost (about 1% of millisecond values).

## Calls made without Ben

| Call | Passed over | When that would be right |
|---|---|---|
| A refused in-place edit falls back to a new run (restarts the run, with the usual notice) | applying a multi-part edit's records together, keeping the run's state | restarts annoy; needs batch planning in kit/run |
| Undo and redo may put back a text with a part that cannot start | refusing it as apply does | a stopped part must never come back by undo |
| A new run refuses an edit that newly breaks a part, as in place does | accepting it, part stopped and listed | people prefer to see the broken part running as far as it goes |
| Trace charts keep the whole history, decimated by min and max | a fixed window | the whole history is not wanted |
| The first fix patched cases; Ben said the seam was the source of bugs, so the root fix followed | patches only | — |

## Asked of Ben, unanswered

Delete the probe artifact; the Safari Resume and release checks and the `pgJWoG` question from [session 30](2026-12-01-handoff-session-30.md).

## Open

- `z5oDC1`: a refused release of `param.<name>` leaves the param set, and with two drags on one part a refused release removes the other's preview (limits, in kit/core/README.md).
- `eval` runs model-written code with the page's privileges. Revisit before third-party packages.
- `wb.run` plays no input (`Wluweo`). Issues `1712BA`, `ZCn9yq` (decision), `qGOPKq`. `DbO0ak` has a stray one-character note, `x`.
- Not observed anywhere: a real `sample` through the panel, dark theme, a phone, an IME in Safari, the real artifact's frame, a hidden tab, runs over 10 minutes.

## Review

**Unreviewed:** `2ed7053` (S128), `595a47f` (undo and redo of a stopped part; the fallback to a new run), `f38dfd6` (stall probe), `9b4327d` (the panel work and the stamp). The commit-point work through `1f2a8ef` was reviewed twice; `595a47f` changes its fail-closed rules, so review it first.

## Suite

At `9b4327d`: `npm test` 5,344 tests, 0 fail, about 26 s (under the 30 s budget; the hook warned at 30.4 s once under load). `npm run test:prerelease` 46 of 46 (72 s).

## Traps met

- A `cd` into an agent's worktree moves the main thread there ([gotchas](gotchas.md)).
- `scripts/stall-probe/instrument.js` patches kit source by string match: a kit edit near a patched line fails its tests with a message naming the patch.
- A process using almost no CPU is not hung: `measure.js` sleeps while the browser runs.

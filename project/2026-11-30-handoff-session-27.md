# Handoff: panels are built into the page, and a drag waits on its build

*2026-11-30, session 27 (main thread; every implementer, reviewer and trial leg Sonnet or Haiku, at Ben's word). Picks up after [session 26's handoff](2026-11-30-handoff-session-26.md). This session's commits are `ecaf5ef..` through this file's last change.*

> **Added after the handoff was first written.** Ben tried a scrolling panel with a trackpad: one could scroll past the end, and a table lost its header. The cause was the page's drawn thumb, which sat inside the scrolling box and grew its height after an overshoot (measured in headless WebKit). The thumb is gone: the solver reserves 8 px at the right of every box with `scroll` and the browser's own bar sits there. **Waiting on Ben:** a retry with a real trackpad, and dragging the bar; close `ocMpJ0` once seen. The demo is `local/scroll-demo/` (not in Git). Nobody checked Chromium, Firefox (its thin bar may not be 8 px) or macOS set to overlay bars. That commit is unreviewed (the integrator read its diff) and came after the prerelease run; its `npm test` was 4,791 tests, 4,762 pass, 0 fail.

## What landed

- **The page draws panel views** (`1faca72`, review fixes `8bd5d10`): a new `<wb-panel>` element. `ATeWRi` is closed.
- **Eight panel issues fixed** (`0707352`, `357875c`).
- **A view snapshot has `ranges`**, each param's declared `min`, `max`, `step`; API.md has the Control kinds table; several messages name their cause (`daa8480`).
- **Blind legs on built panels:** all three passed from the preview alone ([findings](2026-11-30-built-panel-dogfood-findings.md)).
- **The render view's drag is designed, not built** ([draft](2026-11-30-view-drag-draft.md)).

## Ruled this session

Ben, 2026-11-30: a `record` Control kind, whose record is the Event input's own, "feels like the right compromise". It is how a drag sends.

## Next

1. `XDn7qI`: build the `record` Control kind (a child of `kzjN2Q`).
2. `l3gEd5`: build `wb-drag`, then rerun legs on the built gesture. The draft's amendments after the second legs are the integrator's and untried.
3. `CwSnJN`: move diagnostics out as a tool package. Its spelling (a package with no Grammar, and how `.show` places it) is open and to be dogfooded: [the core design](2026-11-30-core-design.md) recommends `import <name>` and `<name>.view.<view>`. Nothing was done on it this session.

## For Ben's eyes

- **Scrolling a panel** (`ocMpJ0`): retry as above.
- **A panel's accent color is blue**, because the page's own accent is the red that `bad` uses.
- **K006 now names `node scripts/pkg/hash.js <dir>`**, reversing the 2026-11-25 integrator's call that it be worded for any host.

## Open, filed as issues

- Panels: `neoxZP` (many unmeasured lines are quadratic), `PhyDhS` (a flat slider is told to be left out), `TtnUTI` (a slider dies mid-drag when an unkeyed sibling appears or it is disabled), `1R5YRm` (a press can reach another item when unkeyed ones are removed), `ocMpJ0` (fixed, not yet confirmed).
- Older, still open: `FEyabd`, `kneUDq`.

## Not checked

The page's panels were checked in WebKit only: no Chrome, Firefox or touch, and Escape during a slider drag not confirmed. Nobody pressed or dragged the legs' boards.

## Review

`1faca72` and `0707352` had fresh reviewers. **Unreviewed:** `daa8480` (the integrator read its production diff only) and the reviewers' own fixes (`357875c`, `8bd5d10`; the second changes which clicks send and had no fresh verifier, which [review.md](agents/review.md) asks of a fix in fail-closed code). Check these first.

## Suite

`npm run test:prerelease` 46 pass of 46, 101 s, at `13274cf`. `npm test` 4,784 tests, 4,755 pass, 29 skipped, 0 fail (that commit's hook). **The hook has warned all session that `npm test` is over its 30 s budget** (32 to 51 s). The machine's load average was 25 to 38 throughout, and one run on it took 29 s: time it on a quiet machine before moving tests to `prerelease/`.

## A trap hit

`git merge --squash` of an agent's snapshot refuses when `.jobs/log` is modified on main, and a script that goes on to delete the branch then loses it (recovered with `git fsck --unreachable`). Commit or apply by path first.

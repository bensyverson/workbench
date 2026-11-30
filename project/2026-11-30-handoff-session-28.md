# Handoff: a render view can drag, and diagnostics is a tool package

*2026-11-30, session 28 (main thread; every implementer and reviewer Sonnet, at Ben's word; blind legs Sonnet and Haiku). Picks up after [session 27's handoff](2026-11-30-handoff-session-27.md). This session's commits are `ffc0d03..` through this file's last change.*

## What landed

- **A `record` Control kind and a render view's drag** (`wb-drag`, `wb-over`, `wb-point`, `wb-phase`, `wb-from`): `0b71c04`, review fixes `f3f8cae` (no drag worked in a stacked view), then `f50b015`. `kzjN2Q` is closed. Try it: `node scripts/serve/serve.js 8765`, then `/kit/page/host/?workbench=/examples/drag/workbench.js`.
- **A plain click in a render view is held to the element pressed** (`f50b015`).
- **Tool packages** (`507349a`, `6c008f9`): `defineTool`, `entry.tool`, `<tool>.view.<view>`, the `diagnostics` fact, `reveal`, and `wb` on tools. `examples/survey/diagnostics` is the first; the survey places it. `CwSnJN` is closed.
- **Blind legs:** [three paper legs on the tool package](2026-11-30-tool-package-draft.md) (end of the doc) and [four on the built drag](2026-11-30-built-drag-dogfood-findings.md).
- **Session 27's unreviewed commits were reviewed**: nothing serious.

## For Ben's eyes

- **"Reveal" is rarely usable** (`wWFMjR`). A refused Apply's errors carry no line, and a workbench that does not build shows no tool. Where tools live when the text is broken is a design question for `1TmpOf` (the core design's shell floor).
> **Added after the handoff was first written.** Ben tried `examples/drag` with a real mouse in Safari: the book drag, click-to-star, release outside and the truck drag work; book labels were invisible in dark mode (fixed); **Escape does not cancel**, because Safari delivered no keys while the button was held (`3OGUwJ`). Ben then ruled that a release outside the view cancels every drag (see Next). Scrubbing back also deletes later inputs (`GNonB7`, see Next). Chrome, Firefox and touch are still untried.

- **Before that, nobody had dragged anything with a real mouse or a finger.** The drag was checked with synthetic events in headless WebKit. Please try `examples/drag`: a plain drag, a drag in a stacked view, Escape.
- **Calls made without you, each open to overruling:**

| Call | Passed over | When that would be right |
|---|---|---|
| `wb-from` added to the drag, so a shape drawn in frame units can be its own handle | the Program takes the offset from the first preview | if the attribute goes unused |
| A click sends what its element said at the press | block when it differs at release | if a stale send ever does harm |
| A `record` Control is always its part's own | shared by name | if two parts should hear one drag |
| A tool is imported by name, `import { <tool> } from "<package>"` | default import | if agents call a named import like a builder |
| `KIT_VERSION` stays `"0.5"` (both changes are additive) | 0.6 | if an old kit must refuse a tool with a better message than K002 |
| The survey's view is `diagnostics.view.problems` | `list` (collided with a test fixture) | no |

- **A broken tool package fails the whole workbench's load**, like any package. Worth a ruling before the default environment is made of tools.
- Two suspicions need hardware: a finger tap just beside a button inside a pressable row (panel), and `touch-action` on SVG or inline drag handles (`omR3jH`).

## Next

> **Added after the handoff was first written: do these two before the list below.** Ben ruled both ("sounds good", 2026-11-30).
>
> 1. **Scrubbing keeps history** (`GNonB7`): scrubbing back must not delete later inputs while a person only looks; scrubbing forward or Resume replays them; they are discarded at the first new input or edit from an earlier point. Today `session.scrub` calls `run.rewind`, which drops them. It changes how a run replays: tests red first, then a fresh reviewer.
> 2. **A release outside the view cancels any drag** (`3OGUwJ`), and `kit/API.md` and `kit/view/README.md` say Escape may not arrive (Safari sends no keys while the button is held). Today a drag with no target commits wherever it is released.

1. **Blind legs on the built tool package** (Sonnet and Haiku, one not the survey): the named import has never been tried by an agent. Not run: the main thread was at its line.
2. `1TmpOf`: the default environment as a workbench Program, with preview by switching the page. Detail it first; `wWFMjR` and the broken-package question belong in it.
3. Issues worth doing early: `EgRnL7` (stale diagnostic lines after an in-place Apply; red probe in `kit/core/test/tool-stale-line.test.js`), `p5nDyh` (a click on a label's words sends twice), `TuVg8y` (a label inside a drag handle does not drag).

## Open, filed as issues this session

`rKvJFv`, `Q1xDq6`, `omR3jH`, `TuVg8y`, `nrvvol`, `p5nDyh`, `1X2MhK`, `wWFMjR`, `w4L4Id`, `EgRnL7`.

## Review

Everything landed this session had a fresh reviewer, and the reviewers' own changes were read by the integrator only (`f3f8cae`'s shell fix then had a second look, with `f50b015`). The tool review did not run the editor's `host.css` change in a browser (the builder did, in `sleepy`).

## Suite

`npm run test:prerelease` 46 pass of 46, 112 s, at `9063726`. `npm test` 4,932 tests, 4,902 pass, 30 skipped, 0 fail (that commit's hook). It took 25 s on one commit with the machine quieter and 33 to 51 s with agents running or load average above 15, against a 30 s budget; time it on a quiet machine before moving tests.

## A trap hit

`git merge --squash` refused again because `.jobs/log` was modified on main (session 27's trap). Commit the log before each squash.

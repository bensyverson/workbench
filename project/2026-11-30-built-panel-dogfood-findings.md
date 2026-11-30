# Built panels dogfood: three blind legs passed; Controls and param ranges were the faults

*2026-11-30, session 27, leaf `QCrOS2`. Three legs on the built panel language, each a copy of [examples/survey](../examples/survey/) (not a game) with the kit's pages and two wrappers over `scripts/wb/wb.js` and `scripts/pkg/hash.js`. No leg was Opus. Tasks, reports and panels are in [scripts/panel-trial/runs/built](../scripts/panel-trial/runs/built/). Each leg was a subagent told to read its folder only, so unlike a `run.sh` leg it also saw this repository's agent instructions and was not sandboxed.*

## Results

| Leg | Model | Task | Difficulty (own) | Result |
|---|---|---|---|---|
| t1 tally board | Sonnet | add a panel: finds list, goal slider, clear button | 2 | check and preview clean |
| t2 site board | Haiku | add a panel: sample lines, reach slider, press to highlight | 4 | check and preview clean |
| t3 fix a board | Haiku | a panel with planted faults | 4 | check and preview clean |

The integrator reran `./wb.sh check workbench.js` and `./wb.sh preview` in each folder: 0 errors, preview exit 0. No panel was massaged. **No page drew these boards**, and no send was exercised by hand.

Against [the trial round](2026-11-30-panel-dogfood-findings.md): every panel was written and fixed from the preview alone, with no complaint about the tree or the fix lines. What was hard was around the panel.

## Findings

| Finding | Legs | Kind |
|---|---|---|
| The Control kinds' keys and records are in `kit/define/README.md`, which API.md only links; every leg guessed them. **Partly the trial's fault:** the folders did not hold that page, though API.md says an author need not read the source, not that they need that README | all | docs |
| A panel cannot read a param's declared `min` and `max`, so a slider's range is copied by hand into the panel or into state | t1, t2 | kit gap |
| A press that only changes what the board draws needs a Control, an Event input, a state field and a wire; no page says a panel holds no state | t2 | design, and docs |
| Nothing says whether a Control's keys still play when the `controls` cell is gone, and the on-screen buttons leave with it | t1, t2 | docs |
| A one-shot button on a `buttons` Control never sends a release; whether a second equal record is delivered is not said | t1 | docs, or kit |
| `ui.piece.heading` with `note: ""` is an `empty` problem at a box the author did not write | t1 | bug |
| A `table` column's `align` applies only to a cell given as a string or number; a node is placed as is. Not said | t1 | docs |
| A button's tones (`accent good warn bad`) were learned from a fix line | t2 | docs |
| K002 says a test's `name` is "required" when it is malformed | t1 | bug |
| W009 for an unwired Control does not name the missing wire first | t2, t3 | message |
| K006 does not name `scripts/pkg/hash.js` | t2, t3 | message |
| A `ports.in` key written twice in one object silently drops an input; JavaScript gives the kit no way to see it | t2 | none |

> **Followed up 2026-11-30 (leaves `hcW7A0`, `zPZpLm`).** The snapshot now has `ranges`. Two readings above were wrong: the on-screen buttons do not leave with the `controls` cell (the page keeps its forms in its side column; read in `kit/page/host/index.html` and `run-panels.js`, not seen in a browser), and a table column's `align` applies to a bool cell as well as a string or number. A button's second equal record is delivered ([`controls-reach.test.js`](../kit/page/host/test/controls-reach.test.js)), as are the keys of a Control no `controls` view shows.

## What is not answered

Whether a person can use these boards: nobody pressed or dragged one. Whether a leg would place a panel well in a larger workbench: the task named the cell.

# Panel dogfood: all five blind legs passed; rows of a grid and long output were the faults

*2026-11-30, session 25, task `khFLOh`. Five legs over [the layout draft](2026-11-30-layout-preview-draft.md) as first written, through the trial solver in [scripts/panel-trial](../scripts/panel-trial/README.md). Each leg had `GUIDE.md`, a task and `check.sh`, in its own folder, told to read nothing else. Panels and tasks are in `scripts/panel-trial/runs/`. No leg was Opus.*

## Results

| Leg | Model | Task | Check runs | Result |
|---|---|---|---|---|
| stock list | Sonnet | a scrolling data table | 2 (plus 2 spot checks) | clean; rows are one grid each, with hard-coded column widths |
| stock list | Haiku | the same | 2 | clean; a press covers cells, not the gaps between them |
| mixer | Sonnet | tabs and buttons | 1 | clean |
| mixer | Haiku | the same | 2 | clean |
| fix planted faults | Haiku | a broken panel, from the preview | 2 | all four faults fixed |

Check-run counts are the legs' own reports. "Clean" was confirmed by rerunning each folder's `check.sh` (exit 0). No leg's panel was massaged. Clean means the solver found no error or problem; no page drew these, and nobody checked the sends against declarations.

Neither a game: a warehouse list and an audio mixer.

## What was wrong, and what the draft now says

| Finding | Legs | Change |
|---|---|---|
| A grid row is a bare array, so lined-up columns cannot also be pressed, keyed or shaded as a row | both stock list | `ui.gridRow(props, …cells)` replaces the arrays |
| `grid` took no `pad` | Haiku stock list | it does |
| Cutting long text on purpose could not be said, so legs wrapped; an 80-character name became a 120 px row | both Sonnet | `maxLines` |
| No disabled button | Sonnet mixer | `disabled` |
| An overflow named the outer box, not the one to change, and problems carried no fix | Haiku mixer | each problem has a fix and names its box |
| Output ran to 864 lines for 200 items | both Sonnet | repeats collapse; scrolled-out boxes are marked |
| `fill` was a prop, a color name and a size word | both mixer | the prop is `background`, the color `shade`; `fill` is only a size |
| Color names had no stated meaning | Haiku fix | each has one |
| What a press covers, and which tab shows first, were not said | Sonnet stock list, Sonnet mixer | said |
| Sizing rules were learned from check runs, mostly "every box up to the root needs a height" | Haiku mixer | unchanged; the fix lines should carry it |

## Not changed

- **A slider or level meter** was wanted (both mixer legs). Left out of this version, as the draft already says.
- **A clean check is not a good layout** (Sonnet stock list). Nothing flags a column so narrow that text stacks. Contrast of text on a background is not checked either.
- **A rule such as "never send below 0"** is checked by nothing in the trial. In a built panel the host refuses a record outside its declaration, and the render check asks it (`send` is the same four events).

## Limits

The legs' tasks were small and said what the data was. No leg wrote a component for another to use, used the kit pieces (not built), or placed a panel in a workbench. The revised rules are untried: rerun with the built solver.

## Second round: the revised language, with pictures

Same day, three legs over the revised guide and trial solver. Tasks and panels are in `scripts/panel-trial/runs/round2/`.

| Leg | Model | Task | Check runs | Result |
|---|---|---|---|---|
| greenhouse climate | Sonnet | grid with pressable rows, slider, button | 3, none failing | clean first time |
| fix a panel by its picture | Sonnet | five-line broken panel | not counted | clean, one rewrite |
| job queue | Haiku | tabs, meters, two-line logs | 2 or 3 | clean |

Check-run counts are the legs' own reports; `check.sh` was rerun in each folder (exit 0). No panel was massaged.

| Finding | Leg | Done |
|---|---|---|
| Meters 1 to 15 px wide passed every check; the picture showed it, the text only if the widths were read | fix by picture | **fixed:** `squeezed`, under 32 px (trial solver, draft, guide) |
| A fix line ("raise width to 137") turned one problem into four; another stopped short of clean, and two rows suggested different widths for one column | fix by picture | draft: a fix is offered only if solving with it adds no problem |
| The picture is cut below the cell, so a footer was missing from it, and a scrolling box shows no sign that it scrolls | fix by picture | draft: draw all the content, mark what scrolls |
| A table's header scrolls away with its rows | greenhouse | draft: `ui.gridRow({ header: true })` stays at the top |
| Names cut to nine characters passed, because `maxLines: 1` says a cut is meant; the leg saw it in the picture | greenhouse | none: this is what the picture is for |
| `pad` on a `text` was tried; the guide's prop table does not say which nodes take it | job queue | for the built guide |

**Did the picture help?** Yes in both Sonnet legs that report on it: it showed the squeezed bars and the over-cut names, neither of which the text flagged. It never contradicted the text. Haiku looked at one picture and found nothing the text had not said.

Not changed, and open: a color for `line` (an alarm row and a selected row were hard to tell apart); a layout that depends on the cell's width (`layout` is not given it); scrolling a selected row into view.

None of the draft changes from this round is built or tried.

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

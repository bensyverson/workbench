# Blind legs on the built drag

*2026-11-30, session 28, leaf `l3gEd5`. Three agents built with the drag as committed in `0b71c04`, each with only START.md, API.md, the view, workbench and package READMEs, a task and a `check.sh` that runs `wb check` from a private copy of the kit. The design: [the drag draft](2026-11-30-view-drag-draft.md).*

**Nothing was pressed.** `wb check` sends no input, and nobody opened a leg's page in a browser. So these say what an agent can write and what the check accepts, not that the drags work. The leg folders were in the session scratchpad and were not kept.

| Leg | Model | Task | Difficulty (1 easy, 5 hard) | Check |
|---|---|---|---|---|
| A | Sonnet | a task board (not a game): cards between columns, columns reordered, a click marks done | 2 | clean on the first run |
| B | Haiku | a piano roll: add, remove, move a note | 4 | clean on the first run |
| C | Haiku | an office floor plan (not a game): drag a desk, no jump; a list beside it | 3 | clean on the first run |

All three declared `record` Controls, used `wb-phase` and kept the preview apart from the committed state, so Escape had nothing to put back. Leg A used two kinds of drag in one view, which the builder's "a target fits a drag" rule allows. None hit a diagnostic, so no fix line was tested.

| Found | Legs | Done |
|---|---|---|
| A shape drawn in frame units cannot be its own handle without jumping: `wb-point` needs `wb-at` to move a start point, and `wb-at` draws in pixels. B moved by the pointer's cell instead; C put a pixel circle on each desk | B, C | `wb-from` added (the integrator's call, below) |
| API.md reads as if a nearest target that does not fit means no target; the view README says it is looked past | A | API.md |
| Whether the dragged thing's ancestors are still targets | A | API.md |
| A click's omitted fields take the input's defaults | B | API.md |
| A click and a drag on one element need one record; B made a sentinel value instead of putting the click on a child | B | API.md |
| No headless way to press or drag a view, or to ask which targets a handle resolves to | A | not built; see below |

**`wb-from`** (not in the ruled draft): the frame point that moves with the pointer's travel, on the handle, without moving what is drawn. Passed over: leaving it to the Program, which would take the offset from the first preview. That would be right if the attribute went unused. A fourth leg (D, Haiku, the floor plan again with each desk dragged by its own rectangle) used it as intended on the first try: difficulty 2, the check clean, no `wb-at` on the rectangle. Its drag was not pressed either. It asked when `outside` is sent in a drag with no targets, and treated it as a preview.

**Wanted and not built:** `wb` pressing and dragging a view. The generated fuzzer already makes clicks and drags from markup (`kit/page/host/view-fuzz-drag.js`), so a `wb` verb that sends one named drag and prints the records and the state would be small. It would be worth it the next time an agent has to debug a drag.

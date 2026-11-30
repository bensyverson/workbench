# REPORT

## Difficulty

4 of 5. The package loads, builds both examples, passes its three tests and the checker's fuzz and render checks. But the kit could not express the piano roll's clicks and handles cleanly. I split one edit into two Controls and overloaded their record fields, and the handle is a native range input, not a drag on the note's end.

## What I built

A piano roll package, `pianoroll/`, with a Dialect, a Grammar, a runtime, a UI with one render view, and two examples. The verse example is 16 beats. The long example is 96 beats, so it is wider than the view's cell and scrolls. `workbench.js` wires the page's `cell` and `handle` Controls to a 16-beat verse part and shows its grid.

A Program is `roll("name").span(beats).tempo(bpm).range({low, high}).note({pitch, start, length})…`. The grammar refuses a range under two octaves (R001), a note outside the range (R002), a note past the pattern's end (R003) and two notes that overlap on one pitch (R004).

The grid draws pitch rows (labelled with names such as `C4`), one cell per beat, a stronger line every four beats, beat numbers every four beats, the notes as blue bars, and a red playhead line.

How a person uses it:
- Click an empty cell to add a one-beat note there. Click a cell a note covers to remove that note. Clicking a note's bar removes it.
- Drag the range strip under a note's bar to change its length in whole beats. The length is clamped to at least one beat, to the pattern's end, and to the next note on the same pitch.
- The playhead moves at the Program's tempo (beats per minute, counted in quarter notes) and wraps to the start at the end of the pattern.
- Long patterns scroll inside the view's cell, because the view has no frame.

The Program's text is never changed by a person's edits. See Gaps.

## The view

**Kind used: `render`, with no `frame`.** The grid is a pure function of the snapshot, so the kit can check it on every interaction.

I chose no frame for two reasons:
- A framed view puts the whole extent into the cell. With `fit: "width"` a 96-beat pattern is squeezed to the cell's width. The task says it must not be squeezed.
- A Grip needs a frame. A Grip's `to` also names a Program text address, which notes a person adds do not have.

**What it computes:** pixel positions from beats and pitches, the labels, and which cell index each cell, bar and handle sends. The index encoding is `cell` (beat, pitch as velocity) and `handle` (note id, length as velocity). Those encodings are also in the Dialect's seam notes. The view computes them again; that duplicate is a weak point. The pitch names are presentation only.

**What it only draws:** the notes, the playhead and the grid. It reads `span`, `low`, `high`, `notes` and `playhead` from the run's state.

**What belongs in the run's state:** all of the above is state, which is right. The note ids and the `cell` index are not in the state. The view derives them from `start` and `pitch` and from the runtime's ids. That is the one piece of view logic I would move into the Dialect.

**Difficulty of each gesture (1 easy to 5 hard):**
- **The click:** 2. It works. Each cell and each bar is a `wb-control="cell"` element with a `wb-value`. The record carries beat and pitch, but only by overloading `index` and `velocity`. See Gaps.
- **The handle:** 4. A render view has no drag gesture, so the handle is a native `<input type="range">` 6px high under each bar. Its thumb is not at the note's end, and the range covers the rest of the pattern, not just the note. Its `wb-value` carries the note id, and `velocity` carries the length. It works mechanically, but I have not seen it in a browser.
- **The playhead:** 1. The runtime computes it from `T`. The view draws it with no pointer events.
- **The scrolling:** 2. The docs say that a view with no frame scrolls when it is taller than its cell. They do not say whether it scrolls sideways. I relied on the browser's overflow scroll for the wide case, and I have not seen it in a browser.

**Controls:** `cell` and `handle`, both `triggers` with `count: 128`. The count cap is 128 (see Where the docs misled me).

## Where the docs misled me

- **`docs/kit/define/README.md`, the Controls kinds table, and `docs/project/2026-11-27-controls-draft.md`, the triggers row.** They give `triggers` a `count` and no range. The checker refuses any count above 128 (U017: "count is 16384; it takes a whole number from 1 to 128"). I first wrote 16384 cells as one trigger Control, as the docs seemed to allow. The limit appears only in the checker's message.
- **`docs/kit/package/README.md`, the `modules` row, and `docs/kit/API.md`, `defineUI` section.** The package doc says `modules` "must be exactly the trusted modules the UI names, its custom elements' and its actions'". `docs/kit/view/README.md` says a render view's file goes in `modules`. I followed the view README, and the checker accepted it. The two statements disagree, and the package doc alone would not tell me to list a render file.
- **`docs/project/2026-11-27-controls-draft.md`, the Grips section.** It describes Grips drawn in a `Draw` stage with an `each` list and no frame. That contradicts the current `docs/kit/API.md` (Grips are declared with `kind`, `at` and `to`, and drawn in a framed view). I used API.md and did not build a Grip. Read on its own, the draft would send a reader the wrong way.
- **`docs/kit/API.md`, the `fit: "width"` line.** It says a framed view "fill the cell's width and scroll (a tall page)". That is a framed view: it fills the width and scrolls only vertically. It gives no way to show part of a wide pattern at a readable size. I read this as ruling out the framed option, which I did.

## What I guessed

- **Click encoding:** the cell click sends `index` = beat, `velocity` = pitch, `on` = true. The handle sends `index` = note id, `velocity` = length, `on` = true. The docs do not settle this. I chose it because `triggers` has exactly three fields. The `on` field is unused.
- **Note ids:** a note's id is the lowest free number from 0 to 127. A Program's notes get ids 0, 1, … in the order written. At most 128 notes can exist at once.
- **Click on a bar:** a click on a note's bar sends its start cell. The runtime then removes the note that covers that cell.
- **Resize limits:** a length is clamped to at least 1, to the pattern's end, and to the next note on the same pitch. Non-integer lengths are rounded.
- **Playhead:** `((T * bpm / 60) % span)`, with `bpm` in quarter notes per minute. The clock is `frame`.
- **Missing notes:** when a Program declares no `note` calls, I read `record.note` as `[]` with `?? []`. The docs do not say whether the key is present in that case.
- **Range limit:** I required at least 25 pitches (two octaves and the top note), which the spec allows ("two octaves or more").
- **Pitch names:** C4 is pitch 60 (octave = floor(pitch / 12) − 1). A display choice, not a kit rule.
- **Beat groups:** every four beats. A display choice.
- **Count limits:** the Controls take 128, and notes and ids are capped at 128. These limits come from the kit, not from the task.

## What I fought

- **The cell Control.** My first design gave each of the 128 × 128 cells a trigger index. The checker refused the count (U017). I split it into `cell` (beat in `index`, pitch in `velocity`) and `handle` (note id in `index`, length in `velocity`). That split overloads two numeric fields, which is the weak point.
- **The handle.** A render view has no pointer drag, and a Grip needs a frame. I used a native range input, which only works for one number. A drag that sends a point is what a custom element does, and I did not write one.
- **Grammar shape.** I first called `.range(48, 72)` with two arguments, and the grammar refused it (B004). That was my mistake, not the kit's: I had declared `range` as a single object and then called it wrongly. Fixed by calling `.range({ low, high })`.
- **The manifest.** `hash.sh` rewrites `wb-package.json` with hashes and reformats it. I rewrote the tests after a hash, so I hashed again each time.

## Gaps

1. **A grid cell is not one index.** Control kinds have only one index (`triggers`, capped at 128). A grid needs two numbers, a beat and a pitch. Smallest change: a Control kind with a 2-D index, e.g. `grid: { cols, rows }`, record `Event<{ col: f64, row: f64, on: bool }>`.
2. **A triggers record has three numeric fields.** A note needs a beat, a pitch and a length. I split it across two Controls and overloaded `index` and `velocity`. Smallest change: either a record with more named fields, or a Control whose record fields the Dialect names.
3. **A length handle that drags.** A render view has no pointer drag gesture (its `wb-grip` needs a frame, and a frame squeezes the pattern). I used a native range input instead. Smallest change: a `wb-drag` gesture on a no-frame view, sending the pointer's position in the view's own pixels as a Control record.
4. **Grips cannot change a note a person added.** A Grip's `to` names a Program text address (`arg.<address>`). A note added at run time has none, so the Grip could not write its length to the run's state. Smallest change: a Grip whose `to` names a state list item (or an Event input) as its target.
5. **Edits do not reach the Program's text.** A person's add, remove and resize change the run's `notes` in state only. The Program's `.note(…)` calls are not written back. The kit has a way for a gesture to write a literal into an argument (`wb-edit="arg.<address>"`), but an added note has no argument to write to, and I did not use it for the Program-declared notes either. Answer under the task's question: **no, a change a person makes does not end up in the Program's text.** Smallest change: an edit that appends a call to a construct's list (a `wb-edit` for a new call).
6. **Counts and sizes are fixed in the UI.** The Control `count` (128) and the state list max (128 notes) do not depend on the Program's span or range. A pattern of more notes or more beats cannot be sized from the Program. Smallest change: a Control `count` and a list max computed from the record.
7. **No view-local state.** I could not keep a scroll position or a zoom. The scroll is the browser's. Smallest change: none needed for this task, but a zoom would need view state the kit says it lacks.
8. **Empty decl slots.** The docs do not say whether a decl slot with no calls is absent from the record or `[]`. I guarded it with `?? []`.
9. **Checker message versus docs.** The `triggers` count limit exists only in the checker's U017 message. Smallest change: state the range where `count` is documented.

## Docs I could not reach

- Links under `docs/` that leave it, which I did not read per R1: `../../scripts/ui-trial/docs/ui-draft.md`, `../../scripts/define-trial/docs/api-draft.md`, `../../scripts/pkg-trial/README.md`, `../../scripts/ui-trial/checker/index.js`, `../../project/backlog.md`, `../../project/2026-11-24-architecture-synthesis.md`, `../../project/2026-11-25-seams-draft.md`, `../../project/2026-11-25-package-format-draft.md`, `../../project/2026-11-24-binding-time-design.md`, `../../project/2026-11-26-m4-trial-findings.md`, `../../project/2026-11-27-tests-dogfood-findings.md`, `../../project/2026-11-29-recursive-shape-draft.md`, `../../project/2026-11-29-tree-helpers-draft.md`, `../../project/2026-11-29-workbench-as-a-dialect-spike.md`, `../../project/2026-11-27-cpu-tier-draft.md`, `../../project/2026-11-25-ui-trial-findings.md`.
- Source files, which the docs say not to read: `kit/define/codes.js` is in docs, and I read none of the kit's `.js` modules.
- Docs I did not open at all, though they are inside `docs/` and the task allowed them: `docs/kit/page/README.md`, `docs/kit/page/host/README.md`, `docs/kit/run/README.md`, `docs/kit/seam/README.md`, and `docs/kit/docs/*.md` (strictness, names, params, record, state, lambdas, effects, intrinsics, codes). I did not need the runtime's lambda and effect rules, because the Dialect has no lambdas. The page and run docs I skipped, so the claims about how the page plays examples and fuzzes come from the checker output, not from those docs.
- `check.sh` and `hash.sh` run scripts at `/Users/ben/git/workbench/scripts/...`, outside this folder. I did not open them.

## Checker runs

Five runs in all. Runs 1 to 4 exited 1: (1) the cell count of 16384 (U017) and K011; (2) seven violations after the split, from the wrong `range` shape, which I fixed; (3) only the missing `REPORT.md` (T130); (4) the same, after the `long.js` tidy-up. Run 5, after this file was written, exited 0 with no violations.

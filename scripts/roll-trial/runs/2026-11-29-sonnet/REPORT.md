# Report

## Difficulty

2. The documentation settles the language and runtime quickly; the work was finding that only a custom element can meet the drag and scroll requirements, which no check runs.

## What I built

- `pianoroll/`: a package. A Program reads as `.beats(16).tempo(120).group(4).range({ low: "C3", high: "B4" }).note("E4", { at: 2, beats: 1 })`. Beats count from 0. `group` (beats per group) is optional and defaults to 4.
- It refuses a bad pitch name (R001), a range under 24 pitches (R002), a start or length that is not a whole beat (R003, R004), a note outside the range (R005) or past the end (R006), and two notes of one pitch overlapping (R007). I saw R002, R006 and R007 fire; I did not try the other four.
- A runtime holds the notes and the playhead. Three manifest tests cover adding and removing, stretching (added and written notes, with both limits), and the playhead moving and wrapping.
- Examples: `scale.js` (16 beats) and `long.js` (64 beats). `workbench.js` is a 64-beat tune wired to the page.
- **Use:** click an empty cell to add a one-beat note; click a note to remove it; drag the dark strip at a note's right end to change its length (Escape cancels); scroll the roll with the trackpad or scrollbars. Pitch names stay at the left and beat numbers at the top.

## The view

One view, `roll`, a **custom element** (`pianoroll/grid.js`), with no frame.

Why not a render view: its gestures send a click, a bound value or a Grip, and no pointer position. A Grip writes only a param or a Program argument, so it cannot lengthen a note a person added, which lives in run state. A render view also has no view state for keeping a scroll position.

- **Computed in the state** (runtime): the rows and their pitch names, the notes, the playhead beat, and whether a click adds or removes, the note a drag changes, whole-beat rounding and the length limits (next note of that pitch, pattern end).
- **Computed in the view:** pixel positions, beat header text (group number and beat), pointer position to beat and pitch row, telling a click (moved 5 px or less) from a drag, and the dragged end beat (offset by where the handle was grabbed, rounded, held to 0..beats, sent only when it changes). That rounding duplicates the runtime's, which still decides the length.
- **View-only state, not in the run:** the scroll position (the browser's; how a person looks at the pattern, nothing to replay) and the held pointer (including the end before the drag, used to cancel).

| Part | Hardness (1 to 5) |
|---|---|
| Click | 2: one `vector` Control record; the runtime decides |
| Handle | 4: a custom element with its own pointer capture, preview, commit and cancel |
| Playhead | 1: a frame clock and one line of arithmetic |
| Scrolling | 3: easy in CSS, but it needs the custom element and I could not see it |

**What I could not check.** No browser. I saw no pixels: layout, sticky headers, actual scrolling, colors, shadow DOM events, real pointer capture, touch, and whether the playhead looks smooth are all untried. `check.sh` does not run the element. I drove it once against a throwaway stand-in DOM (then deleted it): a click on a cell and on a handle sent `cell`; a drag sent a preview and a commit; the handle stayed the same node across a snapshot; the playhead moved; a cancelled drag restored the length. That stand-in is my model of a browser, not a browser. Nor did I try pausing: I expect edits made while paused to show only after a step or resume.

## Where the docs misled me

- `docs/kit/API.md` (Seams) says a port's input reads as your vector type, "with several, say which with `type`". I added `type` to my two inputs and got D024: an Event input with no `record` takes no `type`. My two vectors differ in dims, so it was not needed. This was my misreading, helped by the text not saying `type` is only for inputs a lambda reads.
- `docs/kit/API.md` ("A Program") shows the single-Program snippet with its import, but START.md's table gives `export default ($) => <builder>(…)` alone. I wrote examples without the import and got K012 "pianoroll is not defined".

## What I guessed

- A `wb-control` with `phase: "preview"` on a Control with no `to` reaches the Event input like a commit. The host README says a preview "plays and commits nothing", which I read as "plays, and commits nothing". The whole drag-follows behavior depends on this, and no test of mine can send a phase.
- `vector` Control `min` and `max` apply to every component.
- A `vector` Control's declared `value` is not sent at load. (`[0, 0]` would do nothing anyway.)
- `perFrame: 8` and `events.in: 64` are enough that a fold or overflow never loses a click.
- A custom element may use a shadow root and listen for `keydown` on `window`.
- `T` in `step` is a plain number of seconds (the tests agree).
- A view with no frame gets a cell with a set size, so `height: 100%` plus `overflow: auto` scrolls inside it.

## What I fought

- D024 on `type` (above): removed the keys.
- Example imports (above): added them.
- Otherwise nothing in the kit forced a rewrite. The two later view fixes (click on a handle, sticky headers) were my own.

## Gaps

- **A person's change does not end up in the Program's text.** Adding, removing and lengthening change only run state. An Apply or edit of the text that changes the Program restarts the part and drops them, and reloading loses them. Argument write-back (`wb-edit`, Grips) overwrites an existing literal; I found no way to add or remove a call such as `.note(…)`. Smallest change: an edit a view or action can send that appends or removes one call of a named slot. (UI `actions` mention "edits"; the pages I read did not say how to write one, and I did not guess.) I also did not write back lengths of written notes, so all notes behave the same.
- **A render view cannot drag what is in run state.** A Grip's `to` is a param or an argument only. Smallest change: let a Grip target a Control (send the dragged point and the item's index to an Event input). That would keep this view in the checked kind.
- **No scroll position in a render view** that the docs promise to keep. The view README says "no view-local state... a scroll position restored". Smallest change: say that the in-place patch keeps a scrolled element's position, if it does.
- **Nothing checks a custom element.** The checker neither runs it nor sends from it, and manifest tests cannot send a `wb-control` with its phase. Smallest change: a stand-in DOM run of custom elements, or a way to script their events.
- **Control records carry only fixed kinds.** "Which note, dragged to where" had to be packed into a `vec3` and "which cell" into a `vec2`, which also gives the page's generated controls form unhelpful sliders. Smallest change: a Control kind with a declared record of named fields.
- The playhead does not auto-scroll into view. The task did not ask for it.

## Docs I could not reach

None needed. `check.sh` and `hash.sh` run scripts outside the folder; I ran them and did not read those scripts.

## Checker runs

7 runs of `./check.sh` in all.

1. T130 (no report), K011 with D024 twice.
2. T130, K012 twice (missing imports).
3. T130 only; all three manifest tests passing.
4. T130, K012 (R002, deliberate).
5. T130, K012 (R006, deliberate).
6. T130, K012 (R007, deliberate).
7. The final run, after writing this report.

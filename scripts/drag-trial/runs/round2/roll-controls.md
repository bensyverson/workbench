# Controls for the piano roll

Assumes the proposed drag gesture in docs/drag.md (`record` Control kind, `wb-drag`, `wb-value`, `wb-point`, `wb-at`, `wb-phase`). Nothing here is built.

## Dialect (inputs and frame)

```js
frames: {
  grid: { dims: 2, note: "x is the step (0 to 16), y the row from the top (0 is pitch 71)",
          extent: () => ({ min: [0, 0], max: [16, 24] }) },
},
ports: {
  in: {
    edit: { seam: "Event<{ op: 'add' | 'remove' | 'move' | 'resize', id: str = '', pitch: f64 = 48, start: f64 = 0, length: f64 = 1, at: point2@grid = [0, 0], phase: 'preview' | 'commit' | 'cancel' = 'commit' }>",
            note: "one edit to the roll" },
  },
},
state: {
  notes: list(struct({ id: "str", pitch: "f64", start: "f64", length: "f64" }), 512),
  drag: opt(struct({ id: "str", pitch: "f64", start: "f64", length: "f64" })),
},
```

Guesses: the defaults. A click sends no `at` or `id`, and a drag sends no `pitch`, `start` or `length`, so each needs a default or the kit refuses the record (a missing field with no default). Whether a point2 seam field takes a default written as `[0, 0]` is not said anywhere.

## UI

```js
views: { roll: { render: "./roll.js", frame: "grid", label: "Piano roll" } },
controls: { edit: { kind: "record", label: "Edit notes" } },
```

The `record` Control has no keys beyond `label`, so the input `edit` is wired as is. Its record is the input's record, so every record above must fit it.

## Records the markup sends

| Gesture | Element | Record |
|---|---|---|
| click an empty cell | `<rect>` with `wb-control="edit"` | `{ op: "add", pitch, start }` (length 1, phase commit) |
| click the left glyph of a note | `<rect>` with `wb-control="edit"` | `{ op: "remove", id }` |
| drag the note body | `<rect>` with `wb-drag="edit"`, `wb-point="at"`, `wb-phase="phase"` | `{ op: "move", id, at, phase }` |
| drag the right-end handle | `<circle>` with `wb-drag="edit"`, `wb-at`, `wb-point="at"`, `wb-phase="phase"` | `{ op: "resize", id, at, phase }` |

The note's pitch and step are not sent by a drag; the step reads them from `id`.

## What the step does with each record

- `add`: clamp `pitch` to 48..71 and `start` to 0..15 (the kit does not range-check an f64). If no note covers that cell, push a note with a fresh id, `length` 1.
- `remove`: drop the note with `id`. Ignore an unknown id.
- `move`:
  - `preview`: if `drag` is empty, store the note as `drag`. Set the note's `start` to `floor(at[0])` and its `pitch` to `71 - floor(at[1])`, both clamped so the note stays in the roll; refuse a place a note already covers (keep the last good place).
  - `commit`: write the position as the preview did, then clear `drag`.
  - `cancel`: restore the note from `drag`, then clear `drag`. The record of a cancel carries `id`, so the step can find the note even without `drag`.
- `resize`: same pattern as `move`, but `length` becomes `round(at[0]) - start`, clamped to at least 1 and to `16 - start`; `pitch` and `start` do not change.

Previews come at most once a frame, so `drag` is the only record of the start position. A cancel from a scrub or an edit (the kit drops the drag) arrives as `cancel` and goes through the same path.

## Gaps this exercise found in docs/drag.md

- A click on an element with `wb-drag` is not defined. A note body cannot both move on drag and remove on click, so removal is a separate glyph. This is a guess.
- The drag has no grab offset. `wb-point` without `wb-at` puts the note's start under the pointer, so a note jumps to the press point. `wb-at` needs a pixel size the view cannot know (it has no px-per-step), so the body cannot be offset.
- `wb-phase="phase"` requires `phase` in the Event seam, and every click must carry it through its default. The draft does not say that the phase field must be declared.
- Whether `wb-drag` may sit on an element that also has `wb-control` is not said. The view README's "an element takes one of" list was not updated.

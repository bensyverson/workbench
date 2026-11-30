# Controls and Event inputs for the piano roll

Frame `roll`: x is the step (0 to 16), y is `71 - pitch` (0 to 24, top is pitch 71). Assumed extent `[0, 0]` to `[16, 24]`; the Dialect would have to declare it.

## Dialect state

```js
state: { notes: list(struct({ pitch: "f64", start: "f64", length: "f64" }), 384) }
```

A note is identified by `(pitch, start)`: no two notes share both.

## UI (`defineUI`)

```js
views: { roll: { render: "./roll.js", frame: "roll" } },
controls: {
  addNote:    { kind: "vector", dims: 2, min: [48, 0], max: [71, 15], value: [48, 0] },
  removeNote: { kind: "vector", dims: 2, min: [48, 0], max: [71, 15], value: [48, 0] },
  moveNote:   { kind: "vector", dims: 2, min: [48, 0], max: [71, 15], value: [48, 0] },
  resizeNote: { kind: "vector", dims: 2, min: [48, 0], max: [71, 15], value: [48, 0] },
},
```

The `vector` kind does not clamp; the step must refuse out-of-range values itself.

## Event inputs (Dialect `ports.in`)

Each is named as its Control and has record seam `Event<{ value: vec2 }>`:

- `addNote`: a click on an empty cell sends its `[pitch, start]`.
- `removeNote`: a click on a note's body sends the note's `[pitch, start]`.
- `moveNote`: a drag of a note's body; its record, as drawn, is the target cell.
- `resizeNote`: a drag of a note's right end; its record, as drawn, is the cell under the pointer.

## What the step does with each record

- `addNote [p, s]`: if `0 <= s < 16` and `48 <= p <= 71` and no note has `(p, s)`, push `{ pitch: p, start: s, length: 1 }`. Otherwise ignore.
- `removeNote [p, s]`: drop the note with `(p, s)`, if any.
- `moveNote [p', s']`: intended to move the grabbed note to `(p', s')`, clamped to the grid and refused on overlap. **Cannot be applied as drawn**: the record holds only the target, not the note it came from, so the step cannot tell which note to move.
- `resizeNote [p', s']`: intended to set the grabbed note's length to `s' - start + 1`, at least 1. **Cannot be applied as drawn**: the record does not say which note, and `start` is unknown.

Both drags need the source. The fix is in the kit, not here: a record that carries both the grabbed note and the target (see REPORT.md).

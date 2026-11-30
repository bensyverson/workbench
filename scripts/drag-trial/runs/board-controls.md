# Controls, inputs and step

## Dialect

```js
state: {
  cards: list(struct({ id: "str", title: "str", column: enumOf(["toread", "reading", "read"]), order: "f64", favorite: "bool" }), 100),
  drag: opt(struct({ id: "str", column: enumOf(["toread", "reading", "read", "none"]), before: "str" })),
  next: "f64",
},
ports: { in: {
  add:      { seam: "Event<{ add: bool }>", note: "adds a card" },
  favorite: { seam: "Event<{ value: str }>", note: "flips the favorite mark of the card with this id" },
  move:     { seam: "Event<{ id: str, column: 'toread' | 'reading' | 'read' | 'none', before: str, phase: 'preview' | 'commit' | 'cancel' }>",
              note: "a card being dragged, or dropped, before another card (empty: at the end)" },
} },
```

## UI

```js
views: { board: { render: "./board.js" } },
controls: {
  add:      { kind: "buttons", label: "Add card", buttons: ["add"] },
  favorite: { kind: "text", label: "Favorite", max: 32 },
  move:     { kind: "???", label: "Move card" },   // NO EXISTING KIND MAKES THIS RECORD
},
```

`move` cannot be declared today. The kinds are a closed list, and none makes
`{ id: str, column: enum, before: str, phase: enum }` (U016 or U017). This file assumes that
drag.md would come with a way to declare a Control whose record is the Event input's own. That
is not written in drag.md, and `"???"` is a placeholder, not a proposed name.

It also assumes such a Control keeps only the latest record per frame (state class), and that
`phase` is a field the Control's record has.

## Runtime

`clock: () => ({ demand: true })`, `events: { in: { add: 8, favorite: 8, move: 8 }, out: {} }`.
`init`: `{ cards: [], drag: null, next: 1 }`.

For each record, in order:

- `add` with `add: true`: if there are fewer than 100 cards, append
  `{ id: "c" + next, title: "Book " + next, column: "toread", order: <count in toread>, favorite: false }`
  and add 1 to `next`. `add: false` does nothing.
- `favorite`: flip `favorite` on the card whose id is `value`. An unknown id does nothing.
- `move`, `phase: "preview"`: set `drag = { id, column, before }`. Cards do not change.
- `move`, `phase: "cancel"`: set `drag = null`. Cards do not change, so there is nothing to restore.
  The record's other fields are ignored.
- `move`, `phase: "commit"`: set `drag = null`. Then do nothing more if `column` is `"none"`,
  `before === id`, or no card has `id`. Otherwise take the card out, put it in `column` before the
  card `before` (at the end if `before` is `""` or is not in that column), and renumber `order`
  from 0 in the old and new columns.

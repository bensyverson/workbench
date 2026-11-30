# Controls, inputs and step

## UI `controls`

```js
controls: {
  draft:    { kind: "text",   label: "Title", max: 80 },
  add:      { kind: "record", label: "Add card" },
  favorite: { kind: "record", label: "Favorite" },
  move:     { kind: "record", label: "Move card" },
}
```

## Dialect Event inputs (`ports.in`, each with a `note`)

```js
draft:    { seam: "Event<{ value: str }>", note: "the title being typed" },
add:      { seam: "Event<{ n: f64 = 1 }>", note: "add one card" },
favorite: { seam: "Event<{ id: str }>", note: "toggle a card's favorite mark" },
move:     { seam: "Event<{ id: str, column: 'toread' | 'reading' | 'read', before: str, phase: 'preview' | 'commit' | 'cancel' }>",
            note: "drag a card; before is the card to land in front of, \"\" for the end" },
```

## State

- `cards`: list (with a max) of `{ id: str, title: str, column: str, order: f64, favorite: bool }`
- `draft: str`, `next: f64` (for new ids)
- `drag: { id: str, column: str, before: str }`, `id` is `""` when nothing is dragged

## Runtime step

`events.in`: `{ draft: 16, add: 4, favorite: 8, move: 16 }` (guesses). Records are applied in order, `draft` before `add`.

- `draft`: `draft = value`.
- `add`: if the list is below its max, append `{ id: "c" + next, title: draft or "Untitled", column: "toread", order: last + 1, favorite: false }`; bump `next`; clear `draft`.
- `favorite`: flip `favorite` on the card with `id`; ignore an unknown id.
- `move`, `preview`: `drag = { id, column, before }`. `cards` is not touched.
- `move`, `cancel`: clear `drag`. Nothing needs restoring.
- `move`, `commit`: clear `drag`. Ignore an unknown `id`. If `before === id`, change nothing. Otherwise take the card out, insert it into `column` in front of `before` (at the end if `before` is `""` or not in that column), and renumber that column's `order` from 0.

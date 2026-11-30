# Controls and Event inputs for the stake yard

## Event input: `moveStake`

Seam (Dialect): `Event<{ id: str, zone: str, at: point2@yard, phase: str }>`.
`phase` is one of `"preview"`, `"commit"`, `"cancel"` (the drag's `wb-phase` field).
`zone` is the zone's name from `wb-over`, or `"none"` from the background rect.

No existing Control kind fits this record. `vector` is `{ value }`, `pick` needs a data file, `points` a list. So the drag is declared as a plain Event input, not as a Control. This is a gap: `wb-drag` says it sends "the Control `<input>`", and the Control's kind table has no record for it. (Guess: a new `drag` kind, or Control kinds take a `wb-phase` record.)

## Runtime step, per record

- `preview`: set the stake `id` to `at` in `state.stakes` (its `home` is untouched). Each preview moves it under the pointer.
- `commit` with `zone` not `"none"`: set `at` to `at`, and `home` to `at`. The stake stays where dropped.
- `commit` with `zone` `"none"`: set `at` back to `home`. Outside every zone, the stake returns.
- `cancel`: set `at` back to `home`. The kit restores nothing, so the Program must have kept `home`.

Assumed state: `stakes: [{ id, at, home }]` and `zones: [{ name, rect: [x, y, w, h] }]`. `home` is not in the task's `{ id, at }`; it is needed because the kit gives no drag start.

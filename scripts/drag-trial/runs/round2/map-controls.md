# Controls for the survey map

Nothing here is built. The folder holds no Dialect, so the names below are mine.

## Dialect (assumed)

- Frame `site`: dims 2, extent `[0, 0]` to `[100, 60]`.
- Type `point`: `vector(2, "f64")`.
- State: `stakes: list(struct({ id: "str", at: "point" }), 50)`, `drag: opt(struct({ id: "str", origin: "point" }))`.
- Event input `moveStake`: `Event<{ id: str, at: point2@site, zone: 'orchard' | 'quarry' | 'meadow', phase: 'preview' | 'commit' | 'cancel' }>`.

## UI (assumed)

- `views: { map: { render: "./map.js", frame: "site", label: "Survey map" } }`
- `controls: { moveStake: { kind: "record", label: "Move a stake" } }`

The `record` Control draws nothing. Only the view sends it, by `wb-drag`.

## Step

- `preview` (record has `id`, `at`): if `drag` is null, set `drag` to `{ id, origin: <that stake's at> }`. Then set the stake's `at` to `record.at`.
- `commit`: set the stake's `at` to `record.at`, and clear `drag`. The `zone` is always present on a commit, since a drag over no zone never commits.
- `cancel`: set the stake's `at` to `drag.origin`, and clear `drag`. `record.at` is ignored.

The `zone` field exists only so a drop outside every zone cancels. The step does not store it.

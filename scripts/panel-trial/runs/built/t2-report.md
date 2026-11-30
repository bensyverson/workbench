# Trial report: the site board

## Result

- `./wb.sh check workbench.js` exits 0.
- `./wb.sh preview workbench.js ground.view.board` exits 0. Six previews (start, partway, picked, done, empty, many) are all clean.
- `./wb.sh check site/examples/grid.js` exits 0, and the new pick test in `site/wb-package.json` passes.
- Both packages were rehashed with `./hash.sh site` after each edit.

## Difficulty: 4 of 5

The panel itself was easy once the layout doc was read. The hard part was the requirement "pressing a line highlights it, in the board only", which the docs do not support directly.

## Decisions I made

1. **The highlight lives in the site state, not in the view.** `docs/view/README.md` says a view has "no view-local state", and `docs/API.md` says "What matters is a Control or a param". So I added a `pick` Event input (a `number` Control, `min -1`, `max 63`) and a `picked` state field. The `board` panel sends the pick on each line's press (pressing the picked line again sends -1). The ground view never reads `picked`, so the highlight stays on the board. The alternative was a custom element, which the docs call the escape hatch and which the task did not ask for.
2. **The reach slider's range is hardcoded in the panel** (2 to 20, copied from `workbench.js`). A panel's snapshot has only the param values, not the declared range, and I found no way to read the declaration.
3. **Each sample line is a `ui.button`, not a row with `send`**, so it can take the keyboard. The docs say "a pressable box that is not a button has no keyboard".
4. **The `controls` cell is replaced by `ground.view.board`.** The rover's drive Control is no longer in any shown cell. The docs do not say whether its page keys still work when no view shows the Control. I could not verify this without a browser: `wb check` sends no keys. This is the one open risk. The Control is still wired (`page.out.drive`), so the keys should work if the page binds keys per declared Control.
5. **Event input example guard.** An example run alone does not feed its Event inputs, so `inputs.pick` is undefined there. I guard it with `?? []` and say why in a comment.

## Where the docs misled or were silent

- `docs/API.md` and `docs/panel/README.md` never say that a panel cannot hold state (a press that changes what is drawn). `docs/view/README.md` says it for render views only. A reader has to infer that the panel case is the same.
- `docs/API.md` lists `tone` for readouts as `"good" "warn" "bad" "dim"`, but a panel button's tones are `accent good warn bad` (from the G003 fix line). I found the panel's set only from the error. `null` is refused, so a tone must be left out, not set to null.
- The number Control's record shape (`value`) and its required `value` key were not in the docs I had. The U017 fix pointed at `kit/define/README.md`, which I was told not to read. I guessed `value: -1` (the initial value) and it passed.
- The `in` and `out` port keys: the docs show `ports: { in: …, out: … }` but say nothing about what happens when a key appears twice. I wrote a second `in:` and JavaScript silently dropped `probe` (see below).
- `events: { in: { pick: 8 } }` (the per-step max for an Event input): the Seams section and the runtime section do not say which key holds Event input maxes. I took it from the runtime section's `events: { in: …, out: … }` line, which worked.
- Keyboard behavior when the controls cell is gone: silent (see decision 4).

## Error messages that did not help

- **N004 "undefined is not iterable"** (from a duplicate `in:` key in `site.dialect.js`). The message was raised at `step`, so I first looked for a bug in the runtime, not the Dialect. The check gave no hint that a port had gone missing. The root cause was my own edit, but a duplicate-key check on ports would have caught it.
- **B003 "ground has no input 'probe'"** was accurate, but its fix ("name one of ground's inputs: pick") was misleading at first. It was correct only because the duplicate key had dropped `probe`.
- **W009** ("sends control 'pick' the value {"value":0}, which the host refuses: N013 … no wire carries it to ground") was correct and fixed by the wire. It is long, and the first line alone does not say the fix is the workbench wire.
- **K006** (hash mismatch) with the fix "rehash it" was clear, but it needs `./hash.sh <package>` named exactly. It was not named.

## Things I had to guess

- The panel's button tone names (see above).
- The number Control's `value` key.
- Whether `page.out.drive` still plays with no shown `controls` view (not verified).
- The reach range in the board (hardcoded).
- The shape of an Event input's records in `step` (`inputs.pick` is an array; `pick.value` works).

## Files changed (under the trial folder only)

- `site/site.dialect.js`: `picked` state field, `pick` Event input (merged into the existing `ports.in`).
- `site/site.runtime.js`: `picked` in init, reads `inputs.pick`, `events.in.pick`.
- `site/site.ui.js`: `board` panel view, `pick` number Control.
- `site/site-board.js` (new): the layout and six previews.
- `site/wb-package.json`: `site-board.js` in `modules`, a `pick-holds-and-clears` test, rehashed.
- `workbench.js`: `.wire(page.out.pick, ground.in.pick)` and `ground.view.board` in place of `"controls"`.

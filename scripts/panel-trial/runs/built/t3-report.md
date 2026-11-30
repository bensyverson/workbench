# Trial report: fix the tally's board (t3)

## Result

- `./wb.sh check workbench.js`: exit 0, 0 errors, no warnings.
- `./wb.sh preview workbench.js log.view.board`: exit 0, "problems: none".
- Every edited package was rehashed with `./hash.sh tally` after its last edit.

## Difficulty

4 of 5. The board's own fixes were quick once the preview's problem list was read. The hard part was the Control: the docs say a Control's kind keys live in a page I could not read, so the `number` Control's record and required keys were guessed.

## What changed

- `tally/tally-board.js`: rewritten. Color `"#fff"` becomes `"paper"`. The meter's max is found plus left (floor 1), value found. One line per find, numbered 1 to found+left, each with a unique key (`n`, not `n % 3`), a `drop` button sending `{ control: "drop", value: { value: n } }`. The list is a scroll box with `height: "fill"`; the outer column is `height: "fill"`. Title and counts sit on separate lines; the points line is last.
- `tally/tally-board.js` preview size: 200x90 becomes 200x120. Six rows plus header, meter and total did not fit in 90 (a guess at what the cell should be).
- `tally/tally.dialect.js`: state gains `dropped: "f64"`; in-port `drop: { seam: "Event<{ value: f64 }>" }`.
- `tally/tally.runtime.js`: init sets `dropped: 0`; step adds `inputs.drop.length` to `dropped`; `events.in.drop: 8`.
- `tally/tally.ui.js`: `controls: { drop: { kind: "number", label: "Drop", value: 1, min: 1, max: 1000000 } }`.
- `workbench.js`: added `.wire(page.out.drop, log.in.drop)` (S120 and W009 otherwise).

## Guesses (not confirmed by the docs here)

- The `number` Control's record is `{ value }`. Inferred from the API's line "a `number` Control's `value` must be inside its declared min and max"; the kind's keys and record were not in the folder.
- `value: 1`, `min: 1`, `max: 1000000` on the Control are guesses. Only the U017 error ("needs 'value'") said `value` was required.
- A "line for each find" needs per-find data, but the state holds only counts. I numbered the lines 1 to found+left, and `drop` only increments `dropped`, which the board does not show. The real semantics of dropping a find were not defined by the task; this is a stand-in.
- Event max of 8 for `drop` copied from `mark`.

## Where the docs misled or were silent

- docs/API.md, "Controls": the kinds table and each kind's keys live in kit/define/README.md, which is outside this folder. So the kind list is named but its keys are not. This is the biggest gap.
- docs/API.md, "Controls": says a `number` Control's `value` is range-checked against `min`/`max`, but does not say which keys the kind needs; the error had to be found by trying.
- docs/panel/README.md: says `ui.text` and others size "fit" by default and that row children "are not squeezed", but does not say how to make a title and a count share a row; the fix the solver offered (`width: "fill"` with `wrap`) would have wrapped a title to two lines, and I avoided it by stacking lines instead. Not wrong, just silent on the trade.
- docs/panel/README.md: the Traps, the Problems table and the Codes table are clear; the codes were the most useful part of the feedback.
- docs/START.md and docs/API.md say to read the rest through links; several links (define/README.md, page/host, run/README.md) point outside the folder, so following them was not possible in this trial.

## Error messages that did not help

- `tally.ui.js ... U017 controls.drop: the number Control 'drop' needs 'value'`, with fix "add value: <value> (kit/define/README.md, "The kinds": each kind's keys and record)". The fix points to a file outside the folder, so the reader cannot look up the kind's record.
- `W009 ... sends control "drop" the value {"value":1}, which the host refuses: N013 ...`: the explanation was accurate, but the fix ("send a record the Control takes: every field of its record, each of its type...") does not say the actual cause, which was the missing wire. S120 named the wire correctly; W009 repeated the problem in a longer form.
- `./hash.sh` produces no error on a changed file until `wb.sh check` reports K006, which says "get a fresh copy of the package, or, as its author, rehash it". The rules say to rehash after editing, so the K006 message reads like a fault when it was a missed step.
- A shell error on a `sed -i` against `tally/tally.ui.js` ("undefined label") was a quoting problem on my side and not the kit's; noted only because it cost a turn.

## Deviations from the brief

- The `drop` semantics (stand-in counter, no per-find list) and the preview size change were not in the brief. Both are listed above as guesses for the author to review.

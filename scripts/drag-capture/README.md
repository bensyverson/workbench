# drag-capture: does a drag survive the preview that moves its handle

`web/dom.js` captures the pointer on a drag's handle at the press and takes a lost capture as the drag's cancel. A preview that moves the handle (a card dragged into another column of an HTML board, which the Program's `step` puts there at each move) can therefore end the drag. A real mouse in a real browser is the only thing that shows it (leaf `NMZEzs`). `sleepy` cannot drag, so these drive headless Brave over DevTools (`Input.dispatchMouseEvent`).

```
D=<an absolute scratch folder>
cargo run -p wb-cli -- bundle scripts/drag-capture/board/board.bench --out $D/board.html
node scripts/drag-capture/drag.mjs $D/board.html      # a real drag of card a to the last column; exit 1 when it is lost
node scripts/drag-capture/capture.mjs                  # the browser alone: what each way of moving a handle does to its capture
```

Both need the sandbox off (`project/agents/harness.md`).

| File | What |
|---|---|
| `board/` | a Program with three columns of keyed cards; each card `drag`s a `Move` record, each column is `over` its `Col`, and `step` moves the card to the column under the pointer at every preview |
| `drag.mjs` | presses card a, moves across the columns, releases over the last, and prints the columns during and after and the document's pointer events |
| `capture.html`, `capture.mjs` | no kit: one handle in a page, moved with `appendChild`, `moveBefore`, appendChild-then-capture again, or replaced by a new element, with the events the document saw |
| `cdp.mjs` | the DevTools driver both use (launch Brave, evaluate, mouse, screenshot) |

## Result, 2026-12-11, M5 Pro, headless Brave (Chromium 159)

- **A handle replaced by a new element, or moved with `appendChild` or `insertBefore`, loses its capture** (`lostpointercapture` fires at the document in the middle of the drag). **`moveBefore` keeps it**, across parents too. Capturing again straight after the move (`recapture`) keeps the drag with no loss event.
- **The kit's card board loses the drag at the first column the card enters.** The core's diff matches keyed children among siblings only, so a card that changes column is a new element with a new node id (`REMOVE` of the old, `CREATE` of the new, no `MOVE`); the page cannot tell it is the same card, and the drag, which names the old node, ends as a cancel. The card stays where the preview put it and never follows the pointer to the last column.
- `web/dom.js` takes the handle's pointer again after a `MOVE` (the fallback `insertBefore`, where `moveBefore` is missing: Safari, Firefox), and ignores a loss reported for a pointer the handle holds again. That path is held by `web/test/dom-views.test.mjs`; it was not driven in a real browser without `moveBefore` (nothing here moves a node that keeps its id across parents).

## Traps

- **A card that changes parent in a preview ends its drag as a cancel** → move it on the commit (the preview draws a marker in the target column), or find the cards again across parents in the core's diff; the page cannot. (confirmed 2026-12-11)

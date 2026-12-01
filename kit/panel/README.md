# kit/panel: boxes and text the kit lays out itself

A **panel** is a pure function from data to a tree of boxes. The kit solves it, so a program can say where every box landed and what does not fit, with no browser. The design is [the layout draft](../../project/2026-11-30-layout-preview-draft.md); where this file and the draft differ, this file says what is built. No Node built-ins, so it runs in the page.

A package declares one as a view (`panel: "./<file>.js"`, [kit/API.md](../API.md#a-panel-boxes-and-text)), the load checks it ([kit/view](../view/README.md#the-panel-check)) and [`wb preview`](../wb/README.md#preview) prints it. The page draws it as solved ([kit/view](../view/README.md#the-panel-on-the-page)). A **tool's** send, `{ act: "<action>", with: <data> }`, is a shape of a press's; the [load check](../view/README.md#the-panel-check) refuses it in a part's view (W005).

```js
export function layout(snapshot, ui) {
  return ui.col({ <prop>: <value> }, <node>, <node>);
}
```

```js
import { ui, inspect, report, picture } from "./kit/panel/index.js";
const inspected = inspect(layout(<snapshot>, ui), { width: <w>, height: <h> });
report(inspected);            // { lines, clean }
await picture(inspected);     // [{ suffix, png, width, height, problems, cut }]
```

## API

| Export | Is |
|---|---|
| `ui` | the builder a `layout` is given: `row`, `col`, `grid`, `gridRow`, `tabs`, `text`, `button`, `slider`, `meter`, `space`, and `ui.piece.<name>`. Asking for another throws, listing these |
| `isPanelNode(value)` | whether `ui` made it |
| `solve(node, cell)` | `{ cell, root, diagnostics }`: every box's place and each text's lines, as plain data. What a page draws; no problems and no fixes, so it is quick |
| `inspect(node, cell)` | `solve`'s result and `problems`, each with a fix |
| `report(inspected)` | the text form: `{ lines, clean }`. It prints no heading: a caller names the view, the state and the size |
| `picture(inspected)` | PNG bytes at 2x, one for each tab a view can show, 32 at most; the first one's `undrawn` names the tabs past that |
| `sendsOf(node)` | every send of a tree: `{ path, type, send, disabled, range? }`, for a check of the names against what a part declares, and for a fuzzer's events (`range` is a slider's `min`, `max`, `step`) |
| `pieces`, `PANEL_CODES`, `COLORS`, `PALETTE` | the pieces' source functions, the codes' texts, the color names, the picture's light colors |

The types are in [`panel.d.ts`](panel.d.ts). `solve` and `inspect` throw a `TypeError` for what `ui` did not make and for a cell whose sides are not numbers from 0 to 1000000; whether `layout` threw, returned no node or is not pure is for its caller to find.

## Nodes

| Node | Props beside `width`, `height`, `key`, `send` |
|---|---|
| `row`, `col` | `gap`, `pad`, `justifyContent`, `alignItems`, `background`, `line`, `scroll` |
| `grid` | `columns`, `gap`, `pad` |
| `gridRow` (no `width` or `height`) | `background`, `line`, `header` |
| `tabs` | `labels` |
| `text` | `color`, `bold`, `wrap`, `maxLines`, `align` |
| `button` | `tone`, `disabled` |
| `slider` | `min`, `max`, `value`, `step`, `disabled` |
| `meter` | `min`, `max`, `value`, `tone` |
| `space` | none |

`line` is `true`, an edge (`top`, `right`, `bottom`, `left`) or a list of edges; `false` is no line, so `line: <condition>` can be written (the node then keeps no `line`).

**`send`** is one of `{ control: "<input>", value: <record> }`, `{ param: "<param>", value: <value> }`, `{ edit: "arg.<address>" | "param.<name>", value: <value> }`: the targets a view element's `wb-control`, `wb-param` and `wb-edit` take. A slider's leaves the value out (`{ param }`, `{ edit }`, or `{ control, field?, value? }`, `value` holding the record's other fields). Only the shape is checked here.

**Pieces** ([`pieces.js`](pieces.js), which imports nothing, so a copy in a package's file works): `ui.piece.heading(<title>, { note })`, `badge(<word>, { tone })`, `field(<label>, <value or node>, <the row's props>)`, `empty(<message>)`, `list(<items>, <item to node>, { empty, gap })`, `table(<columns>, <items>, <item to { cells, …the gridRow's props }>, { empty })`, a column being `{ label, width, align?, maxLines? }`. `list` and `table` scroll, which takes a height on every box around them. A heading's `note` that is `""` is no note. A column's `align` and `maxLines` apply to a cell given as a string, a number or a bool: a node is placed as it is.

A `tone` (a button's, a meter's, a badge's) is `accent`, `good`, `warn` or `bad`; leave the prop out for none.

## What a page must do with a solved box

- Put each box at `x`, `y`, `w`, `h` (cell px, as if nothing were scrolled) and draw each of `lines` as its own element at its own place. **Size nothing from the browser's text.** One monospace stack, 11 px, 15 px lines.
- A box with `props.scroll` scrolls down over `content` px; its descendants' places are relative to it as they are in the data. Put nothing in it past `content`, and place nothing by its scroll position: a trackpad scrolls past the end for a moment, and what is moved there makes the box scroll further for good.
- A `gridRow` with `props.header` stays at the top of the nearest box that scrolls. The rows below pass under it, so paint it `paper` when it names no `background`. With no scrolling box around it, it does not move.
- A `tabs` box holds every child at one place, below `strip` (each label's pressable area and line); show the first, and keep the person's choice across snapshots.
- A line (`props.line`) takes no room. A press on a box with `send` is its whole area, except where a child has its own. A change of the cell's size solves again.
- A box with `props.scroll` shows a vertical scroll bar at its right edge, exactly `SCROLLBAR` px wide ([`layout.js`](layout.js)), in the room the solver keeps for it (Sizes). The bar must not cover more than that; one that overlays the content is fine there, since the gutter is empty.

## Invariants

- **What `solve` returns is plain data**: it survives `JSON.stringify`.
- **A mistake does not stop the solve.** It is recorded on its node, the bad prop is left out, and the rest solves.
- **A fix is offered only if solving with it adds no new problem** and makes none worse ([`fixes.js`](fixes.js) makes the change on a copy and solves it). With no such change the line says so and gives no number to try. Two things are words, not changes tried: what to do about `unmeasured`, and shortening a tab's labels. `maxLines: 1` is always added as a way to say a cut is meant.
- **Each fix is true on its own.** Two fix lines may name different values for one box; apply one and preview again.
- **Only the first 20 problem lines get a fix tried** (each try solves the tree again). A later one says it was not tried, and to fix the earlier ones and preview again; `unmeasured`, whose fix is words, still gets them.
- **No tree deeper than 200 boxes is ever made** (a `gridRow` counts as one). `ui` puts a text `…` with a `G009` in place of the child that would pass that, and what the child held is gone: from a chain 201 deep, the outer box and the `…` are left. A `gridRow` is never what is replaced; its cells are, a level sooner.
- **A node as JSON holds each child once** (a `gridRow` its `cells`, any other node its `children`), so comparing two layouts' text finds any difference in what `ui` made.
- **One line for repeats**: faults of one kind at like siblings (two or more; the rows of a grid whatever they hold) are one problem with every `path`, and one fix applied to all of them. The tree prints siblings once only from four.
- **A path** is `<type>/<type>[<index>]/…`, counting children from 0, a `null` dropped; in a `gridRow` the index is the column.
- **A text is never wider than the solver says** for a monospace face of up to 0.62 em advance. Characters of unknown width are listed (`unmeasured`).

## Sizes

A size is pixels, `"fit"`, `"fill"` or `{ fill: <weight> }`; no size, weight, `gap` or `pad` is above 1000000. `row`, `col`, `grid`, `tabs` default to `fill` wide and `fit` high; `text`, `button`, `space` to `fit`; `slider`, `meter` to `fill` wide and 15 high. The outer node sits in a column the size of the cell. A `fit` node is never wider than the inside of its parent; heights are never cut down. A row's children are not squeezed: it overflows. In a box sized by its content, `fill` along its direction means the content's size.

**The gutter.** A box with `scroll` keeps `SCROLLBAR` (8) px at its right edge for its bar, whether or not its content overflows, so nothing moves when a list grows. Its children get its width less its `pad` and the gutter, and a `fit` box with `scroll` is that much wider than its content. Columns in pixels that add up to the whole width of a scrolling box therefore overflow it.

**A scrolling box needs a height.** `scroll` on a box whose `height` is left out or `"fit"` is G005 (it never scrolls, so the prop is dropped): give it `height: "fill"` or a number of pixels.

## Problems

| Problem | Meaning |
|---|---|
| `overflow` | content larger than its box, or the outer node than the cell, with no scroll; a grid's cell wider than its column; a line wider than its box (`axis`: `wide` or `high`) |
| `clipped` | a line of text or a button's label was cut, and no `maxLines` said that was meant |
| `empty` | a box of no width or height (a `space` only if it has a `send`: a press nobody can make) |
| `squeezed` | a meter or a slider narrower than 32 px (`wide`); a meter under 7 px high or a slider under 11, or a box that scrolls and shows less than a 15 px line under its header rows if it has them (`high`) |
| `unmeasured` | characters whose width is a guess, or unsupported (right to left, Indic, Thai) |

**The least heights of the bars:** a meter is drawn as a frame 2 px inside its box with the fill 1 px inside that, so under 7 px no fill shows. A slider is pressed and dragged over its whole box and has a knob 3 px lower than it on a 3 px track; at 11 px, the type's size, the knob stands out and a pointer can hit the strip. Both default to 15.

## Codes

| Code | When |
|---|---|
| G001 | wrong arguments: props not an object, no string, a grid with no columns, tabs whose labels do not match, a bar without `min`, `max` or `value` |
| G002 | a prop the node does not take |
| G003 | a wrong value, or numbers that disagree (`max` at or under `min`, `value` outside them, `maxLines` above 1 without `wrap`) |
| G004 | a color literal |
| G005 | `scroll` on a `fit` box |
| G006 | a send that is missing or not one of the shapes |
| G007 | a child that is not a node or `null`, a `gridRow` outside a grid, a row of the wrong length, a header row after another row |
| G008 | two children of one box with one key |
| G009 | boxes more than 200 one inside another |

## The picture

The first part is the cell as a person first sees it (a dashed frame at its edge; what spills past it is drawn), then beside it all that each overfull scrolling box holds, with a dashed line where its view ends. Only problems are outlined, with the numbers `report` gives; `↓<number>` marks one that is below what a box shows. A part longer than 4000 px, or parts together wider than 8000, are cut, and the picture says so. A panel gets 32 pictures at most, in the tabs' order; the text report still covers every tab. A header row is drawn where it sits, not stuck. An overfull box's bar is drawn in its gutter, as at the top of its scroll. The font is X11 misc-fixed 10x20, public domain, generated by [scripts/panel-font](../../scripts/panel-font/README.md): the picture shows where things are and what is broken, not how a page looks. Colors are the light theme's.

## Files

`ui.js` (the builder), `props.js` and `send.js` (what each node takes), `values.js`, `measure.js` (widths, wrap, cut), `layout.js` (the passes), `solve.js` (plain boxes and problem grouping), `problems.js` (what does not fit), `candidates.js` and `fixes.js` (fix lines), `tree.js` (repeats and what is scrolled away), `report.js`, `pieces.js`, `picture.js`, `paint.js`, `canvas.js`, `png.js`, `font.js` (generated), `codes.js`, `index.js`. Tests are in `test/`.

## Not handled

A node placed in many boxes is walked at each of them, so a layout that nests one node twice at every level costs two to the power of the depth.

## Traps

- **A fix test that matches one candidate's words** → candidates are tried in order and the first that solves clean wins, so check which others also solve before asserting a refusal. (confirmed 2026-11-30)

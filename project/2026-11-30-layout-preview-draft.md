# Draft: a layout language the kit solves itself, and its preview

> **Built 2026-11-30, session 26:** the solver, report, picture and pieces are [kit/panel](../kit/panel/README.md); where that differs from this draft, it says what is built. Known differences: `send` has three shapes here (a Grip's is not one); `edit` also takes `param.<name>`; pieces are `ui.piece.<name>`; the diagnostics example below predates the `background` prop and uses a tool's `act` send, which is not built.
> **The page draws panels** (2026-11-30, leaf `xdspXW`): [kit/view](../kit/view/README.md#the-panel-on-the-page). One thing the draft did not foresee: a browser's classic scroll bar takes width the solver does not leave, so the page hides it and lays its own over the content.

> **Corrected 2026-11-30** (leaf `ocMpJ0`): the page no longer hides the browser's scroll bar or lays its own over the content. The solver keeps an 8 px gutter at the right of every box with `scroll`, and the browser's own bar, styled thin and that wide, sits in it ([kit/panel](../kit/panel/README.md#sizes)). The drawn thumb, moved on each scroll, grew the box's scroll height whenever a trackpad scrolled past the end, so a list could be scrolled past its content and its header lost.

*2026-11-30, session 25 (main thread), task `iAhxxo` of [the stage 5 plan](2026-11-30-stage-5-environment-plan.md). **A draft: nothing here is built.** Revised the same day after [five blind legs](2026-11-30-panel-dogfood-findings.md); the revised rules have not been tried. Measurements it rests on are in [the preview spike](2026-11-30-preview-spike-findings.md). Spellings are open until the trials.*

## The shape

**A panel is a pure function from data to a tree of boxes.** It is a render view that returns nodes where a render view returns markup.

```js
// <file>.js, listed in the manifest's "modules"
export function layout(snapshot, ui) {
  return ui.col({ <prop>: <value> }, ui.text(<string>), <node>, …);
}
export const previews = { <name>: { size: [<w>, <h>], snapshot: <snapshot> } };
```

```js
// in the package's UI: a third kind of view, beside `render` and `element`
views: { <view>: { panel: "./<file>.js", label: "<label>", reads: { … } } }
```

Because it is a plain function:

- **Repeating and showing sometimes need no syntax**: `list.map(...)` and `cond ? node : null` (a `null` child is dropped).
- **A component is a function** that takes data and returns a node. A slot is an argument that is a node.
- **It follows the rules render views have**: pure (the same input gives the same tree), total, deciding nothing. Node can call it.

Passed over: a literal tree with its own `repeat` and `when` nodes. A page or a drawing tool could edit that, and could not edit what a function computes. It would be the choice if people editing panels by hand on the page became a goal. The `.show` tree stays a literal, so the page still edits shares.

**SVG drawings stay render views.** A panel is for boxes and text. The two are not two ways to do one thing.

## Nodes

| Node | Takes | Is |
|---|---|---|
| `ui.row(props, …children)` | `gap`, `pad`, `justifyContent`, `alignItems`, `background` (a color), `line` (edges drawn), `scroll` | children left to right |
| `ui.col(props, …children)` | the same | children top to bottom |
| `ui.grid({ columns: [<size>, …], gap, pad }, …rows)` | each row a `ui.gridRow` | columns that line up across rows |
| `ui.gridRow(props, …cells)` | `key`, `send`, `background`, `line`, `header` | one row of a grid, which can be pressed and marked whole; `header: true` stays at the top while the rows below scroll |
| `ui.tabs({ labels }, …children)` | | one child at a time |
| `ui.text(string, props)` | `color`, `bold`, `wrap`, `maxLines`, `align` | one line, cut with `…` if it does not fit; `wrap: true` wraps; `maxLines: <n>` says a cut after that many lines is meant |
| `ui.button(label, { send })` | `send`, `tone`, `disabled` | a box a person presses; a disabled one needs no `send` |
| `ui.slider(props)` | `min`, `max`, `value`, `step`, `send`, `disabled` | a bar a person drags to set a number |
| `ui.meter(props)` | `value`, `min`, `max`, `tone` | a bar that shows a number |
| `ui.space(props)` | size only | empty room |

**Every node** also takes `width`, `height`, `key` (names a repeated item) and, to be pressed, `send`; a `gridRow` takes no `width` or `height`. A press on a box with `send` is its whole area, gaps included, except where a child has its own. `tabs` shows its first child first, and the host keeps the person's choice across snapshots.

**Sizes** are a number of pixels, `"fit"` (as large as the content) or `"fill"` (what is left; `{ fill: <n> }` weighs it). These are `.pen`'s three, shortened. The defaults: a `col` is `fill` wide and `fit` high; a `row` the same; text is `fit`.

**What does not fit** is not hidden silently. A box with `scroll: true` and a fixed or `fill` height scrolls down. Anything else that overflows is clipped and listed by the preview.

**Left out of this version**: free positioning, wrapping rows, minimum and maximum sizes, scrolling sideways, images, icons, text inputs, checkboxes, free drag, hover, keyboard focus order, and state of a component's own (a folded group, a selected row). The editor stays web code.

### How the `.show` tree grows

`{ dir, items: [{ share, cell }] }` is a `row` or `col` whose children are `{ fill: <share> }`. `{ tabs }` is `ui.tabs`. `{ stack }` stays as it is, for framed views. A panel is placed like any view: `<part>.view.<view>`. Nothing in today's workbench files changes.

### What this should retire

A UI's `tiles` (`stat`, `check`, `table`, `plot`, `runs`, `text`, `row`, `col`) is already a small layout language that only the host draws. Once panels are built, `stat`, `check`, `table` and `text` should become components over these nodes and the tile forms retire. `plot` and `runs` need a drawing and a sweep, and are not covered here.

## Theme

Colors are names only, never literals: `paper` (the background), `ink` (body text), `dim` (secondary text), `hair` (lines), `shade` (a marked row's background), `accent`, `good`, `warn`, `bad`. The workbench's theme gives each a value in light and dark (`kit/page/host/host.css` has most of them today). All text is one monospace stack at one size, 11 px, with a 15 px line (Ben, 2026-11-30: monospace "to make our lives easier"). `gap` and `pad` are pixels.

## Sending

`send` is data, not a function: the same four things a view's element sends today, so the host's checks apply unchanged.

```js
send: { control: "<input>", value: <record> }
send: { param: "<param>", value: <value> }
send: { edit: "arg.<address>", value: <value> }
```

A **tool** (diagnostics, the editor) also acts on the run and the text, which no view may today. Those actions, and a tool's own state, are for [the core design](2026-11-30-stage-5-environment-plan.md) (task `J8bvAx`). The shape here is `send: { act: "<action>", with: <data> }`.

**Every problem says how to fix it**, and names the box where the fix goes: content too tall for the cell names the box that could scroll, not only the outer one. A fix is offered only if solving with it adds no new problem. **The output stays short**: repeated siblings that differ only in data print once with a count, a problem repeated across them is one line with a count, and a box scrolled out of sight is marked.

**A slider sends the value it is dragged to**, so its `send` leaves the value out: `{ param: "<param>" }`, `{ edit: "arg.<address>" }`, or `{ control: "<input>", field: "<field>", value: { <the other fields> } }` (`field` is `value` if left out). It previews while it moves and commits when it is let go, as a range input in a render view does. `value` outside `min` to `max` is a mistake, and so is `max` at or under `min`. A slider and a meter are `fill` wide and 15 px high.

## Components and pieces

The kit ships small ones, written with the nodes above and readable as source: `heading`, `badge`, `list`, `table`, `field` (a label and a value), `empty` (what a list shows with nothing in it). A package copies or calls them.

## Preview

```sh
wb preview <target> <view> [--state <name>] [--size <w>x<h>] [--png <file>]
```

`previews` names the states worth looking at, with sample data; without `--state` every one is printed. A view with no previews can be previewed from the run's first snapshot. The output is the tree with each box's place, then the problems. The numbers below show the form and are not a run:

```text
<view> · state <name> · 360x240
col 0,0 360x240 pad 8
  text 8,8 344x15 "<string>"
  grid 8,27 344x45 columns 24 fill 48
    …
problems:
  1 clipped  col/grid[1]/text[0]  "<string>" needs 130 px, has 96
```

| Problem | Meaning |
|---|---|
| overflow | content past its box, with no scroll |
| clipped | text was cut and no `maxLines` said that was meant |
| empty | a box of zero width or height |
| squeezed | a meter or a slider narrower than 32 px |
| unmeasured | characters whose width is a guess (CJK, emoji) or unsupported (right-to-left, Indic, Thai) |

A structural mistake (an unknown prop, a color literal, `scroll` on a `fit` box, a `send` naming what the part does not declare) is a diagnostic with a code and a fix, found at load by the render check as markup mistakes are today.

`--png <file>` draws the boxes and text at 2x with a bitmap font, outlining only the problems and numbering them as the text does. It draws all the content, past the cell and past what a box has scrolled out of sight, and marks where each ends. The font is X11 misc-fixed 10x20, public domain (Ben, 2026-11-30: "use a readable public domain bitmap (don't go too small of a grid)"). **It is a placeholder:** it shows where things are and what is broken, not how the page looks. A font shared with the page, its letters rendered to bitmaps ahead of time, would be the next step if the picture should look like the page. The text form is complete without a picture. `sleepy shot` of the real page is an optional level above both.

### One solver, and the page obeys it

The solver in `kit/` measures, wraps and cuts text, and gives every box its place. The page puts each box there and draws each wrapped line as its own element; it sizes nothing from the browser's text. Text advances are 0.62 em for Latin, Greek and Cyrillic, 1 em for wide and unknown characters, 1.37 em for emoji (the spike's recommendation; that this is never too narrow for the measured monospace faces is arithmetic, not a run). A change of the cell's size solves again.

## Written in the language

These two check that the language can say what is needed. **The blind legs must not see them**, or they will copy them.

### Diagnostics

```js
export function layout({ diagnostics }, ui) {
  if (!diagnostics.length) return ui.col({ pad: 8 }, ui.text("No diagnostics.", { color: "dim" }));
  const sources = [...new Set(diagnostics.map((d) => d.source))];
  return ui.col({ pad: 8, gap: 8, scroll: true, height: "fill" }, ...sources.map((source) => {
    const mine = diagnostics.filter((d) => d.source === source)
      .sort((a, b) => Number(b.severity === "error") - Number(a.severity === "error"));
    return ui.col({ key: source, gap: 4 },
      ui.row({ gap: 6 }, ui.text(source.toUpperCase(), { bold: true, color: "dim" }), ui.text(String(mine.length), { color: "dim" })),
      ...mine.map((d, i) => ui.row({ key: i, gap: 8, pad: [2, 8], fill: "fill",
        send: d.line === undefined ? undefined : { act: "reveal", with: { file: d.file, line: d.line } } },
        ui.text(d.code, { bold: true, color: d.severity === "error" ? "bad" : "warn" }),
        ui.text(d.message, { wrap: true, width: "fill" }))));
  }));
}
```

### A survey panel: the tally

```js
export function layout({ state }, ui) {
  const row = (label, value) => ui.row({ key: label, justifyContent: "space_between" }, ui.text(label, { color: "dim" }), ui.text(String(value)));
  return ui.col({ pad: 8, gap: 4 },
    ui.text(state.title, { bold: true }),
    row("found", state.found),
    row("points", state.points),
    row("left to take", state.left),
    state.found > 0 && state.left === 0 ? ui.text("all taken", { color: "good" }) : null);
}
```

Writing them showed:

- Diagnostics needs `wrap` with `fill` width inside a row, so the solver must size widths before heights.
- A press needs an area, not a button, so every node takes `send`.
- Neither needed `grid`, `tabs` or `button`. The trials should include a task that does.

## Open

1. ~~The font in `kit/`~~ Ruled 2026-11-30: a public-domain bitmap font (above).
2. **Whether `ui` is passed in or imported.** Passed in here, so a package's file imports nothing.
3. **Snapshot of a tool**: what `diagnostics` is, and where it comes from, is the core design's.
4. **One text size.** A second size costs the solver little and the picture a second font.
5. **A panel's purity check** can reuse the render check; its fuzzer needs the press events listed from the tree, which is easier than from markup.

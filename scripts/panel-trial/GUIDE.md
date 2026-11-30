# Panels

A panel is a pure function from data to a tree of boxes. A solver places the boxes; a preview prints where each one landed. Words in `<angle brackets>` are for you to fill in.

## The file

One JavaScript module with two exports and no imports of the panel language:

```js
export function layout(snapshot, ui) {
  return ui.col({ <prop>: <value> }, <node>, <node>);
}
export const previews = {
  <name>: { size: [<width>, <height>], snapshot: <snapshot> },
};
```

- `layout` gets the data (`snapshot`) and the builder (`ui`), and returns one node.
- `previews` names the states worth looking at: a cell size in pixels and sample data. Include every state that looks different (nothing to show, a lot to show, long strings).
- `layout` is pure: the same snapshot gives the same tree. It does not change the snapshot, read a clock or use random numbers.
- It is a plain function: repeat with `<array>.map(…)`, show or hide with `<condition> ? <node> : null`, and write a component as a function that returns a node.

## Check it

```sh
check.sh <panel file> [--state <name>] [--size <width>x<height>]
```

Without `--state` every preview is printed. `--size` replaces the preview's size. The exit status is 0 only with no errors and no problems.

## Nodes

| Call | Is | Props of its own |
|---|---|---|
| `ui.row(props, <node>, …)` | children left to right | `gap`, `pad`, `justifyContent`, `alignItems`, `fill`, `line`, `scroll` |
| `ui.col(props, <node>, …)` | children top to bottom | the same as `row` |
| `ui.grid(props, <row>, …)` | columns that line up across rows; each `<row>` is an array | `columns` (required), `gap` |
| `ui.tabs(props, <node>, …)` | a strip of labels and one child at a time | `labels` (required) |
| `ui.text(<string>, props)` | one line of text | `color`, `bold`, `wrap`, `align` |
| `ui.button(<string>, props)` | a box a person presses | `send` (required), `tone` |
| `ui.space(props)` | empty room | none |

There are no other nodes.

- **Every node** also takes `width`, `height`, `key` and `send`. No node takes any prop not listed for it.
- The props object comes first for `row`, `col`, `grid` and `tabs`, and may not be left out: pass `{}`. It is optional for `text` and `space`.
- A prop whose value is `undefined` counts as absent.
- A child is a node or `null`; `null` is dropped. `false`, `undefined`, strings, numbers and arrays are errors: spread an array with `...<array>`.
- `ui.text` takes a string: pass `String(<number>)` for a number.

### Props

| Prop | Value |
|---|---|
| `width`, `height` | a size (below) |
| `key` | a string or number naming a repeated item; unique among its siblings |
| `send` | what a press sends (below) |
| `gap` | pixels between children (in a grid, between columns and between rows) |
| `pad` | pixels inside the edges: `<pixels>`, or `[<top and bottom>, <left and right>]` |
| `justifyContent` | along the row or column: `"start"`, `"center"`, `"end"`, `"space_between"` |
| `alignItems` | across it: `"start"`, `"center"`, `"end"` |
| `fill` | the background, a color name |
| `line` | edges drawn: `true` (all), an edge, or a list of `"top"`, `"right"`, `"bottom"`, `"left"`. A line takes no room |
| `scroll` | `true`: the box scrolls down |
| `color` | the text's color name |
| `bold` | `true` or `false` |
| `wrap` | `true`: the text takes as many lines as it needs |
| `align` | the text within its own box: `"start"`, `"center"`, `"end"` |
| `tone` | `"accent"`, `"good"`, `"warn"`, `"bad"` |
| `columns` | a list of sizes, one for each column |
| `labels` | a list of strings, one for each child that is not `null` |

### Colors

Only these names, never a literal color: `paper`, `ink`, `dim`, `hair`, `fill`, `accent`, `good`, `warn`, `bad`.

## Sizes

A size is one of:

- `<pixels>`: that many.
- `"fit"`: as large as the content.
- `"fill"`: what is left. `{ fill: <weight> }` takes a larger or smaller share.

Defaults:

| Node | width | height |
|---|---|---|
| `row`, `col`, `grid`, `tabs` | `"fill"` | `"fit"` |
| `text`, `button`, `space` | `"fit"` | `"fit"` |

Rules:

- The panel's outer node sits in a column the size of the cell. By default it is as wide as the cell and as high as its content; `height: "fill"` makes it as high as the cell.
- Along a row (widths) or a column (heights), fixed and `"fit"` children take their size first; `"fill"` children share the rest by weight.
- Across a row or column, a `"fill"` child takes the whole room.
- A `"fit"` node is never wider than the inside of its parent. Heights are never cut down.
- Children of a row are not squeezed: if they add up to more than the row, the row overflows.
- Inside a box that is as large as its content, there is nothing left to share, so `"fill"` along that box's direction means the content's size. For `"fill"` heights to share the cell, every box from the outer node down needs a height that does not come from its content.
- Widths are worked out before heights, so wrapped text makes its box taller.
- `scroll` needs `height: "fill"` or a number. It scrolls only when that height is less than the content.

### Grid

Each row has one entry for each column; `null` leaves a cell empty (and a `null` in place of a whole row drops it). A `"fit"` column is as wide as its widest cell. A node in a cell is sized against its column: `"fill"` takes the column's width. To align text to the end of a column, give it `width: "fill"` and `align: "end"`. A row is as high as its highest cell.

### Tabs

The strip is 19 px high; each label takes its text width plus 6 px on each side. The children sit below it, and the box is as high as its highest child. The preview shows every child under its label.

## Text

All text is one monospace font, 11 px, with 15 px lines.

- A Latin, Greek or Cyrillic character or common punctuation is 6.82 px wide (0.62 of 11); a string's width is rounded up to a whole pixel. Wide characters are 11 px and emoji about 15 px, and the preview lists them as unmeasured, as it does other characters it has no width for.
- Without `wrap`, a text is one line, cut with `…` if its box is too narrow. A newline is shown as a space.
- With `wrap: true`, lines break at spaces and hyphens, a word wider than the box breaks anywhere, and a newline starts a new line. In a row, give wrapped text `width: "fill"` or a number.
- A button is 19 px high and its label's width plus 8 px on each side. Its label is one line.

## Send

`send` is data, not a function. It goes on any node, which is then something a person can press. It is a plain object in one of these forms:

```js
{ control: "<input>", value: { <field>: <value> } }   // a record to a Control
{ param: "<param>", value: <value> }                  // set a param
{ edit: "arg.<address>", value: <value> }             // edit an argument
{ act: "<action>", with: <data> }                     // a tool's action; with is optional
```

Values are plain data: no functions, no `undefined` inside.

## Reading the preview

```text
<file> · state <name> · <width>x<height>
<node> <x>,<y> <width>x<height> <props>
  <node> <x>,<y> <width>x<height> "<string shown>" <props>
errors:
  <code> <path>  <what is wrong>
    fix: <what to do>
problems:
  <number> <kind>  <path>  <detail>
```

- Places are pixels from the cell's top left. Indentation shows nesting.
- A cut text shows what is left of it. Lines of a wrapped text follow it, each after a `|`.
- A scrolling box shows how high its content is.
- A path names a node by its place: `<node>/<node>[<index>]/<node>[<index>]`, counting children from 0. In a grid it is `<node>[<row>,<column>]`.
- **Errors** are mistakes in how the tree is written. Each says its fix. A wrong prop is ignored in the tree shown.
- **Problems** are faults in the layout at that size:

| Problem | Meaning |
|---|---|
| `overflow` | content is larger than its box (or the outer node than the cell), with no scroll |
| `clipped` | a line of text was cut |
| `empty` | a box of zero width or height (a `space` is never listed) |
| `unmeasured` | characters whose width is a guess, or that are not supported (right to left, Indic, Thai) |

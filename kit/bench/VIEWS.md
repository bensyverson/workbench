# Bench views: what a package shows, and what a person does to it

**This is the spec for stage 3's surface**: how a package draws its Programs' runs in Bench, how a person plays them (Controls, Grips, clicks, bound inputs, drags), and what the kit checks of it. It adds to [LANGUAGE.md](LANGUAGE.md), [MODULES.md](MODULES.md) and [WORKBENCH.md](WORKBENCH.md), whose rules all still hold. bench-check, bench-eval and `crates/wb-ui` are to be built to it, citing its rules by id; [the wb-ui plan](../../project/2026-12-06-wb-ui-plan.md) says why each choice was made. **The checker and the interpreter hold it** (bench-check's `ui` block, `Control<R>` and `Path<T>`; bench-eval's built UI); wb-ui's Grips, Controls, panels and the render check are later leaves. The vocabulary is [`packages/view/`](packages/view/), built in: `use "view"` finds it with no folder. What is left is listed in [What does not check yet](#what-does-not-check-yet).

**Rule ids** work as in LANGUAGE.md: an area and a name in bold brackets, stable, never reused, and **unique across LANGUAGE.md, MODULES.md, WORKBENCH.md, [VIEW-CODES.md](VIEW-CODES.md) and this file**. Syntax shown as `<name>` is a placeholder (`[guarantee.placeholders]`): take names and numbers from your package and your task, never from a snippet. **Read to the end**: the last section is "Not in this spec", and the stand-ins you write today are in "What does not check yet", just before it; a reader that returns part of a file must be called again from where it stopped.

**[ui.serves]** A view's rules are checked against workbenches that are not the founding three: **Lens Bench** (a cross-section drawn in a frame of millimeters, with a handle on each surface's radius and semi-diameter and on each gap's thickness that a person drags to edit the Program's text; a prescription table whose row a person clicks to choose), **the PEG playground** (a parse tree drawn as nested lists of any depth, each node a click that marks its span in the source; a source box bound to a text Control; marks on the source where an error is) and **the FM synth** (number knobs over operators' ratios, played on screen, by MIDI CC and by keys). The kit hardcodes no workbench's vocabulary: every view, Control, field and target is the package's own, and no string names one. Each names a package's own `<view>`, `<input>` and `p.<field>`, never the kit's.

## The `ui` block

```
pub ui <B> {
  /// <label>
  fn <view>(st: <State>, p: <B>, v: View) -> Node { … }
  /// <label>
  fn <view2>(st: <State>, p: <B>, v: View) -> Node @ <F> { … }
  /// <label>
  fn <panel>(st: <State>, p: <B>, v: View) -> Box { … }

  frame <F>(st: <State>, p: <B>) -> Extent { … }

  /// <label>: <note>
  control <input> = .<kind>(<key>: <value>, …)

  page = .row(items: [(<share>, .pane(view: <view>)), (<share>, .controls)])

  preview <sample>(<width>, <height>) -> (<State>, <B>) { … }
}
```

- **[ui.block]** **A package's UI is one `ui <B> { … }` block**, beside its `language <B>` block, `pub` as the language is, at most one per package (`[settle.language-one]`'s rule). `<B>` is the language's root builder. Its entries are views, panels, frame extents, Controls and previews (and actions, drafted in "Actions (draft)" and not built); anything else in it is refused, with the nearest entry word. A package with no `ui` block is shown by its `text` hook (`[wb.page-text]`). **A Program file may hold the `ui` block of a builder it imports** (`use "<package>" { <B>, … }` then `pub ui <B> { … }` beside the Program that builds one): the package's own `language` is read, and the block's views and Controls are the file's, so a package with no `ui` of its own can be given a form and views by the file that uses it.
- **[ui.view]** **A view is a function in the block** with the shape `fn <view>(st: <State>, p: <B>, v: View) -> Node`: `<State>` is `init`'s return type, and parameter names are free. It returns web markup the browser lays out (`[node.surface]`). Written `-> Node @ <F>`, the view draws in the frame `<F>` its package declares (`[frame.decl]`, 2-D): its geometry is in `<F>`'s units (`[land.units]`). A view's name is its function's, and a workbench file places it as `<part>.view.<view>` (leaf `4jWnye`).
- **[ui.panel]** **A panel is a function in the block that returns `Box`**, `fn <panel>(st: <State>, p: <B>, v: View) -> Box`: boxes and text the kit lays out itself (`[panel.box]`). A panel has no frame: `-> Box @ <F>` is refused.
- **[ui.label]** **A view's, panel's or Control's label is the first line of its `///` doc comment**; the rest is its note, shown to people (`[port.doc]`'s rule). With no doc comment, the name is the label. `/// <label>` then `/// <note>` on the lines above `fn <view>(…)`.
- **[ui.frame]** **`frame <F>(st: <State>, p: <B>) -> Extent { … }` gives a frame's extent now**: its least and greatest point, in `<F>`'s units (`[land.extent]`, MODULES.md `[frame.extent]`). Every frame a view draws in needs one; a frame entry no view uses is a warning. `<F>` is a frame the package declares, never a unit (a unit has no origin). `Extent` is a type of the `view` package, imported like `Node`: `use "view" { Extent, … }`.
- **[ui.functions]** **The block's functions are run-time code** (`[time.run]`): they may call any function in scope, and `reads` and `site` are refused in them (`[decide.build-only-code]`). They are pure: a view has no clock or random number unless the state holds one, so the same arguments give the same nodes. `fn <view>(st: <State>, p: <B>, v: View) -> Node { return <helper>(st, p) }`.
- **[ui.names]** **A Control's name is a name of the package, of the kit type `Control< <R> >`**, written bare where a `Control` goes (`send(<input>, …)`, `play(<input>, …)`), as a top-level `let`'s is. A name the block does not declare is refused with the nearest (kit/view's W005). Views and panels are named only by the workbench file (`<part>.view.<view>`); no gesture names one. **Grips are not declared**: each is the gesture on its handle (`[grip.handle]`).
- **[ui.page]** **`page = <cell>` is where a Program run alone lays out its views** (at most one per block): the same split vocabulary as a workbench's `.show(...)` (`[wb.page]`), so a Program is a one-part workbench for layout and its panes are the dock's default arrangement the same way (`[wb.views]`; the person's own arrangement, kept per file, still wins). A cell is `.pane(view: <view>)`, a view or panel of this block named bare (a name the block lacks is refused with the nearest, `[decide.did-you-mean]`; `Pane` is a kit type of the `view` package, made only by the checker from such a name, as a Control's name is), `.row(items: [(<share>, <cell>), …])` or `.column(items: …)` (a share is a positive number), `.tabs(items: [<cell>, …])`, or one of the generated panes `.controls` (the Controls' form), `.editor` and `.diagnostics` (the page's own). A view is placed once (a view placed twice is refused). With no `page` the page lays the views out in equal tiles (`page::default_layout`). **A part of a workbench ignores it**: a workbench's `.show` places the part's views (`<part>.view.<view>`), the tree there being the composer's. This is the kit's one mechanism for layout (`PageCell` and `workbench_layout`), reached by a workbench file's `.show` and by a package's `page`.
- **[ui.preview]** **`preview <sample>() -> (<State>, <B>) { … }` is a situation every panel and view is laid out on** with no run: `wb preview` and the render check use it (the Program a chain written in the body, `<B>().<step>(…)`, which may declare no names, `[settle.name-where]`). Its sends are checked by name and type only. A sample names no view and no size: every view of a language is drawn from the one state, so a sample is a state, and a cell size belongs to the view being laid out (`wb preview --size`, else the tool's default cell). *(Ben, 2026-12-06, S7DSZO: passed over, `preview <sample> for <view> (<w>, <h>)`, right if a sample should stay a check of one view.)*

## What a view receives

- **[render.receives]** **A view gets the state, the Program and the kit's `View`**: `(st: <State>, p: <B>, v: View)`. What the Program says is read from `p`, not copied into the state (`[lang.program-not-copied]`); value outputs are `out` fields of the state (`[port.out]`); a param the Program holds is `p.<field>.value`.

  ```
  record View { time: f64, paused: bool, live: bool, extent: Extent? }
  record Extent { min: vec2, max: vec2, y: YAxis = .down }    // enum YAxis { down, up }, [land.y]
  ```

  `time` is the run's time in seconds, for display only; `live` is false while a person has scrubbed back; `extent` is the view's frame's extent (`[ui.frame]`), `none` for a view with no frame. There are no reads (JS `reads` retire: compute in a function of your own) and no Grip list (Grips are gestures, `[grip.handle]`).
- **[render.total]** **Make a view total.** A trap in a view (an index out of range) is W001: the view is listed once and its part is shown by its `text` until the next rebuild, and the run goes on. Read an item with `<xs>.get(<i>)` where the list may be short.
- **[render.decides-nothing]** **A view decides nothing.** What is worth testing, replaying or wiring is in the state, an output or the Program; the view maps them to nodes and gestures to sends. A choice a person makes in a view (which row, which node) is a Control's record that `step` keeps (`[gesture.send]`), so it is logged and replayed. `on: send(<input>, <Rec>(<field>: <value>))`, and `step` keeps `<field>`.

## Nodes: web markup

```
el(.<tag>, .(<attr>: <value>, <attr>: <value>), [<child>, <child>])
text(<string>)
```

- **[node.surface]** **A view returns a `Node`**: an element, made with `el(.<tag>, .(<attr>: <value>, …), [<child>, …])`, or text, `text(<string>)`. Both come from the kit's `view` package: `use "view" { Node, View, el, text, send, … }` (`[ui.package]`; a gesture is imported as it is used: `send`, `set`, `bind`, `play`, `grip`, `drag`). The browser lays a node tree out with its own CSS; the core diffs one render's tree against the last and sends DOM patches by node id ([the migration plan](../../project/2026-12-04-rust-core-migration-plan.md), "The boundary").
- **[node.el]** **`el` takes a tag, a record of attributes and a list of children**, by position. The attributes are one kit record, `Attrs`, written with `.(<attr>: <value>, …)` where every attribute left out is absent; `.()` is none. A child list is any `[Node]` expression: `<items>.map(<fn>)`, a `var` you push to, a literal.
- **[node.text]** **Text is data, never markup**: `text(<string>)` shows the string as it is, `<` and `&` included. Nothing is escaped by hand and no text can make an element. A label inside an SVG drawing is an element, `el(.text, .(at: <point>), [text(<string>)])`.
- **[node.tags]** **The tags are a closed enum, `Tag`**, written `.<tag>` (the table below). A tag that is not a member cannot be written, so a view makes no script, style, link, image, canvas or frame element: what is not in the table is refused by the checker with the nearest member. A tag holds the children its element allows in HTML and SVG; `.foreignObject` holds HTML inside SVG, and `.svg` starts SVG inside HTML.
- **[node.key]** **`key: <string>` gives an element its identity among its siblings**: the diff matches keyed children by key and the rest by place, so an item removed from the middle of a list takes its own element, focus and scroll with it. Give each item of a list that changes a key; two siblings with one key are a finding (the render check, G008's meaning).
- **[node.reserved]** **`image` is a reserved node case**: an image of pixels drawn by the browser (a buffer the core fills). It is not in the `Node` union yet ([the backlog](../../project/backlog.md), 2026-12-06 "The image node"). The GPU surface this rule also reserved is built ("A GPU surface", below, leaf `mgp1Vd`): `el`, `text` and `surface` make the nodes.

| Kind | `Tag` members, each the element of that name |
|---|---|
| SVG | `svg`, `g`, `rect`, `circle`, `ellipse`, `line`, `polyline`, `polygon`, `path`, `text`, `tspan`, `foreignObject` |
| HTML blocks | `div`, `p`, `pre` (monospace, white space kept), `section`, `details`, `summary`, `h1`, `h2`, `h3`, `h4`, `hr` |
| HTML text | `span`, `b`, `i`, `em`, `strong`, `code`, `small`, `sub`, `sup`, `br` |
| HTML lists and tables | `ul`, `ol`, `li`, `table`, `thead`, `tbody`, `tr`, `th`, `td` |
| HTML native controls (`[attr.input]`) | `label`, `input`, `select`, `option`, `textarea`, `button` |

## Attributes

- **[attr.typed]** **An attribute's value is typed where the core reads it, and a `String` only where the browser alone does** (Ben, 2026-12-06, fork B1): numbers, colors, point lists, the frame point `at` and every gesture are typed; `style`, `class`, `d` and `title` are strings. An attribute the record does not have is refused by the checker with the nearest field (an unknown name is no field of the record). `.(<number attr>: <f64>, fill: <Color>, points: [vec2(<x>, <y>), …], style: "<css>")`.
- **[attr.table]** **The table is `Attrs` in `packages/view`, and it is closed.** wb-ui holds it again as data (which tags take which attribute, and the DOM name each is written as), and a test compares the two with this table. Write `.(<attr>: <value>)` with the first column's name.

  | Attribute | Type | DOM name | Tags | Unit |
  |---|---|---|---|---|
  | `x`, `y`, `width`, `height` | `f64` | same | `rect`, `svg`, `foreignObject`; `x`, `y` also `text`, `tspan` | geometry (`[land.units]`) |
  | `cx`, `cy`, `r` | `f64` | same | `circle` | geometry |
  | `rx`, `ry` | `f64` | same | `ellipse`, `rect` | geometry |
  | `x1`, `y1`, `x2`, `y2` | `f64` | same | `line` | geometry |
  | `points` | `[vec2]` | `points` | `polyline`, `polygon` | geometry |
  | `d` | `String` | `d` | `path` | geometry, SVG's path syntax |
  | `dx`, `dy`, `strokeWidth`, `fontSize` | `f64` | `dx`, `dy`, `stroke-width`, `font-size` | SVG shapes and text | pixels, always |
  | `fill`, `stroke` | `Color` | same | SVG shapes, `text`, `g` | |
  | `color`, `background` | `Color` | CSS `color`, `background` | HTML elements | |
  | `opacity` | `f64 in 0...1` | same | any | |
  | `dash` | `[f64]` | `stroke-dasharray` | SVG shapes | pixels |
  | `cap`, `join` | `Cap`, `Join` | `stroke-linecap`, `stroke-linejoin` | SVG shapes | |
  | `anchor`, `baseline` | `Anchor`, `Baseline` | `text-anchor`, `dominant-baseline` | `text`, `tspan` | |
  | `weight`, `face` | `Weight`, `Face` | CSS `font-weight`, `font-family` (the kit's three stacks) | any | |
  | `transform` | `[Transform]` | `transform` | SVG elements | the element's own units |
  | `style`, `class`, `title` | `String` | same (`title` is a tooltip) | any | |
  | `kind` | `InputKind` | `type` | `input` | |
  | `min`, `max`, `step` | `f64` | same | `input` | the target's (`[gesture.range]`) |
  | `checked`, `disabled`, `open` | `bool` | present or absent (`checked` on an `option` is its `selected`) | `input`, `option`; `input`, `select`, `textarea`, `button`; `details` | |
  | `placeholder`, `maxLength`, `rows`, `cols` | `String`, `int` | `placeholder`, `maxlength`, `rows`, `cols` | `input`, `textarea` | |
  | `colspan`, `rowspan` | `int` | same | `th`, `td` | |
  | `at`, `from` | `vec2` | none: the kit's (`[land.at]`, `[drag.point]`) | any element of a framed view | frame units |
  | `on` | `Gesture` | none: the kit's (`[gesture.one]`) | any | |
  | `drag`, `over` | `Drag`, `Over` | none: the kit's (`[drag.record]`, `[drag.over]`) | any but a native control | |
  | `key` | `String` | none: the kit's (`[node.key]`) | any | |
- **[attr.misplaced]** **An attribute on a tag the table does not give it is a finding of the render check** (W007), found on the rendered nodes, since the tag and the record are separate values. Write each attribute only on the tags its row names. `el(.<tag>, .(<attr its row does not name>: <value>), [])` is W007.
- **[attr.color]** **A color is a `Color`**: `.rgb(r: <r>, g: <g>, b: <b>)` with each channel from 0 to 1 (`a:` 1 when left out), `hex(0x<rrggbb>)`, `.ink(of: .<ink>)` for one of the kit's inks (`paper`, `ink`, `dim`, `hair`, `shade`, `accent`, `good`, `warn`, `bad`: on a view's paper, the light theme's), `.noPaint` (SVG's `none`: nothing painted, and the shape takes no pointer) or `.current` (the text color). A shape that must take the pointer and show nothing is filled `.rgb(r: 0, g: 0, b: 0, a: 0)`. On an HTML element, paint nothing by leaving the attribute out, `background: if <chosen> { <color> } else { none }` (the field is `Color?`); `.noPaint` there is CSS `transparent`.
- **[attr.input]** **A native control is `.input` with a `kind:`, or `.select`, `.textarea` or `.button`** (a `.button` takes `on: send(<input>, <record>)`, the one gesture of a native control that is no value of its own; the others play or bind a value, `[gesture.one]`): `el(.input, .(kind: .range, on: bind(<target>)), [])`. The kinds are `text`, `number`, `range`, `checkbox`, `radio` and `color`; one no person changes (`hidden`, `file`, `submit`) cannot be written. A `.select` bound to a target of an enum type, or played by a `choice` Control, gets its options from the type, one per member, its text the member's name; any other `.select` lists its own, one `.option` each (`[gesture.options]`).

## The paper

- **[paper.light]** **A view is on light paper in both of the host's themes**: a white ground, dark ink for text that names no color, and light native controls (kit/view's `paper.js`, which wb-ui's static stylesheet keeps). Write a view for a light page; a view that paints its own dark ground sets its own ink: `el(.svg, .(background: <color>), […])`. Panels and generated views follow the theme instead (`[panel.page]`).

## The frame rule

```
pub ui <B> {
  fn <view>(st: <State>, p: <B>, v: View) -> Node @ <F> {
    return el(.svg, .(), [
      el(.<shape>, .(<x attr>: <x>, <y attr>: <y>, strokeWidth: <pixels>), []),
      el(.text, .(at: vec2(<x>, <y>), dx: <pixels>, fontSize: <pixels>), [text(<string>)]),
      el(.circle, .(at: vec2(<x>, <y>), r: <pixels>, on: grip(.<kind>(…))), []),
    ])
  }
  frame <F>(st: <State>, p: <B>) -> Extent { return Extent(min: vec2(<x0>, <y0>), max: vec2(<x1>, <y1>)) }
}
```

- **[land.units]** **In a framed view, geometry is in frame units and everything else in pixels.** An element with no `at` is geometry: its coordinates (the table's "geometry" rows) are `<F>`'s units, stretched to the view's box, and its strokes stay `strokeWidth` pixels. Text sizes, `dx`, `dy` and dashes are pixels at any size. In a view with no frame, every number is CSS pixels.
- **[land.root]** **A framed view returns one `.svg` element with no size**: the kit sizes it to the view's box and fits the extent in it (`[land.y]` says which corner is which). Another root, or a size on it, is W007. There is no `viewBox`: a drawing in a package's own units is a framed view. `el(.svg, .(), [<geometry>, <lifted element>, …])`.
- **[land.y]** **y runs down the screen unless the extent says `y: .up`.** By default `extent.min` is the top left and `extent.max` the bottom right, as in SVG. A frame whose doc comment says its y runs up (a cross-section's height above an axis, a plot) returns `Extent(min: <least>, max: <greatest>, y: .up)` from its `frame` entry: `min` is then the bottom left, the geometry is flipped and every `at` element stays upright, as `[land.mirror]` does, and a Grip's travel and `axis` are in the frame's own directions either way. `dx` and `dy` are pixels, `dy` toward the bottom of the screen.
- **[land.at]** **`at: vec2(<x>, <y>)` lifts an element out of the geometry** and draws it with its origin at that frame point, in pixels: write it around `0, 0` (`r`, `x`, `y`, `dx`, `dy` are pixels there). Labels and handles go here. A `.text` with no `at` in a framed view is W007 (it would be sized in frame units). A lifted element keeps the gestures of the elements around it (a label inside a handle drags with the handle) and nothing else of theirs (a `class`, a `transform`, an `opacity`). `at` in a view with no frame is W007.
- **[land.extent]** **The extent comes from the frame's `frame <F>` entry** (`[ui.frame]`), computed from the state and the Program each time the view renders, and handed to the view as `v.extent`. While a pointer is held on the view, the kit keeps the extent and the place it had at the press, so a drag that changes the extent does not move the view under the hand; the view is fitted again at the release (kit/page/host's hold).
- **[land.mirror]** **A stack whose edge mirrors the view mirrors the geometry, and flips every `at` element back**, so text reads left to right (leaf `4jWnye` places stacks). There, `el(.text, .(at: vec2(<x>, <y>)), [text(<string>)])` stays upright.

## A GPU surface

```
use "view" { Node, View, el, surface, send, … }

fn <view>(st: <State>, p: <B>, v: View) -> Node @ <F> {
  let <k> = f32(st.<field>)
  return el(.svg, .(), [
    surface((<pt>) => <…>, .(x: <x>, y: <y>, width: <w>, height: <h>)),   // <…>: a vec4f from <pt> and <k>
    el(.<shape>, .(<attr>: <value>), []),
  ])
}
```

MODULES.md's "GPU functions" rules (`[gpu.*]`) hold here. The ids below stay in plain brackets, as that section's do (parked as bold rules: [the backlog](../../project/backlog.md), 2026-12-07 "The `[gpu.*]` ids as rules").

- [gpu.surface] **`surface(<shader>, .(x: <x>, y: <y>, width: <w>, height: <h>))` fills a rectangle with a `gpu` function's colors**, computed per pixel on the GPU. `<shader>` is a `gpu (vec2f) -> vec4f` (MODULES.md `[gpu.word]`): a lambda written in the view, in place as `surface((<pt>) => { … }, .(…))` with the view's locals captured (`[gpu.uniforms]`; a lambda bound to a `let` first needs the type, `let <shader>: gpu (vec2f) -> vec4f = (<pt>) => { … }`, since a bare lambda's parameter has no type, A034), or one the Program holds, `surface(p.<field>, …)` for a builder field `<field>: gpu (vec2f) -> vec4f`. A surface is a `Node` from the `view` package and goes where an SVG shape goes, in an `.svg` or a `.g`: in a framed view its rectangle is geometry in frame units (`[land.units]`), and in an `.svg` with no frame it is CSS pixels. It is a lifted layer: its canvas is placed in the frame's units but drawn above all of the view's geometry (a canvas composites above what shares its pixels in WebKit), whatever its place among its siblings, so a plot's axes and labels or a handle that must show over it are written as HTML or SVG outside its rectangle, or the surface is not under them. A stacking order among siblings is not kept. Lens Bench draws a test chart seen through the lens with one, in millimeters on the sensor.
- [gpu.surface-attrs] **Its attributes:** `x`, `y`, `width` and `height` (all four, or W007; `(x, y)` is the rectangle's least corner, the bottom left in a frame whose y runs up), `key` and `title`. **Not built yet:** the gestures a `.rect` takes (`on`, `drag`, `over`, `from`); a surface that sets one is W007 today, and a gesture over a surface is written on a shape drawn over its rectangle. Any other attribute (a paint, `opacity`, `transform`, `style`, `class`) is W007. `.()` holds them as it does for `el` (`[node.el]`).
- [gpu.pixel] **A pixel's input is the point at its center, in the surface's own units.** Over a grid of `<W>` by `<H>` pixels, pixel (`<i>`, `<j>`) gets `vec2f(<x> + (<i> + 0.5) * <w> / <W>, <y> + (<j> + 0.5) * <h> / <H>)`, where `<i>` counts along the frame's x and `<j>` along its y. So in a frame whose y runs up (`[land.y]`) row 0 is at the bottom of the screen, and in one whose y runs down it is at the top; a mirrored stack moves the picture with the geometry (`[land.mirror]`). The result is the pixel's red, green, blue and alpha, each from 0 to 1, and alpha is drawn as given (a surface may be translucent): a value outside 0 to 1 shows clamped, and `nan` shows as the GPU draws it. A surface with no rectangle fills the whole frame and gets the frame's own units, the same grid over the frame's extent (a frame from -1 to 1 in x gives the shader x from -1 to 1), not the unit square; in a view with no frame it is the unit square, y up. The input is an `f32` (`[decide.vectors-f32]`), so keep the frame's numbers near its origin: far from it, neighboring pixels round to one point. A surface over the unit square in a y-up frame gets GL's own `gl_FragCoord.xy / <resolution>`. *(Drafted 2026-12-06, leaf zQmw3q, the plan's option c. Passed over: the unit square with y up whatever the frame (GL's and fields' convention), which makes Lens Bench and a plot convert every pixel to their own units; the unit square with y down, as an unframed view runs; the pixel's whole-number index, which changes with the window's size; and a surface as a framed view's whole root, which leaves no room for axes or handles over it. In the surface's own units, Lens Bench gets millimeters, a plot its data units, and fields a y-up frame from 0 to 1, or the book's 150-pixel panel.)*
- [gpu.resolution] **One pixel per device pixel**: `<W>` and `<H>` are the rectangle's size on the screen times the device pixel ratio, rounded, and they change when the view's box does. The point each pixel shows comes from the frame, so the picture keeps its place as the box changes. There is no fixed grid; the parity check samples fixed grids of its own.
- [gpu.surface-value] **A surface is a value of the view's render**, as a path is (`[path.value]`): `Node` is the one value besides a builder that may hold a function (MODULES.md `[value.holds-functions]`), and only in its `surface` case. A view returns it, and a `let`, a `var` or a list of children may hold it; the state, a port (an input or an output) and a top-level `let` may not, and `==` on a `Node` is refused (`[settle.builder-equality]`; A036, for any Node, because a function never equals itself and the type does not say which hold one). The checker holds all four: a state field or a top-level `let` that holds a Node is A083, a port is A072, `==` is A036.
- [gpu.surface-redraw] **What redraws it.** A new build makes its shader once. A changed capture (a param a slider moves, a state field the view read into a `let`) is a new uniform (MODULES.md `[gpu.uniforms]`), and redraws the picture with the same shader.
- [gpu.surface-not] **What it is not.** Not an author's canvas: the `canvas` tag stays refused (`[node.tags]`), and no JavaScript draws on it (`[ui.unlowered]`). Not an image: it reads no picture (the `image` node is reserved, `[node.reserved]`), keeps nothing from one frame to the next and draws in one pass, so accumulation and feedback wait. Not a fallback: a shader the check refuses (MODULES.md `[gpu.where]`) is a finding of `wb check`, and the surface draws nothing until it is fixed.

## Targets: key paths

```
p.<field>                          // a once field's value: Path<T>
p.<list field>[<i>].<field>        // a field of one call's record
p.<map field>[<name>].<field>      // the call that declared <name>
p.<field>.value                    // a param the Program holds: Path<f64> or Path<int>
```

- **[path.target]** **A target is a key path, `Path< <T> >`**: where an edit writes, the one spelling for a Grip's target, a bound input's, a click's `set`, a Control's `to` and a diagnostic's site (native design 2.7). It is written as the read it names, in a place typed `Path< <T> >`, and is a path there, not a read: `<T>` is the type the read would give, ranges included.
- **[path.roots]** **A path starts at the view's Program, `p`,** and goes down by `.<field>`, `[<i>]` on a list field (an `int`, computed or not) and `[<name>]` on a map field, through nested builders and record items, as `[settle.site-paths]` goes; it may end at a field of a record item. It stops at a union item, a tuple and a lambda. Anything else in a path place (arithmetic, a call, a local that is not `p`) is refused.
- **[path.param]** **A param is a target through its `.value`**: `p.<field>.value` for a `Param< <T> >` field. Its writes set the host's value (logged as a param input, `[param.id]`) while a person drags, and write the `param(<value>, …)` literal back when they let go. There is no second target type: `Target<T>` of the plan is `Path<T>`.
- **[path.each]** **A target for each item is the path with the item's index**: a view that draws one handle per surface writes `p.<list field>[<i>].<field>` inside its `for (<i>, <item>) in p.<list field>.indexed()` loop. Paths built from computed indices and declared names are values like any other: held in a `let`, passed to a function typed `Path<f64>`, kept nowhere else (`[path.value]`).
- **[path.value]** **A path is a value of the view's render**: it compares with `==`, prints as its address (`<program>.<field>[<i>].<field>`, the address the page's write-back reads) and may go in a list, but not into the state, a port or a top-level `let`: it names a place in one built Program.
- **[path.literal]** **A target is written back only where its argument is a literal at one call**: a path whose argument is computed (a name, a constant, arithmetic) or whose call a loop or helper reaches several times cannot be written, and its gestures are drawn disabled (H011). The paths leaf owns write-back (H012 for a text that changed under it). `.<field>(<literal>)` in the Program can be written back; `.<field>(<name>)` cannot. **A record item's field its step left out** (it takes its default) is written by inserting `<field>: <literal>` after the step's last argument (`.<step>(<label>: <value>)` becomes `.<step>(<label>: <value>, <field>: <literal>)`; an empty call takes `<field>: <literal>` alone), held to the place's type and range as a written literal is; the next write edits that literal, and undo takes the argument out (ruled 2026-12-07, main thread). Every writer does this: `set`, `bind`, a Control's `to:`, a Grip. Nothing writes the argument away again: a value equal to the default is written as a literal. A once field with no step in the chain (`<field>: <T> = <default>` on the builder) has no call to write into, and stays H011.

## Gestures

- **[gesture.typed]** **A gesture is a typed value on its element, read by the render check without running anything**: what an element can send, to what, and of which type, is in its `on`, `drag` and `over` attributes. There are three view events (kit/view had four): **a Control's record** (`send`, `play`, `drag`), **a target's value** (`set`, `bind`) and **a Grip's drag** (`grip`). `.(on: <gesture>, drag: drag(<input>, <record>), over: over(<value>))`.
- **[gesture.one]** **An element has at most one `on:`**, one of these, so it cannot be both a handle and a click. A `drag:` may join an `on: send(…)` on one element: a press and release in place is the click, and a move past 3 px is the drag.

  | `on:` | On | A person | Sends |
  |---|---|---|---|
  | `grip(.<kind>(<target>, …))` | any element (its handle) | drags it | the target's value, worked from the pointer (`[grip.kinds]`) |
  | `send(<input>, <record>)` | any element but an `.input`, `.select` or `.textarea` (a `.button` may: a click is all it does) | clicks it | the record, to the Control `<input>` |
  | `set(<target>, <value>)` | any element but a text, number or range input (on a radio or checkbox, its `change`; on an `option`, its select's `change`) | clicks or picks it | the value, to the target |
  | `bind(<target>)` | a native control | moves or types into it | each value it is left at, to the target |
  | `play(<input>, <value>)` | a native control | moves or types into it | a record holding each value, to the Control `<input>` |

- **[gesture.send]** **`send(<input>, <record>)` sends a Control its record on a click**: `<record>` is of `<input>`'s record type (`Control< <R> >`), checked where it is written, so a ranged field's literal out of range is refused there and a computed one needs `.clamped()` or a conversion (`[range.into]`), **even when you know it is in range** (a tree node's number, a loop's index): the checker does not follow a value's range through a loop or a field. Write `.clamped()` where the nearest in-range value is right, and the conversion where a value out of range is a bug (it traps, W001, and the view is shown by its text). A click sends what the element said at the press, once, and nothing if the press began elsewhere (kit/view's `press.js`). **Senders nest**: a click goes to the sender nearest it (a node's own `send` inside its parent's), and the ones around it send nothing; a sender inside a `label` acts alone.
- **[gesture.set]** **`set(<target>, <value>)` writes a value to a target on a click**, as one edit: `<value>` is the target's type `<T>`, ranges included, and is written as that type's literal (a number, a bool, a text, an enum member, a vector or points), as `bind`'s is. Lens Bench's glass dropdown is one `.option` with `set(p.surface[<i>].glass, <name>)` for each glass of its catalog (`[gesture.options]`).
- **[gesture.bind]** **`bind(<target>)` binds a native control to a target**: the control shows the target's value now (the kit sets it as a property; the author writes no `value`), previews each value as it moves and writes the last one back on `change`. The control's kind must hold the target's type: a `range` or `number` input a number, a `checkbox` a `bool`, a `.select` an enum or an `int in` range, a `text` input or `.textarea` a `String`, a `color` input a `vec3`. **What it leaves is written as the target's own literal**: a number as a number, a checkbox's bool, a text input's text as the `String`'s text literal, a select's member as `.<member>`; a place whose argument is not a literal of that type at one call is refused (H011, H012) and the view is drawn again as it was. Typing writes nothing until the change.
- **[gesture.play]** **`play(<input>, <value>)` binds a native control to a one-value Control** (`number`, `toggle`, `choice`, `text`, `color`): it shows `<value>`, which the view reads from the state, and each value a person leaves it at is sent as a record, a preview while it moves and a commit at `change`. `<value>` is of the type of the record's `value` field: what `step` kept of the Control's last record, or what the run began with before any (a source the Program holds, `[render.decides-nothing]`). The control a person is in keeps what they typed until they leave it. A `.textarea`'s children are not its value: give it none. `el(.textarea, .(on: play(<input>, st.<field>)), [])`.
- **[gesture.range]** **A bound control takes its range from its target** (or its Control's record): a `range` or `number` input bound to a `f64 in <lo>...<hi>` gets `min` and `max` from the type and `step` 1 for an `int` target, the Control's `step` for a Control, else any number; nothing is copied by hand. A literal `min:`, `max:` or `step:` on it narrows the range and must sit inside the target's (W009 when the render check sees one outside). A number target with no range takes `min:` and `max:` from the element, required (W009 without them). A text target takes `maxLength:` or the text Control's `max`.
- **[gesture.options]** **A choice Control's `label: <fn>` names its options** (`fn <name>(<member>: <Enum>) -> String`): the field is `label: ((T) -> String)? = none` in the view package, `T` the enum the choice plays (its input's `value`, or its `to:` target), so a function of another enum or one that returns no `String` is the ordinary mismatch, A007: the generated form shows that function's text for each member, in radios and in the menu alike, and the value played and written stays the member's name. A member the function leaves out (it traps) keeps its readable form; a choice with no `label:` shows the readable form below. A view's own `.select` bound or played to the choice does not read `label:` yet. **A choice's options come from its type**: a `.select` bound to an enum target or played by a `choice` Control lists the enum's members, each shown as a readable form of its name (words split where a capital starts and at `_`, the first capitalized, the rest lower case: `microFourThirds` is "Micro four thirds", `fdc` "Fdc"; a taste call of leaf cpyrDm, 2026-12-07, for Ben to overrule; the value it plays and writes stays the name), and one bound to an `int in <lo>...<hi>` lists the numbers. Radios are one `el(.input, .(kind: .radio, checked: <bool>, on: set(<target>, .<member>)), [])` per option, `checked:` from the target's value now. **A dropdown of options the type does not hold** (names from a catalog, a list the run computed, a label that is not the value) is a `.select` that lists its own, spelled as radios are: one `.option` per choice, its `on:` a `set` of the target, `checked:` the one in force, and no `on:` on the select: `el(.select, .(), [el(.option, .(checked: <bool>, on: set(<target>, <value>)), [text(<label>)]), …])`. A pick is that option's `set`, one edit, and its text may say more than the value it writes (Lens Bench's glass names its nd and vd). An `.option` outside a `.select`, an `.option` whose `on:` is not a `set`, and a `.select` with `on:` that holds `.option`s are the render check's (W007); with no option `checked:` the browser shows the first. Why this spelling: [the design note](../../project/2026-12-07-view-select-design.md).
- **[gesture.delivered]** **Every record sent is delivered, equal to the last or not**, and a preview reaches the Control's Event input as a commit does; only a Control's `to` write-back waits for the commit. Two clicks on `send(<input>, <record>)` with one record send it twice.
- **[gesture.release]** **A drag cancels only when it is released off the page** (ruled 2026-12-07, Ben): a Grip's drag, a record drag, a bound range input's move and a panel's slider. "Off the page" is outside the page's viewport, the document's visible area (the artifact's frame when embedded), which the page reports with the release; outside the view is not off the page, because a drag needs to reach past its view (a Grip's handle follows the pointer out of the image). A release anywhere in the viewport commits. Escape where keys arrive and a lost pointer or capture cancel too. A cancel sends the input's value from before the press again as a preview, and nothing is written. A page that reports no viewport commits. So `.(kind: .range, on: bind(<target>))` let go off the page sends its first value as a preview.

## Grips

- **[grip.handle]** **A Grip is the gesture on its handle**: `on: grip(<move>)` on any element of a framed view, usually lifted with `at:` to its point. There is no Grip declaration: the handle says the kind, the target and the kind's geometry, and one handle per item is one element per item in the view's loop (`[path.each]`). A Grip in a view with no frame is W007 (its pointer has no frame point).
- **[grip.kinds]** **Four kinds**, each worked from the target's value at the press, `v0`, and the pointer's travel `p0` to `p` in frame units:

  | `Move` | Its target | The value a drag gives |
  |---|---|---|
  | `.translate(x: <target>, y: <target>)` | two `f64` targets | `v0.x + (p.x - p0.x)` and `v0.y + (p.y - p0.y)`, each held to its own range |
  | `.length(to: <target>, axis: vec2(<ax>, <ay>))` | an `f64` target | `v0 + ((p - p0) · axis) / (axis · axis)`: `axis` is the frame vector one unit of the value moves the handle |
  | `.rotate(to: <target>, center: vec2(<cx>, <cy>), unit: .<angle>)` | an `f64` target | `v0 +` the signed angle at `center` from `p0` to `p`, in `.deg` (the default) or `.rad`; positive turns +x toward +y (`atan2` from bench-math) |
  | `.scale(to: <target>, center: vec2(<cx>, <cy>))` | an `f64` target | `v0 *` the distance from `center` to `p` over the distance to `p0`; `v0` when `p0` is at `center` |

  **Each kind is linear in the pointer's travel, wherever the handle is drawn**: the handle's place is the view's choice, and the value comes from the travel alone. So place a handle where its travel maps to its value one to one. A radius is the hard case: the exact place is the surface's center of curvature (the vertex plus the radius along the axis, `.length` with the axis's direction), which is off the drawing for a long radius; a handle on the surface with `axis` along the optical axis is a linear stand-in whose feel is not the curve's. No kind follows a curve today ([the findings](../../project/2026-12-06-stage3-view-dogfood-findings.md), "A radius handle").
- **[grip.clamp]** **Then the value is held to the target's range and rounded**: to a whole number for an `int in` target, else to the move's `step:` (Alt held suspends it), else to the 15 significant digits a double holds. A Grip has no range of its own. `.length(to: <target>, axis: <axis>, step: <step>)` rounds to `<step>`.
- **[grip.drag]** **A drag previews, commits once and can be cancelled.** It previews at the press and at each move, at most once a frame, by a rebuild with the literal replaced (wb-run's Rebuilds); the release writes the literal into the text as one edit, one undo step; a cancel (a release off the page, `[gesture.release]`; Escape where keys arrive; a lost pointer) puts the value it began on back through the log and writes nothing. The kit drops a held drag, logging nothing, when the record in force changes under it (a new text, another rebuild) and on a scrub. All of it from one attribute: `on: grip(.<kind>(…))`.
- **[grip.disabled]** **A Grip whose target cannot be written is drawn disabled** and sends nothing (H011, `[path.literal]`): the kit marks its handle, which the paper's style dims. A view need not know. `.<field>(<name>)` in the Program disables `grip(.<kind>(to: p.<field>, …))`.

- **[grip.cue]** **The page shows which way a Grip moves and when it is held, and a view need not know.** The kit marks each handle `wb-grip` with `horizontal`, `vertical` or `free` from its move: a `length` by its `axis` (a rotated one is the nearer of x and y, a tie going to x; a zero axis is free), `translate`, `rotate` and `scale` free. The page's stylesheet gives the cursor (`ew-resize`, `ns-resize`, `move`), and from the press to the release, cancel or lost capture sets `wb-grip-held` on the handle, drawn as a ring. A view that wants another look styles those attributes itself.

## Controls

```
pub ui <B> {
  /// <label>
  control <input> = .<kind>(<key>: <value>, …)
  /// <label>
  control <name> = .<kind>(to: (p) => p.<field>.value, <key>: <value>, …)
}
```

- **[control.decl]** **A Control is a declared input a person plays: on screen, by keys, MIDI or a gamepad.** `control <input> = .<kind>(…)` plays the Event input `<input>` of `step` (`[port.events]`); one with `to:` plays a target instead, and its name is its own. Each entry also takes `perFrame: <n>` (how many records a frame keeps) and `latency: .direct`. A name that is neither an Event input nor given a `to:` is refused, with the nearest input.
- **[control.record]** **A Control's record, range and first value are its Event input's record type**: a `number` Control over `record <Rec> { value: f64 in <lo>...<hi> = <first> }` is a slider from `<lo>` to `<hi>` starting at `<first>`. The kind adds only how a person plays it. A Control with `to:` takes them from the target's type (`[gesture.range]`) and the Program's literal.
- **[control.kinds]** **The kinds are a closed list**, each with the record it plays: its input's, or for a Control with `to:` the target's `Value<T>` (`[control.to]`). One rule judges both, A086, and for a target its message names the kind that would fit (a `.number` over a `String` target: use `.text`). An input's number must be ranged (the range is the slider's); a target's need not be (its range, if any, is the target's):

  | `.<kind>(…)` | The input's record | Its keys |
  |---|---|---|
  | `.buttons(…)` | `bool` fields, one per button, true while held | `keys: [[.<key>, …], …]` and `gamepad: [<index>, …]`, one entry per field in the record's order |
  | `.toggle(…)` | `{ value: bool }` | `keys: [.<key>, …]` |
  | `.number(…)` | `{ value: f64 in <lo>...<hi> }` or `{ value: int in <lo>...<hi> }` (an integer knob or slider: its `step` is a whole number, 1 when left out, and every record it sends is whole; Ben, 2026-12-06) | `step`, `unit: "<text>"` (what the number measures, shown after its value field), `curve: .linear \| .log`, `look: .slider \| .knob \| .field`, `keys: .(down: […], up: […])`, `axis: <index>`, `midi: .(cc: <n>)` |
  | `.vector` | `{ value: vec2 }` or `vec3`, which takes no range (a `.number` must be ranged; a `.vector` is not) | none |
  | `.color` | `{ value: vec3 }`, each 0 to 1 | none |
  | `.choice(…)` | `{ value: <Enum> }`, its options the members | `look: .auto \| .menu \| .tabs \| .radio` (`.auto`, the default: a menu past three members, else radios), `label: <fn>` (a `fn <name>(<member>: <Enum>) -> String` of the choice's own enum: the text each option shows; with none, or for a member whose call traps, the member read as words; the trap is a finding, WB008 on a workbench page, W001 in the render check, and the Control stays), `keys: .(prev: […], next: […])` |
  | `.text(…)` | `{ value: String }` | `max: <characters>` (256), `lines: <n>` (1) |
  | `.pick` | `{ value: <Name> }` of a `name <Name> from <file>` kind | none |
  | `.points(…)` | `{ value: [vec2 max <n>] }`; as a `to:` it needs a target whose type has a `max`: a record's `[vec2 max <n>]` field (`p.curve.pts`), since a builder's own list field drops its `max` and is refused, A086 | `look: .curve \| .list` |
  | `.triggers(…)` | `{ index: int, on: bool, velocity: f64 in 0...1 }` (a range inside 0...1 will do; none, or a wider one, is refused, A086) | `count`, `first`, `keys: [.<key>, …]` (at most one per trigger, the first triggers'; more than `count` is A086), `midi: .(channel: <n>)` |
  | `.record` | the input's own record, of any shape: what a view's click (`send`, `[gesture.send]`) or drag (`[drag.record]`) sends; a choice made in a view (a row, a node) is one. The generated `controls` view does not draw it | none |

- **[control.to]** **`to: (p) => <key path>` names the place a Control's value is written**: a lambda of one parameter, the block's builder `<B>`, whose body is a key path (`[path.roots]`: `p.<field>`, `p.<list>[<i>].<field>`, `p.<map>[<name>].<field>`, `p.<param>.value`) and nothing else. The view package declares it in Bench, `to: ((B) -> Path<T>)? = none` on each kind with a `value` (`.number`, `.toggle`, `.vector`, `.color`, `.choice`, `.text`, `.pick`, `.points`): the Control entry fixes `B` to the block's builder, so `p` needs no type, and the path fixes `T` to the type it reads as, its range included (MODULES.md `[case.type-var]`). `.buttons`, `.triggers` and `.record` have no single value, so `to:` is no field of them (the usual refusal of a label the case lacks). A Control with `to:` plays no Event input, so its name is its own and is not looked up among `step`'s inputs (`[control.decl]`); it is a `Control<Value<T>>`, the view package's `record Value<T> { value: T }`, so `send(<it>, .(value: <v>))` and `play(<it>, <v>)` hold `<v>` to the target's type as any Control's record is held (an `int` literal goes to an `f64` target; a fraction to an `int` one is refused, as is a value outside the target's range). **The target decides what the Control plays**, with nothing declared: a `.number` on an `int` target steps in whole numbers, on an `f64` one by its `step` (`step: 1` on an `f64` target is a whole-number slider of a float parameter); its range, whole-number rule and first value are the target's (`[control.record]`). Refused, each by the ordinary rule: a lambda of two parameters (A011), a block body or a value that is no lambda (A007); a body that is no key path (arithmetic, a call, a constant, a whole param) is A082, as any `Path<T>` place is; a target whose type the kind does not play (a `.number` over a `String`, a `.choice` over a number) is `[control.kinds]`'s A086, naming the kind that would fit. (A087 and A088, the special cases this replaced, are retired.) A built Control holds the target's address, `<program>.<field>…`, where a drag's value is written ([gesture.*], [grip.drag]): bench-eval reads it over the first Program of the block's builder, or over the one `Program::control_decl_for` names. **A Control writes a literal of its target's own type**: a number rounded to its step, a bool, a text, an enum member, a `vec2`/`vec3` or color, a name, a list of points (`[path.literal]` spells each; a literal of another form, as a computed value, is H011). A part's own Controls with `to:` on the workbench page preview and commit the same way, over the part's own Program (`<part>.<field>…`), as one edit of the workbench file; a literal that lives in a package file is not written (H012, as a Grip's is not).

- **[control.keys]** **A key is a `Key` member**, the `KeyboardEvent.code` in Bench's spelling (`.keyA`, `.digit1`, `.arrowUp`, `.space`). The keys a package gives are the page's only keys. A key bound by two Controls is a warning (S121's meaning). `keys: [.<key>, …]`.
- **[control.devices]** **MIDI and a gamepad are pure functions of the declaration** (kit/page's `devices.js`): a CC scaled by the Control's curve and held inside its range; notes from `first` with velocity over 127; a gamepad's axis or buttons by index. The page forwards raw bytes and pad state. `midi: .(cc: <n>)`, `axis: <index>`. **A `.triggers` record's `index` is `first` plus the trigger's place**: `first` (0 when left out) up to `first + count - 1`, the same whether a key, the screen or MIDI plays it, so with MIDI `index` is the note's number (`first: <n>` makes note `<n>` the first trigger, and a note outside `first ... first + count - 1` sends nothing). `velocity` is 1 from a key or the screen, and from MIDI the note's velocity over 127; a note on with velocity 0 is a note off. **`midi: .(channel: <n>)` takes `<n>` from 1 to 16**, as a MIDI player numbers channels (an `int in 1...16`: 0 is refused, A009); with no `channel` every channel plays the Control.
- **[control.refused]** **A record is checked, never clamped**: one whose value is outside its type's range, or a text past its `max`, is refused with N012 and nothing is logged. Types rule most of these out where a record is written (`[gesture.send]`); what is left is judged by type and range, with no build, by the render check (W009) and again when sent. Write `<x>.clamped()` for a computed `<x>`: `send(<input>, <Rec>(<field>: <x>.clamped()))`.
- **[control.generated]** **The generated `controls` view draws every Control the page plays** (not a `record` one), from its declaration, as nodes the kit makes: no package writes it. **A Control's last value outlives a rebuild of the text** on a workbench page: a rebuild derives a demand part's state again from `init`, so the page plays each `last` input's last record into the rebuilt run, once for each text put in force, and the form shows what the run holds. **The form is one grid of rows, each a label, its control and its value column**, so labels line up and every slider is as wide as the control column. **A number shows its value in an editable `<input type=number>` beside its slider** (the same range and step; a typed value commits on `change`, the route a slider's release takes), in a column of fixed width. **A row's label is the Control's `///` title** (its first doc line, else its name read as words) and its description is the row's tooltip. **A choice with no `look:` is a `<select>` past three members and radios up to three**; `.tabs`, `.radio` and `.menu` are the author's own say and are kept. **A button is a normal button named by the Control's title** (a Control of several buttons names each by its field, read as words). On a workbench page the file's own `param(…)` lets are rows of the same grid in the `.controls` pane, titled by the first line of their `///` doc (else their name read as words) with the rest as the tooltip. **A unit is declared, not written in a title:** `.number(unit: "mm")` on a Control and `param(<value>, in: <lo>...<hi>, unit: "mm")` on a param (`[param.unit]`) show it as a muted span after the value field, in a slot every row keeps so the value column stays one width. **A choice drawn as radios is one group** (one `name` for its radios, one group for each keyed instance), so a browser keeps one checked. A workbench file places it as any generated view: `.row(items: [(<share>, .controls), (<share>, <cell>)])` (`[wb.page]`).

## The drag

```
el(.<tag>, .(drag: drag(<input>, <record>), from: vec2(<x>, <y>)), [ … ])
el(.<tag>, .(over: over(<value>)), [ … ])
```

- **[drag.record]** **A drag sends a `record` Control** (`[control.kinds]`): `drag: drag(<input>, <record>)` on an element that is no native control. `<record>` is the input's record type, checked where written. The kit fills two kinds of field by type, never by name: **the field of type `DragPhase`** gets `.preview` at each change of the record (at most once a frame), `.commit` at the release, `.outside` on leaving every target and `.cancel` after a preview that will have no commit; **the field of type `point2 @ <F>`** (the view's frame, `[frame.tag]` on the input's record) gets the pointer's frame point (`[drag.point]`). With no `DragPhase` field it sends one record, at the release.
- **[drag.over]** **`over: over(<value>)` makes an element a target**: while the pointer is over it, the drag's record holds `<value>` in its one field of `<value>`'s type, which is optional (`<T>?`, `none` over no target). A target fits a drag when the drag's record has such a field; one that does not fit is looked past to the one around it or beneath. A drag whose record has such a field needs a target: released over none, it cancels; one in a view where no element's `over` gives that type can never send (W012).
- **[drag.point]** **The point starts at `from:`**, else the element's `at:`, else the pointer, and moves with the pointer's travel, held inside the frame. `from:` draws nothing, so a shape drawn in frame units can be its own handle. `.(drag: drag(<input>, <record>), from: vec2(<x>, <y>))`.
- **[drag.skip]** **The dragged thing is skipped, not what is around it**: the search starts from what is painted under the pointer (the browser's `elementsFromPoint`, a browser fact the thin layer forwards); an SVG `.g` is found only where something in it is painted, so draw a target as a shape behind. A drag begins after 3 px, and no click follows it. The kit drops a held drag on a scrub or a new text and sends its `cancel`. `el(.rect, .(over: over(<value>), fill: .rgb(r: 0, g: 0, b: 0, a: 0)), [])` behind a group's shapes.

## Panels: boxes the kit solves

```
pub ui <B> {
  fn <panel>(st: <State>, p: <B>, v: View) -> Box {
    return col(.(gap: <n>, pad: <n>), [
      heading(<title>, <note>),
      table([(<column>, .px(n: <n>)), (<column>, .fill(weight: <w>))], <items>.map((<item>) => gridRow(.(on: send(<input>, <record>)), [<cell>, <cell>])), <when empty>),
      slider(.(on: bind(<target>))),
    ])
  }
}
```

- **[panel.box]** **A panel returns a `Box`**, a tree the kit solves with no browser, so `wb preview` can say what overflows, is clipped or squeezed, with a fix for each (Ben, 2026-12-06, fork A1: `Node` for markup the browser lays out, `Box` for panels the kit solves). Use a panel for tables, lists, readouts, buttons and sliders that must fit; draw pictures as views. The boxes: `row(<props>, [<box>…])`, `col(<props>, [<box>…])`, `grid(<props>, [<size>…], <header row or none>, [<gridRow>…])`, `tabs(<props>, [(<label>, <box>)…])`, `label(<string>, <props>)`, `button(<string>, <props>)`, `slider(<props>)`, `meter(<value>, <min>, <max>, <props>)`, `space(<props>)`. A grid's header and rows are its own arguments, so a row outside a grid and a header after a row cannot be written.
- **[panel.grid-row]** **A grid's body row is `gridRow(<props>, [<cell>…])`**, one cell per column, with props for the whole row: `on` makes the row one click (a row a person chooses), `background` and `line` paint it (the row chosen now), `key` keeps it. `table`'s rows are gridRows too. `gridRow(.(on: send(<input>, <record>), background: if <chosen> { .shade } else { .paper }), [<cell>, …])`.
- **[panel.props]** **Props are one record, `Props`**, written `.(<prop>: <value>, …)` as attributes are. Colors are `Ink` members only (a color literal cannot be written, G004's meaning). **A prop on a box that does not take it is a finding (G002)**, by kit/panel's table:

  | Box | Takes, beside `width`, `height`, `key` and `on` |
  |---|---|
  | `row`, `col` | `gap`, `pad`, `justify`, `align`, `background`, `line`, `scroll` |
  | `grid` | `gap`, `pad` (it does not scroll: put it in a `col` that does, as `table` does) |
  | `gridRow` | `background`, `line` (and `key`, `on`; no `width` or `height`) |
  | `label` | `color`, `bold`, `wrap`, `maxLines`, `textAlign` |
  | `button` | `tone`, `disabled` (no `bold`) |
  | `slider` | `disabled` |
  | `meter` | `tone` |
  | `tabs`, `space` | nothing more |

  Every box takes `on`: a `label` with `on: send(…)` is a click as a `button` is. To mark one cell, give its `label` a `color` or `bold`; to mark a row, its `gridRow` a `background`.
- **[panel.sizes]** **A size is `.px(n: <n>)`, `.fit` or `.fill(weight: <w>)`**: constructed cases, so `n:` keeps its label (`[settle.construct]`; `[arg.one-field]` is for builder steps). kit/panel's defaults and its scroll gutter of 8 px hold. A box with `scroll: true` needs a height (`.px` or `.fill`; G005 otherwise).
- **[panel.sends]** **A panel's sends are gestures, as a view's are**: a box's `on: send(<input>, <record>)` or `set(<target>, <value>)`, a slider's `on: bind(<target>)` or `play(<input>, <value>)`, its range the target's (`[gesture.range]`). A press is a click (`[gesture.send]`), and goes to the box nearest it that has an `on`.
- **[panel.pieces]** **The pieces are Bench functions of the package**: `heading(<title>, <note>)`, `badge(<word>, .<tone>)`, `field(<name>, <box>)`, `empty(<message>)`, `table(<columns>, [<gridRow>…], <when empty>)` (a scrolling `col` around a `grid`, its header the columns' names).
- **[panel.page]** **The page draws a panel as solved**, with text widths the browser measured (one batched request per frame; the CLI uses the monospace bound), every box at the solver's place, a header row that sticks, tabs whose choice is the page's own and is not logged, and a slider as a native range input (kit/view's "The panel on the page"). A panel follows the page's theme. `label(<string>, .(maxLines: <n>))` is drawn one element per line.

## Actions (draft)

```
use "view" { Gives, Step, Edit, edit, send, … }    // Edit, the type of `[<Edit>]`, is a type of the `view` package like Gives

pub ui <B> {
  /// <label>
  action <action>(st: <State>, p: <B>) -> Gives {
    return .text(name: "<file>.<ext>", type: "<media type>", text: <helper>(st, p))
  }
  /// <label>
  action <action2>(st: <State>, p: <B>, w: inout <Work>) -> Step {
    <one slice of the work, kept in w>
    if <more to do> { return .more(progress: <fraction>.clamped()) }
    return .finished(gives: .edits(changes: [edit(p.<list field>[<i>].<field>, <value>), …]))
  }
}
```

**Built (leaf `XbeuRt`, 2026-12-07), after the dogfood `vPgkcr`.** The checker parses and checks an `action` entry, its body included (A084 no longer drops it), and `Gives`, `Step`, `Edit` and `edit` are in the `view` package. Not built yet: the `.bytes` case of `Gives` (Bench has no byte string type); the page runs one-call actions and an action's edits and file, and a sliced action keeps its work record only when the runtime returns an `inout` argument. **A workbench file's parts offer their actions too (leaf `ENDVUf`, 2026-12-07)**: the Run pane lists each part's package actions, called on the part's state and Program (the part's `let` in the workbench file), with edits written into the workbench text as one commit; the button label is the doc line alone (no `<package>: ` prefix yet). It replaces kit/page's JavaScript actions (`runAction`) with Bench: an action is never JavaScript ([AGENTS.md](../../AGENTS.md), "No lasting JavaScript escape hatch").

- **[action.serves]** **An action is a button that makes something from the run as it stands**: a file a person saves, or edits to the Program's text. It serves **Lens Bench** (the prescription exported as CSV and as a Zemax-style `.zmx` text; an optimizer that proposes new radii and writes them as one undoable edit), **the PEG playground** (the parse tree exported as a file) and **the FM synth** (the phrase rendered by the package's own functions into a `.wav`, in slices). The kit names none of their words: the action's name, label, file name and media type are the package's.
- **[action.decl]** **An action is an entry of the `ui` block**: `action <action>(st: <State>, p: <B>) -> Gives { … }`, run in one call, or `action <action>(st: <State>, p: <B>, w: inout <Work>) -> Step { … }`, run in slices (`[action.slices]`). `<State>` is `init`'s return type and `<B>` the block's builder, as for a view (`[ui.view]`); parameter names are free. Its label is the first line of its `///` doc comment (`[ui.label]`). Any other shape is refused: a third parameter that is not `inout`, a `Step` with no work record, a `Gives` with one.
- **[action.receives]** **An action gets the part's state and Program as the run holds them now**: `st` is a copy of the state at the moment the run shows (the live end, or the moment a person scrubbed back to), taken when the button is pressed; `p` is the Program in force at that moment, and `p.<field>.value` reads a param's value at the press. The run goes on while the action works, and the action does not see it move. It is run-time code (`[time.run]`): it may call any function in scope and read the package's `file` constants (a catalog, a table, `[file.constant]`), and `reads` and `site` are refused in it (`[decide.build-only-code]`). It is pure, like a view (`[ui.functions]`): the same `st`, `p` and work give the same result.
- **[action.cannot-read]** **What an action cannot read**: the run's input log, the run's time, a clock, random numbers, the page's view state (a scroll, a tab) and anything of another part. Its only inputs are `st`, `p`, the work record and constants. What it needs from the run is in the state: a choice a person made in a view (the row chosen, the node clicked) reaches it as the field `step` kept of a Control's record (`[render.decides-nothing]`), and a value output is a state field (`[port.out]`). A workbench file has no `ui` block, so it declares no actions; each part offers its package's.
- **[action.gives]** **One call gives one of four results**, the `view` package's union `Gives` (`Step`, of `[action.slices]`, is one too: both are ordinary unions, so a plain `fn` may build, return and `match` them, and an action can be a one-line call of a checked helper):

  | Case | Gives |
  |---|---|
  | `.text(name: <String>, type: <String>, text: <String>)` | a text file, saved as UTF-8 |
  | `.bytes(name: <String>, type: <String>, bytes: <Bytes>)` | a binary file |
  | `.edits(changes: [<Edit>])` | edits to the Program's text (`[action.edits]`) |
  | `.nothing(why: <String>)` | no file and no edit, and `<why>` shown beside the button: nothing to export, or nothing better found |

  `name` is the file's name with its extension, `type` its media type (`"text/csv"`, `"application/octet-stream"`, or the type the format's own documents name). A name with a `/` or `\`, or an empty one, is H013. `type` is saved as given and is not parsed (**built**: the page's download kinds are a closed table, so the page gets the type's class, HTML, zip, text or bytes, and a `text/csv` file is saved as plain text): a text's bytes are UTF-8 whatever it says, so `"text/csv"` needs no `;charset=` (a package that wants one may write it).
- **[action.file]** **A file goes to the person's downloads**: the page saves it through the artifact's `downloads` where it has them, else a link. A file the platform refuses by its extension is offered again as the one entry of a zip named `<name>.zip`, and the line beside the button says so; the platform's refusal decides, and the kit keeps no list of extensions ([the page core design](../../project/2026-12-07-page-core-design.md), question 10). The line says `saved <name>` with its size, or why not.
- **[action.edits]** **Edits are key-path writes, landed as one undo step.** `edit(<target>, <value>)` makes one `Edit`: `<target>` is a `Path< <T> >` from the action's `p` (`[path.target]`, `[path.roots]`: a path starts at the action's Program as it does at a view's) and `<value>` is a `<T>`, ranges included, checked where it is written (a computed value needs `.clamped()` or a conversion, as in `[gesture.send]`). `p.<field>.value` writes a param's `param(<value>, …)` literal (`[path.param]`). An `Edit` is a value of one call, as a path is of one render (`[path.value]`): it may not go into the work record or the state, so a sliced action keeps the values it found in `w` and makes its edits in the call that finishes. **All the edits land together or none does**, as one step of the text's history that one Undo takes back, and the run rebuilds from the new text as after a Grip's release (`[grip.drag]`). Refused, with nothing written and the code beside the button: a target whose argument is not a literal at one call (H011, `[path.literal]`); **a text that moved while the action ran**, a newer history step than the one the action started on, by typing, another edit, an undo or a scrub (H012; an edits action whose text moves is stopped at its next slice, since it could never land); a value that is not finite, or an edited text that does not build (H012); two edits to one place (H013). `.edits(changes: [])` is `.nothing`: the line says no edit was needed. **`changes:` is any expression of type `[Edit]`**: a list literal, a `var` the action pushes into, or a `map` of a list (`<items>.map((<item>) => edit(p.<list field>[<item>.0].<field>, <item>.1))`); and the index in a path is any `int` the action computes (`[path.each]`).
- **[action.slices]** **Long work runs in slices, with progress and Cancel.** An action with `w: inout <Work>` is called again and again: `<Work>` is a record the package declares with a default for every field (A084 when one has none), and the first call gets `<Work>()` (`[lang.state]`'s rule for an empty record). Each call does one slice and returns `.more(progress: <f64 in 0...1>)`, keeping what it has done in `w`, or `.finished(gives: <Gives>)`. Between slices the page shows the progress and a Cancel button, the run takes its instants, and other work waits its turn; Cancel stops calling, and nothing is saved or written. **Each call is held to a budget of its own** (`[decide.budgets]`; built: a slice 1,000,000 steps and cells, a one-call action 4,000,000, `wb_core::actions::{SLICE_BUDGET, GIVES_BUDGET}`): a slice that passes it traps (H013, `steps`). Make a slice small, one iteration of an optimizer or a few hundred rows of an export, because the run worker plays nothing while a slice runs: in an audio run a slice longer than the audio ring's depth is heard as a gap (MODULES.md `[audio.ring]`). An action with no `w` is one call, held to the same budget, so an action whose work grows with its input (a whole tree, a long list) is written in slices even when it would not need Cancel.
- **[action.page]** **The page offers each action of each part as a button** in the Run pane's Actions section, labeled `<package>: <label>`, with `(<part>)` when two parts of one package offer it, and shown only when the workbench has one (built: a `ui` block of actions alone opens with no pane and its Actions section). A button is disabled while its action runs; two actions of different parts may run at once. Opening another workbench cancels every action that runs and clears the lines.
- **[action.failures]** **A failure is shown beside its button, never in the diagnostics list**: a trap, named (H013, `index`, `steps`, …); an edit refused (H011, H012, H013, `[action.edits]`); a save refused or declined (`[action.file]`).

*(Drafted 2026-12-07, leaf `WfhU1n`. Passed over: a progress callback and a cancel flag, as kit/page's `runAction` had, which a pure Bench function cannot call or poll; one call only, which leaves an optimizer no progress and no Cancel short of the watchdog; a `rng: inout Rng` for the action, which no served workbench needs (a package hashes its own seed with integer arithmetic); actions in the `language` block, whose six hooks are fixed (`[lang.hooks]`) and which knows no `Path<T>`.)*

## The custom element, parked

- **[ui.unlowered]** **A view drawn by JavaScript is the one loud exception, and it is parked**: no package may run unlowered code ([AGENTS.md](../../AGENTS.md), "No lasting JavaScript escape hatch"). Were one built, it would be declared as `unlowered view <view>: "<file>.js"` in the `ui` block, and `wb check` would list it, every time, as code that lowers to no backend. Nothing builds it now; [the backlog](../../project/backlog.md) (2026-12-06, "The custom element") says what would un-park it.

## The render check

- **[render.check]** **The render check runs each view and panel and judges what it can send by declared type and range, never by building the workbench per value.** It runs on each part's `init` state and the first instants a seeded run reaches (four display frames), and on every `preview`; results are cached by the hashes of the texts and the state, so a recheck of an unchanged text renders nothing. What the checker owns (names, types, ranges written as literals, the shapes of every gesture) it refuses before anything runs; the render check reports only what needs a rendered tree: a trap (W001), a frame rule broken (W007), an attribute or prop on the wrong tag or box (W007, G002), keys twice (G008), a bound control narrowed outside its target (W009), a drag that can never send (W012), and a panel's solved problems. Whether a value builds (its Program's own `check` passes with it) is asked when it is sent, by a rebuild cached by the text, the target and the value. `wb check <workbench file>` lists each finding under the view's package and file. Each W, G, H and N code, kept, moved to the checker or retired, is in [VIEW-CODES.md](VIEW-CODES.md) (`[views.codes]`).

## What does not check yet

The stand-ins of the first drafts are gone (leaf `decls`): the `ui` block parses and checks, a Control is a typed name, a target is a `Path<T>` and `send`, `play` and `drag` hold their record to the Control's. What the checker still does not hold:

- **A Control with `to:`** (`[control.to]`) is built for a single Program's page: the checker, bench-eval and wb-ui read it and `Live` writes through it, and it is a `Control<Value<T>>` a view's `send` and `play` name. Not built: a part's Control with `to:` whose literal is in a package file (the page writes the workbench file alone). A name that reads a to-Control before its `ui` block is checked (from another declaration of the file) is refused with A007, not accepted (probed 2026-12-07, fix67); declare the Control in the `ui` block the view is in.
- **A `.buttons` Control's keys** are checked only for their count against the record's fields, not each key against the `Key` enum's duplicates (`[control.keys]`, S121's warning).
- **A union-port Control** (`[port.union]`, one input per case) has no record type, so it is not a Control name yet; a plain `[<Rec> max <n>]` input is.
- **A gesture keeps text and values, not types, in its package**: `Gesture.send.record`, `set.value`, `play.shows` and `Drag.record` hold the value the run made, whatever its type (the `view` package alone may print a type parameter, and bench-eval makes that the value itself); wb-ui reads them by the case's field names.
- **A bound input's range** (`[gesture.range]`) is the render check's: the checker holds `min:`, `max:` and `step:` to numbers, not inside the target's range.
- **The `surface` node** ("A GPU surface") is built (leaf `mgp1Vd`): the `Node` union has it, wb-ui draws it and the render check knows its attributes. Not built: its gestures (`on`, `drag`, `over`, `from`, W007). A refused shader is a finding of the live page as well as of `wb check` (leaf `8xWEYJ`). MODULES.md's "GPU functions" lists what its shader's check does not hold.
- **`ui <B>` for a builder of another package** is read as the builder's own `language`, and may sit in the Program file that imports it (`[ui.block]`); a package that wants one block per package keeps it in the language's file.

## Not in this spec

Workbench views (`<part>.view.<view>` cells), stacks with `hits`, page Controls and the extent words `fit` and `stretch` (leaf `4jWnye`); the page's chrome, the dock, the timeline, traces and key routing (leaf `ZmcE7w`); actions are drafted in "Actions (draft)", above, and are not built; a link element and SVG definitions that refer to each other by id (markers, gradients, clip paths), which wait for a user.

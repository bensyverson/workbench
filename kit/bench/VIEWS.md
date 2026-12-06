# Bench views: what a package shows, and what a person does to it

**This is the spec for stage 3's surface**: how a package draws its Programs' runs in Bench, how a person plays them (Controls, Grips, clicks, bound inputs, drags), and what the kit checks of it. It adds to [LANGUAGE.md](LANGUAGE.md), [MODULES.md](MODULES.md) and [WORKBENCH.md](WORKBENCH.md), whose rules all still hold. bench-check, bench-eval and `crates/wb-ui` are to be built to it (leaves `paths`, `decls`, `nodes`, `grips`, `controls`, `panel-page`, `drag`, `check`), and their tests and diagnostics will cite its rules by id. It was written from [the wb-ui plan](../../project/2026-12-06-wb-ui-plan.md) and Ben's two rulings in it (forks A1 and B1); the plan's "Decided in the spec" block says where this file departs from its recommendations, and why. **Nothing here is built yet** except the vocabulary itself: [`packages/view/`](packages/view/) checks today, with the stand-ins listed in [What does not check yet](#what-does-not-check-yet).

**Rule ids** work as in LANGUAGE.md: an area and a name in bold brackets, stable, never reused, and **unique across LANGUAGE.md, MODULES.md, WORKBENCH.md and this file**. Syntax shown as `<name>` is a placeholder (`[guarantee.placeholders]`): take names and numbers from your package and your task, never from a snippet.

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

  preview <sample>(<width>, <height>) -> (<State>, <B>) { … }
}
```

- **[ui.block]** **A package's UI is one `ui <B> { … }` block**, beside its `language <B>` block, `pub` as the language is, at most one per package (`[settle.language-one]`'s rule). `<B>` is the language's root builder. Its entries are views, panels, frame extents, Controls and previews; anything else in it is refused, with the nearest entry word. A package with no `ui` block is shown by its `text` hook (`[wb.page-text]`).
- **[ui.view]** **A view is a function in the block** with the shape `fn <view>(st: <State>, p: <B>, v: View) -> Node`: `<State>` is `init`'s return type, and parameter names are free. It returns web markup the browser lays out (`[node.surface]`). Written `-> Node @ <F>`, the view draws in the frame `<F>` its package declares (`[frame.decl]`, 2-D): its geometry is in `<F>`'s units (`[land.units]`). A view's name is its function's, and a workbench file places it as `<part>.view.<view>` (leaf `4jWnye`).
- **[ui.panel]** **A panel is a function in the block that returns `Box`**, `fn <panel>(st: <State>, p: <B>, v: View) -> Box`: boxes and text the kit lays out itself (`[panel.box]`). A panel has no frame: `-> Box @ <F>` is refused.
- **[ui.label]** **A view's, panel's or Control's label is the first line of its `///` doc comment**; the rest is its note, shown to people (`[port.doc]`'s rule). With no doc comment, the name is the label. `/// <label>` then `/// <note>` on the lines above `fn <view>(…)`.
- **[ui.frame]** **`frame <F>(st: <State>, p: <B>) -> Extent { … }` gives a frame's extent now**: its least and greatest point, in `<F>`'s units (`[land.extent]`, MODULES.md `[frame.extent]`). Every frame a view draws in needs one; a frame entry no view uses is a warning. `<F>` is a frame the package declares, never a unit (a unit has no origin).
- **[ui.functions]** **The block's functions are run-time code** (`[time.run]`): they may call any function in scope, and `reads` and `site` are refused in them (`[decide.build-only-code]`). They are pure: a view has no clock or random number unless the state holds one, so the same arguments give the same nodes. `fn <view>(st: <State>, p: <B>, v: View) -> Node { return <helper>(st, p) }`.
- **[ui.names]** **A Control's name is a name of the package, of the kit type `Control< <R> >`**, written bare where a `Control` goes (`send(<input>, …)`, `play(<input>)`), as a top-level `let`'s is. A name the block does not declare is refused with the nearest (kit/view's W005). Views and panels are named only by the workbench file (`<part>.view.<view>`); no gesture names one. **Grips are not declared**: each is the gesture on its handle (`[grip.handle]`).
- **[ui.preview]** **`preview <sample>(<width>, <height>) -> (<State>, <B>) { … }` is a sample a panel or view is laid out on** with no run: `wb preview` and the render check use it (the Program a chain written in the body, `<B>().<step>(…)`, which may declare no names, `[settle.name-where]`). Its sends are checked by name and type only.

## What a view receives

- **[render.receives]** **A view gets the state, the Program and the kit's `View`**: `(st: <State>, p: <B>, v: View)`. What the Program says is read from `p`, not copied into the state (`[lang.program-not-copied]`); value outputs are `out` fields of the state (`[port.out]`); a param the Program holds is `p.<field>.value`.

  ```
  record View { time: f64, paused: bool, live: bool, extent: Extent? }
  record Extent { min: vec2, max: vec2 }
  ```

  `time` is the run's time in seconds, for display only; `live` is false while a person has scrubbed back; `extent` is the view's frame's extent (`[ui.frame]`), `none` for a view with no frame. There are no reads (JS `reads` retire: compute in a function of your own) and no Grip list (Grips are gestures, `[grip.handle]`).
- **[render.total]** **Make a view total.** A trap in a view (an index out of range) is W001: the view is listed once and its part is shown by its `text` until the next rebuild, and the run goes on. Read an item with `<xs>.get(<i>)` where the list may be short.
- **[render.decides-nothing]** **A view decides nothing.** What is worth testing, replaying or wiring is in the state, an output or the Program; the view maps them to nodes and gestures to sends. A choice a person makes in a view (which row, which node) is a Control's record that `step` keeps (`[gesture.send]`), so it is logged and replayed. `on: send(<input>, <Rec>(<field>: <value>))`, and `step` keeps `<field>`.

## Nodes: web markup

```
el(.<tag>, .(<attr>: <value>, <attr>: <value>), [<child>, <child>])
text(<string>)
```

- **[node.surface]** **A view returns a `Node`**: an element, made with `el(.<tag>, .(<attr>: <value>, …), [<child>, …])`, or text, `text(<string>)`. Both come from the kit's `view` package: `use "view" { Node, View, el, text, … }` (`[ui.package]`). The browser lays a node tree out with its own CSS; the core diffs one render's tree against the last and sends DOM patches by node id ([the migration plan](../../project/2026-12-04-rust-core-migration-plan.md), "The boundary").
- **[node.el]** **`el` takes a tag, a record of attributes and a list of children**, by position. The attributes are one kit record, `Attrs`, written with `.(<attr>: <value>, …)` where every attribute left out is absent; `.()` is none. A child list is any `[Node]` expression: `<items>.map(<fn>)`, a `var` you push to, a literal.
- **[node.text]** **Text is data, never markup**: `text(<string>)` shows the string as it is, `<` and `&` included. Nothing is escaped by hand and no text can make an element. A label inside an SVG drawing is an element, `el(.text, .(at: <point>), [text(<string>)])`.
- **[node.tags]** **The tags are a closed enum, `Tag`**, written `.<tag>` (the table below). A tag that is not a member cannot be written, so a view makes no script, style, link, image, canvas or frame element: what is not in the table is refused by the checker with the nearest member. A tag holds the children its element allows in HTML and SVG; `.foreignObject` holds HTML inside SVG, and `.svg` starts SVG inside HTML.
- **[node.key]** **`key: <string>` gives an element its identity among its siblings**: the diff matches keyed children by key and the rest by place, so an item removed from the middle of a list takes its own element, focus and scroll with it. Give each item of a list that changes a key; two siblings with one key are a finding (the render check, G008's meaning).
- **[node.reserved]** **`image` and `surface` are reserved node cases**: an image of pixels drawn by the browser (a buffer the core fills), and a GPU surface (leaf `4Czla0`). Neither is in the `Node` union yet ([the backlog](../../project/backlog.md), 2026-12-06 "The image node"). Until then `el(.<tag>, …)` and `text(<string>)` are the only nodes.

| `Tag` member | Element | | `Tag` member | Element |
|---|---|---|---|---|
| `svg`, `g`, `rect`, `circle`, `ellipse`, `line`, `polyline`, `polygon`, `path`, `text`, `tspan`, `foreignObject` | SVG's of that name | | `div`, `span`, `p`, `b`, `i`, `em`, `strong`, `code`, `pre`, `small`, `sub`, `sup`, `br`, `hr`, `h1` to `h4`, `section`, `details`, `summary` | HTML's of that name |
| `ul`, `ol`, `li`, `table`, `thead`, `tbody`, `tr`, `th`, `td` | HTML lists and tables | | `label`, `input`, `select`, `textarea`, `button` | HTML's native controls (`[attr.input]`) |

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
  | `viewBox` | `Rect` | `viewBox` | `svg` in a view with no frame | |
  | `style`, `class`, `title` | `String` | same (`title` is a tooltip) | any | |
  | `kind` | `InputKind` | `type` | `input` | |
  | `min`, `max`, `step` | `f64` | same | `input` | the target's (`[gesture.range]`) |
  | `checked`, `disabled`, `open` | `bool` | present or absent | `input`; `input`, `select`, `textarea`, `button`; `details` | |
  | `placeholder`, `maxLength`, `rows`, `cols` | `String`, `int` | `placeholder`, `maxlength`, `rows`, `cols` | `input`, `textarea` | |
  | `colspan`, `rowspan` | `int` | same | `th`, `td` | |
  | `at`, `from` | `vec2` | none: the kit's (`[land.at]`, `[drag.point]`) | any element of a framed view | frame units |
  | `on` | `Gesture` | none: the kit's (`[gesture.one]`) | any | |
  | `drag`, `over` | `Drag`, `Over` | none: the kit's (`[drag.record]`, `[drag.over]`) | any but a native control | |
  | `key` | `String` | none: the kit's (`[node.key]`) | any | |
- **[attr.misplaced]** **An attribute on a tag the table does not give it is a finding of the render check** (W007), found on the rendered nodes, since the tag and the record are separate values. Write each attribute only on the tags its row names. `el(.<tag>, .(<attr its row does not name>: <value>), [])` is W007.
- **[attr.color]** **A color is a `Color`**: `.rgb(r: <r>, g: <g>, b: <b>)` with each channel from 0 to 1 (`a:` 1 when left out), `hex(0x<rrggbb>)`, `.ink(of: .<ink>)` for one of the kit's inks (`paper`, `ink`, `dim`, `hair`, `shade`, `accent`, `good`, `warn`, `bad`: on a view's paper, the light theme's), `.noPaint` (SVG's `none`: nothing painted, and the shape takes no pointer) or `.current` (the text color). A shape that must take the pointer and show nothing is filled `.rgb(r: 0, g: 0, b: 0, a: 0)`.
- **[attr.input]** **A native control is `.input` with a `kind:`, or `.select`, `.textarea` or `.button`**: `el(.input, .(kind: .range, on: bind(<target>)), [])`. The kinds are `text`, `number`, `range`, `checkbox`, `radio` and `color`; one no person changes (`hidden`, `file`, `submit`) cannot be written. A `.select` bound to a target of an enum type, or played by a `choice` Control, gets its options from the type, one per member, its text the member's name (`[gesture.options]`).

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
- **[land.root]** **A framed view returns one `.svg` element with no `viewBox` and no size**: the kit sizes it, and places `extent.min` at the top left and `extent.max` at the bottom right. Another root, a `viewBox` in it, or a size on it is W007. `el(.svg, .(), [<geometry>, <lifted element>, …])`.
- **[land.at]** **`at: vec2(<x>, <y>)` lifts an element out of the geometry** and draws it with its origin at that frame point, in pixels: write it around `0, 0` (`r`, `x`, `y`, `dx`, `dy` are pixels there). Labels and handles go here. A `.text` with no `at` in a framed view is W007 (it would be sized in frame units). A lifted element keeps the gestures of the elements around it (a label inside a handle drags with the handle) and nothing else of theirs (a `class`, a `transform`, an `opacity`). `at` in a view with no frame is W007.
- **[land.extent]** **The extent comes from the frame's `frame <F>` entry** (`[ui.frame]`), computed from the state and the Program each time the view renders, and handed to the view as `v.extent`. While a pointer is held on the view, the kit keeps the extent and the place it had at the press, so a drag that changes the extent does not move the view under the hand; the view is fitted again at the release (kit/page/host's hold).
- **[land.mirror]** **A stack whose edge mirrors the view mirrors the geometry, and flips every `at` element back**, so text reads left to right (leaf `4jWnye` places stacks). There, `el(.text, .(at: vec2(<x>, <y>)), [text(<string>)])` stays upright.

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
- **[path.literal]** **A target is written back only where its argument is a literal at one call**: a path whose argument is computed (a name, a constant, arithmetic) or whose call a loop or helper reaches several times cannot be written, and its gestures are drawn disabled (H011). The paths leaf owns write-back (H012 for a text that changed under it). `.<field>(<literal>)` in the Program can be written back; `.<field>(<name>)` cannot.

## Gestures

- **[gesture.typed]** **A gesture is a typed value on its element, read by the render check without running anything**: what an element can send, to what, and of which type, is in its `on`, `drag` and `over` attributes. There are three view events (kit/view had four): **a Control's record** (`send`, `play`, `drag`), **a target's value** (`set`, `bind`) and **a Grip's drag** (`grip`). `.(on: <gesture>, drag: drag(<input>, <record>), over: over(<value>))`.
- **[gesture.one]** **An element has at most one `on:`**, one of these, so it cannot be both a handle and a click. A `drag:` may join an `on: send(…)` on one element: a press and release in place is the click, and a move past 3 px is the drag.

  | `on:` | On | A person | Sends |
  |---|---|---|---|
  | `grip(.<kind>(<target>, …))` | any element (its handle) | drags it | the target's value, worked from the pointer (`[grip.kinds]`) |
  | `send(<input>, <record>)` | any element but a native control | clicks it | the record, to the Control `<input>` |
  | `set(<target>, <value>)` | any element but a text, number or range input (on a radio or checkbox, its `change`) | clicks it | the value, to the target |
  | `bind(<target>)` | a native control | moves or types into it | each value it is left at, to the target |
  | `play(<input>)` | a native control | moves or types into it | a record holding each value, to the Control `<input>` |

- **[gesture.send]** **`send(<input>, <record>)` sends a Control its record on a click**: `<record>` is of `<input>`'s record type (`Control< <R> >`), checked where it is written, so a ranged field's literal out of range is refused there and a computed one needs `.clamped()` (`[range.into]`). A click sends what the element said at the press, once, and nothing if the press began elsewhere (kit/view's `press.js`); a sender inside a label acts alone.
- **[gesture.set]** **`set(<target>, <value>)` writes a value to a target on a click**, as one edit: `<value>` is the target's type `<T>`, ranges included.
- **[gesture.bind]** **`bind(<target>)` binds a native control to a target**: the control shows the target's value now (the kit sets it as a property; the author writes no `value`), previews each value as it moves and writes the last one back on `change`. The control's kind must hold the target's type: a `range` or `number` input a number, a `checkbox` a `bool`, a `.select` an enum or an `int in` range, a `text` input or `.textarea` a `String`, a `color` input a `vec3`.
- **[gesture.play]** **`play(<input>)` binds a native control to a one-value Control** (`number`, `toggle`, `choice`, `text`, `color`): it shows the Control's last record's `value`, and each value it is left at is sent as a record, a preview while it moves and a commit at `change`.
- **[gesture.range]** **A bound control takes its range from its target** (or its Control's record): a `range` or `number` input bound to a `f64 in <lo>...<hi>` gets `min` and `max` from the type and `step` 1 for an `int` target, the Control's `step` for a Control, else any number; nothing is copied by hand. A literal `min:`, `max:` or `step:` on it narrows the range and must sit inside the target's (W009 when the render check sees one outside). A number target with no range takes `min:` and `max:` from the element, required (W009 without them). A text target takes `maxLength:` or the text Control's `max`.
- **[gesture.options]** **A choice's options come from its type**: a `.select` bound to an enum target or played by a `choice` Control lists the enum's members, and one bound to an `int in <lo>...<hi>` lists the numbers. Radios are one `el(.input, .(kind: .radio, checked: <bool>, on: set(<target>, .<member>)), [])` per option, `checked:` from the target's value now.
- **[gesture.delivered]** **Every record sent is delivered, equal to the last or not**, and a preview reaches the Control's Event input as a commit does; only a Control's `to` write-back waits for the commit (kit/API.md, "Controls"). Two clicks on `send(<input>, <record>)` with one record send it twice.
- **[gesture.release]** **A release outside the view cancels** a Grip's drag, a record drag and a bound range input's move (kit/view's `release.js`): the input's value from before the press is sent again as a preview, and nothing is written. A release within 3 px of the press is never outside. So `.(kind: .range, on: bind(<target>))` let go outside sends its first value as a preview.

## Grips

- **[grip.handle]** **A Grip is the gesture on its handle**: `on: grip(<move>)` on any element of a framed view, usually lifted with `at:` to its point. There is no Grip declaration: the handle says the kind, the target and the kind's geometry, and one handle per item is one element per item in the view's loop (`[path.each]`). A Grip in a view with no frame is W007 (its pointer has no frame point).
- **[grip.kinds]** **Four kinds**, each worked from the target's value at the press, `v0`, and the pointer's travel `p0` to `p` in frame units (kit/API.md, "Targets and Grips"):

  | `Move` | Its target | The value a drag gives |
  |---|---|---|
  | `.translate(x: <target>, y: <target>)` | two `f64` targets | `v0.x + (p.x - p0.x)` and `v0.y + (p.y - p0.y)`, each held to its own range |
  | `.length(to: <target>, axis: vec2(<ax>, <ay>))` | an `f64` target | `v0 + ((p - p0) · axis) / (axis · axis)`: `axis` is the frame vector one unit of the value moves the handle |
  | `.rotate(to: <target>, center: vec2(<cx>, <cy>), unit: .<angle>)` | an `f64` target | `v0 +` the signed angle at `center` from `p0` to `p`, in `.deg` (the default) or `.rad`; positive turns +x toward +y (`atan2` from bench-math) |
  | `.scale(to: <target>, center: vec2(<cx>, <cy>))` | an `f64` target | `v0 *` the distance from `center` to `p` over the distance to `p0`; `v0` when `p0` is at `center` |

- **[grip.clamp]** **Then the value is held to the target's range and rounded**: to a whole number for an `int in` target, else to the move's `step:` (Alt held suspends it), else to the 15 significant digits a double holds. A Grip has no range of its own. `.length(to: <target>, axis: <axis>, step: <step>)` rounds to `<step>`.
- **[grip.drag]** **A drag previews, commits once and can be cancelled.** It previews at the press and at each move, at most once a frame, by a rebuild with the literal replaced (wb-run's Rebuilds); the release writes the literal into the text as one edit, one undo step; a cancel (a release outside the view, Escape where keys arrive, a lost pointer) puts the value it began on back through the log and writes nothing. The kit drops a held drag, logging nothing, when the record in force changes under it (a new text, another rebuild) and on a scrub. All of it from one attribute: `on: grip(.<kind>(…))`.
- **[grip.disabled]** **A Grip whose target cannot be written is drawn disabled** and sends nothing (H011, `[path.literal]`): the kit marks its handle, which the paper's style dims. A view need not know. `.<field>(<name>)` in the Program disables `grip(.<kind>(to: p.<field>, …))`.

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
- **[control.kinds]** **The kinds are a closed list**, each with the record its input must take (kit/API.md's table, typed):

  | `.<kind>(…)` | The input's record | Its keys |
  |---|---|---|
  | `.buttons(…)` | `bool` fields, one per button, true while held | `keys: [[.<key>, …], …]` and `gamepad: [<index>, …]`, one entry per field in the record's order |
  | `.toggle(…)` | `{ value: bool }` | `keys: [.<key>, …]` |
  | `.number(…)` | `{ value: f64 in <lo>...<hi> }` | `step`, `curve: .linear \| .log`, `look: .slider \| .knob \| .field`, `keys: .(down: […], up: […])`, `axis: <index>`, `midi: .(cc: <n>)` |
  | `.vector` | `{ value: vec2 }` or `vec3` | none |
  | `.color` | `{ value: vec3 }`, each 0 to 1 | none |
  | `.choice(…)` | `{ value: <Enum> }`, its options the members | `look: .menu \| .tabs \| .radio`, `keys: .(prev: […], next: […])` |
  | `.text(…)` | `{ value: String }` | `max: <characters>` (256), `lines: <n>` (1) |
  | `.pick` | `{ value: <Name> }` of a `name <Name> from <file>` kind | none |
  | `.points(…)` | `{ value: [vec2 max <n>] }` | `look: .curve \| .list` |
  | `.triggers(…)` | `{ index: int, on: bool, velocity: f64 in 0...1 }` | `count`, `first`, `keys: [.<key>, …]` (one per trigger), `midi: .(channel: <n>)` |
  | `.record` | the input's own record; only a view sends it (`[gesture.send]`, `[drag.record]`) | none |

- **[control.keys]** **A key is a `Key` member**, the `KeyboardEvent.code` in Bench's spelling (`.keyA`, `.digit1`, `.arrowUp`, `.space`). The keys a package gives are the page's only keys. A key bound by two Controls is a warning (S121's meaning). `keys: [.<key>, …]`.
- **[control.devices]** **MIDI and a gamepad are pure functions of the declaration** (kit/page's `devices.js`): a CC scaled by the Control's curve and held inside its range; notes from `first` with velocity over 127; a gamepad's axis or buttons by index. The page forwards raw bytes and pad state. `midi: .(cc: <n>)`, `axis: <index>`.
- **[control.refused]** **A record is checked, never clamped**: one whose value is outside its type's range, or a text past its `max`, is refused with N012 and nothing is logged. Types rule most of these out where a record is written (`[gesture.send]`); what is left is judged by type and range, with no build, by the render check (W009) and again when sent. Write `<x>.clamped()` for a computed `<x>`: `send(<input>, <Rec>(<field>: <x>.clamped()))`.
- **[control.generated]** **The generated `controls` view draws every Control the page plays** (not a `record` one), from its declaration, as nodes the kit makes: no package writes it. A workbench file places it as any generated view: `.row(items: [(<share>, .controls), (<share>, <cell>)])` (`[wb.page]`).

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
      table([(<column>, .px(<n>)), (<column>, .fill(weight: <w>))], <rows>, <when empty>),
      slider(.(on: bind(<target>))),
    ])
  }
}
```

- **[panel.box]** **A panel returns a `Box`**, a tree the kit solves with no browser, so `wb preview` can say what overflows, is clipped or squeezed, with a fix for each (Ben, 2026-12-06, fork A1: `Node` for markup the browser lays out, `Box` for panels the kit solves). Use a panel for tables, lists, readouts, buttons and sliders that must fit; draw pictures as views. The boxes: `row(<props>, [<box>…])`, `col(<props>, [<box>…])`, `grid(<props>, [<size>…], <header row or none>, [[<box>…]…])`, `tabs(<props>, [(<label>, <box>)…])`, `label(<string>, <props>)`, `button(<string>, <props>)`, `slider(<props>)`, `meter(<value>, <min>, <max>, <props>)`, `space(<props>)`. A grid's header and rows are its own arguments, so a row outside a grid and a header after a row cannot be written.
- **[panel.props]** **Props are one record, `Props`**, written `.(<prop>: <value>, …)` as attributes are: `width`, `height`, `key`, `on`, `gap`, `pad`, `justify`, `align`, `background`, `line`, `scroll`, `header`, `color`, `bold`, `wrap`, `maxLines`, `textAlign`, `tone`, `disabled`. Colors are `Ink` members only (a color literal cannot be written, G004's meaning). A prop on a box kind kit/panel's table does not give it is a finding (G002).
- **[panel.sizes]** **A size is `.px(<n>)`, `.fit` or `.fill(weight: <w>)`**, with kit/panel's defaults and its scroll gutter of 8 px. A box with `scroll: true` needs a height (`.px` or `.fill`; G005 otherwise).
- **[panel.sends]** **A panel's sends are gestures, as a view's are**: a button's `on: send(<input>, <record>)` or `set(<target>, <value>)`, a slider's `on: bind(<target>)` or `play(<input>)`, its range the target's (`[gesture.range]`). A press is a click (`[gesture.send]`).
- **[panel.pieces]** **The pieces are Bench functions of the package**: `heading(<title>, <note>)`, `badge(<word>, .<tone>)`, `field(<name>, <box>)`, `empty(<message>)`, `table(<columns>, <rows>, <when empty>)`.
- **[panel.page]** **The page draws a panel as solved**, with text widths the browser measured (one batched request per frame; the CLI uses the monospace bound), every box at the solver's place, a header row that sticks, tabs whose choice is the page's own and is not logged, and a slider as a native range input (kit/view's "The panel on the page"). A panel follows the page's theme. `label(<string>, .(maxLines: <n>))` is drawn one element per line.

## The custom element, parked

- **[ui.unlowered]** **A view drawn by JavaScript is the one loud exception, and it is parked**: no package may run unlowered code ([AGENTS.md](../../AGENTS.md), "No lasting JavaScript escape hatch"). Were one built, it would be declared as `unlowered view <view>: "<file>.js"` in the `ui` block, and `wb check` would list it, every time, as code that lowers to no backend. Nothing builds it now; [the backlog](../../project/backlog.md) (2026-12-06, "The custom element") says what would un-park it.

## The render check

- **[render.check]** **The render check runs each view and panel and judges what it can send by declared type and range, never by building the workbench per value.** It runs on each part's `init` state and the first instants a seeded run reaches (four display frames), and on every `preview`; results are cached by the hashes of the texts and the state, so a recheck of an unchanged text renders nothing. What the checker owns (names, types, ranges written as literals, the shapes of every gesture) it refuses before anything runs; the render check reports only what needs a rendered tree: a trap (W001), a frame rule broken (W007), an attribute or prop on the wrong tag or box (W007, G002), keys twice (G008), a bound control narrowed outside its target (W009), a drag that can never send (W012), and a panel's solved problems. Whether a value builds (its Program's own `check` passes with it) is asked when it is sent, by a rebuild cached by the text, the target and the value. `wb check <workbench file>` lists each finding under the view's package and file.

## Codes

**[views.codes]** Each code of kit/view (W), kit/panel (G) and the page's (H), and what it is in Bench. **Kept** codes keep their number and meaning, narrowed where the note says; **checker** codes become refusals of bench-check (their own A or B codes, citing this file's rule); **retired** numbers are not reused; **4jWnye** codes arrive with workbench views, stacks and page Controls. H codes whose subject is not a view (package tests, actions, tools) are kept for their owners and listed so the table is whole. A finding prints as `<file>:<line>:<col> <code> <message>`, then its tip.

| Code | In Bench | Meaning, and what changed |
|---|---|---|
| W001 | kept | a view or panel trapped on a state (`[render.total]`) |
| W002 | checker | a render's result is no string: a view's return type is `Node` or `Box` (`[ui.view]`) |
| W003 | retired | markup not well formed: there is no markup (`[node.text]`) |
| W004 | retired | an enabled Grip with no handle: a Grip is its handle (`[grip.handle]`) |
| W005 | checker | a gesture naming what the part lacks: a Control is a typed name (`[ui.names]`), a target a checked path (`[path.roots]`), a record a typed value (`[gesture.send]`) |
| W006 | retired | an impure render: a Bench function has no clock or random number (`[ui.functions]`) |
| W007 | kept, narrowed | framed markup that cannot land (`[land.root]`, `[land.at]`), a Grip in a view with no frame, an attribute on a tag that does not take it (`[attr.misplaced]`). Retired: an attribute that cannot be read or written in two letter cases, an HTML name in upper case (attributes are typed fields, tags enum members) |
| W008 | checker | no render export: a view is a `ui` entry whose shape the checker holds (`[ui.view]`) |
| W009 | kept, narrowed | a send the host refuses, judged by type and range with no build: a bound control narrowed outside its target, a number target with no range and no `min`/`max`, a text past its Control's `max` (`[gesture.range]`, `[control.refused]`). What a literal or a type rules out is the checker's |
| W010 | retired | a bound input whose values cannot be listed: such inputs cannot be written (`[attr.input]`) |
| W011 | checker | previews that cannot be read: a `preview` entry is typed (`[ui.preview]`) |
| W012 | kept | a drag that can never send: no `over` in the view gives its target's type (`[drag.over]`) |
| W013 | kept | a warning: a view's drags can send more than 2,000 records, so the check judged a sample (leaf `drag`) |
| G001 | checker | a box's arguments: typed functions (`[panel.box]`) |
| G002 | kept | a prop the box does not take (`[panel.props]`) |
| G003 | kept, narrowed | numbers that disagree (`max` at or under `min`, a meter's value outside them, `maxLines` above 1 without `wrap`); a wrong type is the checker's |
| G004 | checker | a color literal: props take `Ink` only (`[panel.props]`) |
| G005 | kept | `scroll` on a box with no height (`[panel.sizes]`) |
| G006 | checker | a send missing or of no shape: a send is a typed `Gesture` (`[panel.sends]`) |
| G007 | kept, narrowed | a grid row of the wrong length; a child that is no box, a row outside a grid and a header after a row cannot be written (`[panel.box]`) |
| G008 | kept | two children of one box with one key, and now two sibling elements of a view (`[node.key]`) |
| G009 | kept | boxes more than 200 deep |
| H004 | kept | a frame threw: the run's, not a view's |
| H005 | retired | a JavaScript Program file made no Program: a Bench Program is a checked `pub let` |
| H006 to H008 | kept | a package test's expectation, error or failure to run: package tests, not views |
| H011 | kept | a target that cannot be written: a path whose argument is computed or whose call is reached twice; its gestures are disabled (`[path.literal]`, `[grip.disabled]`) |
| H012 | kept | a write-back that cannot apply: the text changed, or the edit does not build (leaf `paths`) |
| H013 | kept | an action threw: actions are not in this spec |
| H014 | kept | a device adapter absent or refused (`[control.devices]`) |
| H015 | changed | kept: a view that trapped on the page, shown by its part's text until the next rebuild. Retired: a module or element that did not load (there are none). 4jWnye: a stack that cannot be placed |
| H016 | retired | a view's read failed: reads retire (`[render.receives]`) |
| H017 | kept | a package example run alone under an unsafe name: examples, not views |
| H018, H019 | kept | a tool's view asking for an action or a reveal the host does not do: tools, not this spec |
| H001 to H003, H009, H010 | retired | already retired in kit/page (the canvas; declared Controls) |
| N012 | kept | a record outside its type's range or a text past its `max`, refused, never clamped (`[control.refused]`) |
| N013 | checker | a Control the view's part lacks (`[ui.names]`) |

## What does not check yet

Until leaves `paths` and `decls` land, `packages/view` stands in for what the checker lacks, so view code can be written, checked and run (`wb bench run`) today:

- **The `ui` block does not parse.** Write each view and panel as a top-level `pub fn <view>(st: <State>, p: <B>, v: View) -> Node`, each frame's extent as a top-level `pub fn` returning `Extent`, and each Control as a top-level `pub let <input> = Control().<kind>(<key>: <value>, …)` (the stand-in `Control` builder; `.label(<string>)` for its label). A view's frame is not declared (`-> Node @ <F>` is not written).
- **`Path<T>` is not a type.** A target is written as the path it will be (`p.<field>[<i>].<field>`) and checks as the value it reads: a computed target is not refused yet, and a target's type is not held to a `set`'s value's range.
- **`Control< <R> >` has no record type.** `send`, `play` and `drag` check their record as any argument is checked and keep only the Control's name; a record of another Control's type is not refused yet.
- **A Control's `to:` cannot be written yet** (a lambda over `<B>` needs the block's types), nor can a `.buttons` Control's keys be checked against its record's fields; `perFrame` and `latency` are the stand-in builder's steps, `.perFrame(<n>)` and `.latency(.direct)`.
- **The kit's half is not built in**: `use "view"` finds `packages/view/` on disk, from any file with a `packages/` folder holding it beside it or above it.

## Not in this spec

Workbench views (`<part>.view.<view>` cells), stacks with `hits`, page Controls and the extent words `fit` and `stretch` (leaf `4jWnye`); the page's chrome, the dock, the timeline, traces and key routing (leaf `ZmcE7w`); actions (an `actions` entry that runs a package function on the Program and gives a file or edits); a link element and SVG definitions that refer to each other by id (markers, gradients, clip paths), which wait for a user.

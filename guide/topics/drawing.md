# Drawing: frames, drag handles, panels and layout

Read `guide/topics/views-and-controls.md` first. The skeleton's `chart` view (a frame, bars, a drag handle per item) and `list` panel (a table whose rows are picked) are checked examples of all of this: read `guide/skeleton/packages/starter/starter.bench`.

## Framed views: your own units

A frame lets a view draw in your units (millimeters, seconds, data values); the kit fits it to the box.

```bench-shape
frame <F>: 2                                  // top level of the package

pub ui <B> {
  frame <F>(st: <State>, p: <B>) -> Extent {
    return Extent(min: vec2(<x0>, <y0>), max: vec2(<x1>, <y1>), y: .up)   // y runs down without y: .up
  }
  fn <view>(st: <State>, p: <B>, v: View) -> Node @ <F> {
    return el(.svg, .(), [
      el(.<shape>, .(<geometry in F's units>, strokeWidth: <pixels>), []),
      el(.text, .(at: vec2(<x>, <y>), dy: <pixels>), [text(<label>)]),
    ])
  }
}
```

- `frame <F>: 2` declares a frame; the number is its axes, not a size: 2 is a plane, the only kind a view draws in; 1 and 3 only type points on a line or in space. The origin and unit belong in its `///` comment.
- **A 3D point on a drawing:** `use space { lookAt, inBasis }`, `let <q> = inBasis(lookAt(<eye>, <target>, <up>), <point> - <eye>)`, and where `<q>.z > 0.0` draw `vec2(<q>.x, <q>.y) * (<lens> / <q>.z)` (`y: .up`).
- **`frame <F>: 2 in <unit>` fits the drawing uniformly** (`use units { <unit> }` first, or a `frame <U>: unit` of your own): one scale for both axes, centered in the box, the spare space empty, so a circle stays round. Write it when both axes measure the same thing (millimeters across a lens, meters across a floor). A frame with no `in` stretches each axis to the box, which is right when the axes differ (seconds against volts). A name after `in` that is no unit is refused with the nearest one.
- A framed view returns **one `.svg` with no size**. Geometry (`x`, `y`, `width`, `points`, `d`) is in frame units; `strokeWidth`, `fontSize`, `dx`, `dy` and a dashed line's `dash: [<on>, <off>]` are pixels (`[land.units]`; the attribute table in `reference/VIEWS.md`).
- **Text and handles are lifted with `at:`**: placed at a frame point, drawn in pixels, upright. A `.text` with no `at:` in a frame is W007 (`[land.at]`).
- Import `Extent` from `"view"`.

## Grips: drag handles that edit the Program

`on: grip(<move>)` on a lifted element. Nothing is declared: one handle per item is one element in the view's loop, its target the item's path, `p.<list>[<i>].<field>` (`[grip.handle]`, `[path.each]`).

    .translate(x: <target>, y: <target>)             each value plus the pointer's travel on its axis
    .length(to: <target>, axis: vec2(<ax>, <ay>))    travel along axis; axis is how far one unit moves the handle
    .rotate(to: <target>, center: vec2(<cx>, <cy>))  the angle turned around center, in degrees
    .scale(to: <target>, center: vec2(<cx>, <cy>))   the value times the change in distance from center

Each move is linear in the pointer's travel: put the handle where travel maps one to one to its value. The value is held to the target's range. A target that is not a literal at one call is drawn disabled (H011). A grip in a view with no frame is W007.

## Panels: boxes that must fit

```bench-shape
fn <panel>(st: <State>, p: <B>, v: View) -> Box {
  return col(.(gap: <n>, pad: <n>), [
    heading(<title>, <note>),
    table([(<column>, .px(n: <n>)), (<column>, .fill(weight: <w>))], <rows>, <text when empty>),
    slider(.(on: bind(<target>))),
  ])
}
```

- Boxes: `row`, `col`, `grid`, `table`, `tabs`, `label`, `button`, `slider`, `meter`, `space`; pieces `heading`, `badge`, `field`, `empty` (`[panel.box]`).
- **Sizes are constructed cases and keep their label**: `.px(n: <n>)`, `.fit`, `.fill(weight: <w>)` (`[panel.sizes]`). Only a builder step drops a one-field label.
- **A row a person picks is one `gridRow(.(on: send(…), background: …), [<cells>])`**; mark the picked row by `background`, one cell by its label's `color` or `bold`.
- Panel colors are bare `Ink` names (`.paper`, `.shade`, `.accent`, `.dim`, …); in a view's markup the same ink is `.ink(of: .accent)`, a `Color` (views-and-controls.md). A prop a box does not take is G002 (`[panel.props]`). A `scroll: true` box needs a height.

## Layout

```bench-shape
page = .row(items: [(<share>, .editor), (<share>, .column(items: [(<share>, .pane(view: <view>)), (<share>, .controls)]))])
```

Cells: `.pane(view: <view or panel>)`, `.row`, `.column`, `.tabs(items: […])`, and the page's `.editor`, `.controls`, `.diagnostics`. Each view once. No `page`: views are tiled (`[ui.page]`). Many tabs in one group overflow: split them.

## Previews

```bench-shape
preview <sample>() -> (<State>, <B>) {
  return (<State>(<field>: <value>), <B>().<step>(…))
}
```

One per situation worth seeing (empty, full, a row picked). `wb preview <program>.bench` lays each view out on each.

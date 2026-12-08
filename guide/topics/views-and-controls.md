# Views and Controls

A `ui` block holds **views** (`-> Node`, markup the browser lays out), **panels** (`-> Box`, boxes the kit lays out and `wb preview` checks for fit), **Controls** (what a person plays) and **previews**. Drawing in your own units, drag handles, tables and the layout are in `guide/topics/drawing.md`.

The first `///` line above an entry is its label. A view decides nothing: a person's choice is a record sent to a Control, which `step` keeps (`[render.decides-nothing]`). Import from `"view"` each name you use, **each gesture too** (`send`, `set`, `bind`, `play`, `grip`): a missing one is A001.

## Controls

A Control either writes **a place in the Program** (`to:`), or sends records to **an Event input of `step`** of the same name.

- `to:` for a value the Program holds (a size, a mode). The page writes the new literal into the Program text. The target gives the range and step (`[control.to]`).
- An Event input for what happens (a key, a click, typed text the run reacts to). The record type gives the range (`[control.record]`).

```bench
bench 1
use "view" { Node, View, el, text, send }

export enum Mode { plain, striped }

export builder Setup {
  size: f64 in 1...100 = 10.0,
  count: int in 1...64 = 8,
  mode: Mode = .plain,
}

record State { ticks: int = 0 }

fn modeName(m: Mode) -> String {
  return if m == .plain { "Plain" } else { "Striped" }
}

pub language Setup {
  fn init(p: Setup) -> State {
    return State()
  }
}

pub ui Setup {
  /// Size
  control size = .number(to: (p) => p.size, step: 0.5, unit: "px")
  /// Count
  control count = .number(to: (p) => p.count)
  /// Mode
  control mode = .choice(to: (p) => p.mode, label: modeName)

  /// Summary
  fn summary(st: State, p: Setup, v: View) -> Node {
    return el(.div, .(), [
      el(.p, .(), [text("{p.count} at {p.size:.1}")]),
      el(.button, .(on: send(size, .(value: (f64(p.count) * 2.0).clamped()))), [text("Size from count")]),
    ])
  }
}
```

- **A `to:` Control edits only a literal the Program wrote.** A field left to its default has no call to edit, and the Control is disabled (H011): write `.size(10.0)` in the Program file. A literal in a package file is not written (H012).
- A computed `int` into an `f64` needs `f64(<x>)`; a computed value into a ranged place needs `.clamped()`, even when you know it fits (`[gesture.send]`).
- An optional field (`f64?`) gets an "auto" box: `none` is auto (`[control.auto]`).

    kind                       plays                                  keys it takes
    .number(…)                 an f64 or int (an input's: ranged)     step, unit, curve: .log, look: .knob, midi: .(cc: <n>)
    .toggle(…)                 a bool                                 keys: [.<key>]
    .choice(…)                 an enum                                look: .menu | .tabs | .radio, label: <fn>
    .text(…)                   a String                               max, lines
    .vector, .color            a vec2 or vec3; a vec3 from 0 to 1
    .pick                      a name from a data file (data-files.md)
    .points(…)                 a [vec2 max <n>]                       look: .curve | .list
    .triggers(…), .buttons(…)  notes, held buttons (audio.md)         count, first, keys, midi
    .record()                  any record a view's click or drag sends; not drawn in the form

Full table: `[control.kinds]`. A wrong kind is A086, naming the right one. Keys are `.keyA`, `.digit1`, `.arrowUp`, `.space`. The page draws all but `.record` in its `.controls` form.

## Gestures

One `on:` per element (`[gesture.one]`):

    on:                      goes on                                    sends
    send(<input>, <record>)  any element but .input, .select, .textarea  a record to a Control, on a click
    set(<target>, <value>)   a clickable element, radio, checkbox, .option  one edit at <target>
    bind(<target>)           a native input                             the value it is left at, into the Program
    play(<input>, <value>)   a native input                             each value to a one-value Control; shows <value>
    grip(.<move>(…))         an element of a framed view                a drag's value (drawing.md)

A **target** is a key path written as the read: `p.<field>`, `p.<list>[<i>].<field>`, `p.<map>[<name>].<field>`, `p.<param>.value` (`[path.target]`).

```bench
bench 1
use "view" { Node, View, el, text, play, bind }

export builder Sheet {
  source: String = "",
  scale: f64 in 0.1...10 = 1.0,
}

record Edit { value: String }

record State { source: String }

pub language Sheet {
  fn init(p: Sheet) -> State {
    return State(source: p.source)
  }
  fn step(st: inout State, p: Sheet, edit: [Edit last 1]) {
    for e in edit {
      st.source = e.value
    }
  }
}

pub ui Sheet {
  /// Text
  control edit = .text(max: 4096, lines: 12)

  /// Editor
  fn editor(st: State, p: Sheet, v: View) -> Node {
    return el(.div, .(), [
      el(.textarea, .(on: play(edit, st.source)), []),
      el(.input, .(kind: .range, on: bind(p.scale)), []),
      text("{st.source.chars.count} characters"),
    ])
  }
}
```

- `play(edit, st.source)` shows what the run holds now. A `.textarea` takes no children.
- `bind` takes `min`, `max` and step from the target's range: write none (`[gesture.range]`).
- A dropdown of an enum: `el(.select, .(on: bind(p.<field>)), [])`. Of other options: one `.option` each with `on: set(<target>, <value>)` (`[gesture.options]`).

## Markup

- `el(.<tag>, .(<attr>: <value>), [<children>])`. Tags are closed: SVG shapes, HTML blocks, lists, tables, native inputs; no `script`, `canvas` or `img` (`[node.tags]`).
- Colors: `.rgb(r:, g:, b:)` 0 to 1, `hex(0x<rrggbb>)`, `.ink(of: .accent)`. On HTML, leave `background` out to paint nothing.
- A leading-dot value needs a typed place: `let <c>: Color = if … { .ink(of: .accent) } else { … }`, else A034.
- An attribute on the wrong tag is W007, seen by `wb preview` (`[attr.table]`). Give list items a `key:`.
- A view that traps (index out of range) shows its text instead (W001): read with `<xs>.get(<i>) ?? <fallback>`.
- A Program file may hold the `ui` block of a builder it imports (`[ui.block]`), but a package has one `ui` block at most.

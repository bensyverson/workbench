# Start here

A workbench is a page where a person writes short Programs in a small language and sees them run in live views they can drag, click and play. You build the language and its views in Bench; `wb` checks every line and puts it all in one page.

    First:  copy guide/skeleton/, rename it, then `wb bench check program.bench`
    Learn:  this page, then guide/topics/recipes.md and guide/topics/traps.md
    Help:   `wb <verb> --help`; the topic pages (the last list here);
            a rule id in reference/<FILE>.md

## What you write

```bench-shape
<project>/
  <program>.bench                the Program file: the page opens its first `pub let`
  packages/<package>/
    wb-package.json              name, version, modules, a hash per file
    <package>.bench              builder, State, hooks, `ui` block
  <workbench>.bench              only to compose packages (guide/topics/composing.md)
```

**Copy `guide/skeleton/` to start**: a checked package, a Program and an input log. Rename every name to your domain's, then grow it. After **every** edit to a package file run `wb package hash packages/<package>`, or the next check fails with K006.

```bench-shape
export builder <B> { <field>: <T> = <default>, <list field>: [<Item> max <n>] }
record <State> { <field>: <T>, out <output>: <T> = <default> }
pub language <B> {
  fn clock(p: <B>) -> Clock { return .demand }      // .frame, .tick(seconds: <n>), .audio(…)
  fn init(p: <B>) -> <State> { … }
  fn step(st: inout <State>, p: <B>, <input>: [<Rec> last 1], <value input>: <T> = <default>) { … }
  fn text(st: <State>, p: <B>) -> String { … }
}
pub ui <B> { <views, panels, Controls, previews, page> }
```

- **The builder** is the language: a Program is a chain of its steps. `export` it; `pub` shares only inside the package (`[pkg.export]`).
- **The State** is what running changes. Hooks and views get the Program as `p`: do not copy it into the state. An `out` field is an output.
- **`init`** runs once, **`step`** on each tick of the `clock`. The parameters of `step` after `st` and `p` are its inputs (`[port.params]`). `check` and `describe` hooks report a Program's own mistakes (`[check.list]`).
- **The `ui` block**: read `guide/topics/views-and-controls.md` first.

A Program file:

```bench
bench 1
use "starter" { Starter }

pub let first = Starter()
  .title("a title")
  .item(label: "a", amount: 10.0)
```

A record item takes its fields by label; a one-value step takes it bare (`[arg.labels]`).

## Bench is not JavaScript

```bench
bench 1

enum Mode { off, low, high }

record Point { x: f64, y: f64 = 0.0 }

let LIMIT: int = 8

fn level(m: Mode) -> f64 in 0...1 {
  let raw = if m == .high { 1.0 } else { 0.3 }
  return raw.clamped()
}

fn grow(p: inout Point, by: f64) {
  p.x += by
}

pub fn demo(xs: [f64]) -> String {
  var p = Point(x: 1.0)
  grow(&p, 2.0)
  var total = 0.0
  for i in 0 ..< LIMIT {
    total += f64(i)
  }
  let kind = match Mode.low {
    .off => "off"
    .low => "low"
    .high => "high"
  }
  return "{p.x:.1} {total} {kind} {level(.low):.2} {xs.get(0) ?? 0.0}"
}
```

- Every file starts `bench 1`. No semicolons; `else` stays on the `}` line.
- A top-level `let` needs its type; there is no top-level `var`.
- `if` is an expression, no `?:`. A match arm that returns is a block: `=> { return <v> }`.
- Values are copied. To change an argument: `inout` and `&<x>`.
- `int` and `f64` never mix: `f64(<i>)`. A plain number into a ranged place needs `.clamped()` (`[range.into]`).
- `int` is 32 bits and traps on overflow: `*%`, `+%` wrap, as a hash needs.
- `for i in 0 ..< <n>`: `...` only bounds a ranged type (E006). A line cannot start with an operator (E008): end the line before with it.
- `<xs>.get(<i>)` is optional, opened by `?? <fallback>`; `<xs>[<i>]` traps out of range.
- More: the JavaScript table, `reference/LANGUAGE.md` `[js.table]`.

## The loop

1. `wb bench check <program>.bench` until `ok`. Fix the first finding first.
2. `wb bench play <program>.bench <log>.json` shows `init` and each step.
3. `wb preview <program>.bench` lays out the views with no browser.
4. `wb bundle <program>.bench --wasm <core.wasm> --out <page>.html`, then open it.

`guide/places/shell.md` says what each prints.

## The diagnostics you meet first

    A001  a name not in scope, often a gesture (send, grip) not imported: add it to the `use` braces
    A002  an unknown type: write int, or import the type
    A007  the wrong type; param(2, in: 0...9) is a Param<int>: use f64(<x>)
    A009  a literal out of its range: use the value the tip gives
    A034  no type to be found (a top-level let, [], none, .<case> alone): write the type
    A054  export in a file checked outside its package: check the Program file instead
    A056  a plain number where a place has a range: .clamped()
    A057  .clamped() where it has none: drop it
    A084  a wrong ui entry, or no use "view": fn <view>(st: <State>, p: <B>, v: View) -> Node
    A086  a Control's kind does not fit its value: the kind the tip names
    E001  an unexpected token: `=> return`, a missing comma between fields, `?:`

Also K006 (rehash the package) and W007 (an attribute on the wrong tag; `wb preview` shows it). The others: grep the code in `reference/*.md`.

## Topic pages

    any view, slider, click, form, Control            guide/topics/views-and-controls.md
    a drawing in your units, handles, tables, layout   guide/topics/drawing.md
    a plot, a button, a drag that sets a run           guide/topics/simulation.md
    sound, or keys and MIDI that play notes            guide/topics/audio.md
    a picture computed per pixel                       guide/topics/gpu.md
    several packages or parts in one page              guide/topics/composing.md
    proof it works: logs, samples, presets             guide/topics/testing.md
    a catalog or data files                            guide/topics/data-files.md
    a goal with a short recipe                         guide/topics/recipes.md
    code that checks but misbehaves                    guide/topics/traps.md

## Read a reference by its rule id

`grep -n "\[gesture.send\]" reference/*.md`, then read about 5 lines from there. If you need more than a section, say so in your report: the guide is missing something.

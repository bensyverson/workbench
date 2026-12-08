# Start here

A workbench is a page where a person writes short Programs in a small language and sees them run in live views they can drag, click and play. You build the language and its views in Bench; `wb` checks every line and puts it all in one page.

    First:  write the Program a person would type, then copy guide/skeleton/
    Learn:  this page, then guide/topics/recipes.md and guide/topics/traps.md
    Help:   `wb help topics`, `wb <verb> --help`, the topic pages (the last list);
            a rule id: `grep -n "\[<id>\]" reference/*.md`, then about 5 lines

## Write the Program first

A Program is the text a person types: your domain's own words, a chain of builder steps. Write the one a person in your domain would type first, then build the language that reads it.

```bench-shape
pub let <name> = <Domain>()
  .<setting>(<value>)                           // a number, a choice, a name
  .<part>(<field>: <value>, <field>: <value>)   // one of a repeated part, by its fields
  .<part>(<field>: <value>, <field>: <value>)
  .<group>(<Part>().<setting>(<value>))         // a part with steps of its own
  .<rule>((<arg>) => <expression>)              // behavior the run calls
```

Keep every word a person would change in the Program, even one that changes while it runs (`guide/topics/traps.md`, "An edit that starts the run over").

## What you write

```bench-shape
<project>/
  <program>.bench                the Program file: the page opens its first `pub let`
  packages/<package>/
    wb-package.json              name, version, modules, a hash per file
    <package>.bench              builder, State, hooks, `ui` block
  <workbench>.bench              only to compose packages (guide/topics/composing.md)
```

**Copy `guide/skeleton/` to start** (a checked package, a Program, an input log) and rename every name to your domain's. After **every** edit to a package file run `wb package hash packages/<package>`, or the next check fails with K006. One file also works, every declaration `pub` (`export` is A054), but the editor then shows the machinery: prefer the package.

```bench-shape
export builder <B> {
  <field>: <T> = <default>,
  <list field>: [<Item> max <n>],
  <rule>: (<T>) -> <T> = (<x>) => <x>,
}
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
- **A function field** holds a Program's behavior; a hook calls it as `p.<rule>(<x>)` (`[value.holds-functions]`).
- **The State** is what running changes. Hooks and views get the Program as `p`: read it there, do not copy it into the state. An `out` field is an output.
- **`init`** runs once, **`step`** on each tick of the `clock`. The parameters of `step` after `st` and `p` are its inputs (`[port.params]`). `check` and `describe` hooks report a Program's own mistakes (`[check.list]`).
- **The `ui` block**: read `guide/topics/views-and-controls.md` first.

## Bench is not JavaScript

```bench
bench 1

enum Mode { off, low, high }

record Point { x: f64, y: f64 = 0.0 }

let LIMIT: int = 8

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
  let size = if p.x > 2.0 { "big" } else { "small" }
  return "{p.x:.1} {total} {kind} {size} {xs.get(0) ?? 0.0}"
}
```

- Every file starts `bench 1`. No semicolons; `else` stays on the `}` line.
- A top-level `let` needs its type; there is no top-level `var`.
- `if` is an expression, no `?:`. A match arm that returns is a block: `=> { return <v> }`.
- Values are copied. To change an argument: `inout` and `&<x>`.
- `int` and `f64` never mix: `f64(<i>)`. A plain number into a ranged place needs `.clamped()` there, or a typed `let <x>: f64 in <lo>...<hi> = (<value>).clamped()` (`[range.into]`).
- `int` is 32 bits and traps on overflow: `*%`, `+%` wrap, as a hash needs.
- `for i in 0 ..< <n>`: `...` only bounds a ranged type (E006). A line cannot start with an operator (E008): end the line before with it.
- `<xs>.get(<i>)` is optional, opened by `?? <fallback>`; `<xs>[<i>]` traps out of range.
- More: the JavaScript table, `reference/LANGUAGE.md` `[js.table]`.

## The loop

1. `wb bench check <program>.bench` until `ok`. Fix the first finding first.
2. `wb bench play <program>.bench <log>.json` shows `init` and each step; with no log, `--program <name>` (and `--until <seconds>` on a clock).
3. `wb preview <program>.bench` lays out the views with no browser.
4. `wb bundle <program>.bench --out <page>.html` (`wb` holds the core), then open it.

## A finding's code

Each finding prints a tip. `wb help <code>` explains any code: what it means, its usual cause and the fix.

## Topic pages

    any view, slider, click, form, Control            guide/topics/views-and-controls.md
    a drawing in your units, handles, tables, layout   guide/topics/drawing.md
    a plot: a curve from the Program, axes, a legend   guide/topics/plots.md
    a button, a drag that sets a run, a fading trail   guide/topics/simulation.md
    sound, or keys and MIDI that play notes            guide/topics/audio.md
    a picture computed per pixel                       guide/topics/gpu.md
    several packages or parts in one page              guide/topics/composing.md
    proof it works: logs, samples, presets             guide/topics/testing.md
    a catalog, data files, a button that saves a file  guide/topics/data-files.md
    a goal with a short recipe                         guide/topics/recipes.md
    code that checks but misbehaves                    guide/topics/traps.md

If you need more than a few lines of a reference, say so in your report: the guide is missing something.

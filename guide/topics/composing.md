# Composing: several packages in one page

A **workbench file** puts parts together: each part is one Program of some package, and wires carry one part's outputs to another's inputs (`reference/WORKBENCH.md`). Write one only when a page runs two or more parts. One package alone needs only a Program file.

```bench
bench 1
use workbench { Workbench }
use starter { Starter }

let source = Starter()
  .item(label: "a", amount: 2.0)

let sink = Starter()
  .item(label: "b", amount: 5.0)

pub let pair = Workbench()
  .part(source)
  .part(sink)
  .wire(from: source.out.total, to: sink.in.gain)
  .clock(.none)
  .show(.row(items: [(1, source.view.chart), (1, sink.view.chart), (1, .controls)]))
```

`wb check <file>` prints `checked <file>: workbench pair: 2 parts, 1 wire, 0 params, 0 edges`; `wb play <file>` runs every part.

## Parts and handles

- A part is a top-level `let` of a builder's chain (or a package's exported Program, `<package>.<program>`). Part `let`s are not `pub`; the workbench is the one `pub let` (`[wb.part-let]`). Every part `let` goes into `.part(…)` (B020).
- Reach a part's ports through handles, never strings: `<part>.out.<output>` (an `out` state field, an event output, an audio output), `<part>.in.<input>` (a `step` parameter), `<part>.in.<input>.<field>`, `<part>.view.<view>`, `<part>.frame.<frame>` (`[wb.handles]`).
- A builder may not name a field `in`, `out` or `frame`.

## Wires

```bench-shape
.wire(from: <part1>.out.<output>, to: <part2>.in.<input>)
.wire(from: <part2>.out.<output2>, to: <part1>.in.<input2>, delay: true)   // a loop needs a delayed wire
.wire(from: <part1>.out.<events>, to: <part2>.in.<events>, overflow: .keepLast)
.rename(<part1>.out.<output>.<field1>, <part2>.in.<input>.<field2>)
.set(<part2>.in.<input>.<field3>, <value>)
```

- **Two ports fit when their types match exactly**: the same fields and types, whatever each package calls its record. Nothing is dropped, filled or widened (S201 to S204, both sides printed) (`[wb.wire-fit]`). Rename or set a field to make them fit.
- **An input takes one wire** (S112). To feed one input from several sources, the consumer declares a port per declared name (`[port.each]`, `[wb.each-in]`). An output may feed many inputs: one `.wire` each, no list in `to:`.
- **A loop needs `delay: true`** on one wire (S115).
- An event wire whose queue can overflow needs `overflow: .keepLast` or `.keepFirst` (S116).
- **A wire does not compute** (`[wb.no-compute]`): a formula between parts is a small package of its own, wired in between.
- A value input with no default must be wired (S113); an event input never.

## Params, frames and the clock

- `let <slider> = param(<value>, in: <lo>...<hi>)` at the top is a slider by itself; a `///` doc titles it. One `let` read by two parts is one slider for both. **Integer literals make a `Param<int>`**: for an `f64` field write `2.0`, not `2` (`[wb.params]`).
- `.wire(from: <part>.out.<output>, to: <slider>)` drives a slider from an output (`[wb.param-wire]`).
- `.edge(from: <part1>.frame.<f1>, to: <part2>.frame.<f2>, scale: [<n>], offset: [<x>, <y>])` converts between two parts' frames: a point in `<f1>` times `scale` plus `offset` is in `<f2>` (`[wb.frames]`, `[wb.edge]`).
- `.clock(.display)` (the default) steps on display frames; `.none` steps only on an input, and refuses a part with a `.tick` or `.frame` clock (S123). Sound is a part's own clock; the first part with an audio output is heard (`[wb.audio]`).
- Every part steps once at time 0, producers first, so outputs reach consumers before anyone acts (`[wb.instant-zero]`).

## The page

`.show(<cell>)` lays out the parts' views, in the same cells as a package's `page` (`guide/topics/drawing.md`, Layout), naming views as `<part>.view.<view>`. A part's own `page` is ignored here.

`wb bundle <workbench>.bench --out <page>.html` builds the page as for a Program.

## A package from elsewhere

Download it, then `wb package add <downloaded folder> packages/<package> --source <url>`: the copy records where it came from. When you edit it, keep its `LICENSE` and `origin`, and run `wb package hash packages/<package>` once, after editing. The page carries its license and whether you modified it (`wb package notices <program>.bench` prints that).

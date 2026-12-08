# Bench workbench files: putting packages together

**This is the spec for stage 4's surface**: how a workbench file is written in Bench, and what the kit checks of it. It adds to [LANGUAGE.md](LANGUAGE.md) and [MODULES.md](MODULES.md), whose rules all still hold. bench-check, `crates/wb-workbench` and `crates/wb-run` are to be built to it, and their tests and diagnostics will cite its rules by id. It was written from [the stage 4 design](../../project/2026-12-05-workbench-files-in-bench-design.md) and Ben's two rulings in it (section 5). **Built** (leaf `sm4O4Z`, session 55): the built-in `workbench` and `units` packages, the typed handles, frames and tags, and the port per declared name; bench-check checks a workbench file like any Bench file. **Built** (leaf `3UM9Wl`, session 55): the composition check, `crates/wb-workbench` (the last section). **Built** (leaves `8PaaPx` and `cTZfFJ`): the composed run in wb-run and `wb check`, `wb play` and `wb show` over a workbench file. **Built** (leaf `4jWnye`, session 62): a workbench file runs in the page, each cell of its page tree a dock pane and the tree their default arrangement (`[wb.page]`, `[wb.page-text]`; the sliders in `.controls`). **Built** (leaf `4jWnye`, session 63): view cells, stacks with `hits`, the page's Controls (`page.out.<control>` shared, `.hide`) and their codes S111, S119 and the S102 cases (`[wb.views]`, `[wb.stack]`, `[wb.page-controls]`). **Built** (leaf `4jWnye`, session 63, part 3): keys on the page's Controls (S121, S129, S130, and the run's key routing), `page.out["<part>.<control>"]`, the extent words `fit`, `stretch` and anchors (S256), and a part with views and no `text` as its views (S405). **Built** (leaf `qlewTM`, session 64): a slider previews with its literal written and its release commits one edit to the entry file (`crates/wb-core/src/live_bench.rs`). **Built** (leaf `bZwztV`, session 67): a composed run plays the sound of its audio part (`[wb.audio]`; S122 retired). **Not built yet:** Controls with `to:` (a language feature in the checker, the evaluator and wb-ui, not a refusal alone: see VIEWS.md's last section), panels and Grips in the workbench page.

**Rule ids** work as in LANGUAGE.md: an area and a name in bold brackets, stable, never reused, and **unique across LANGUAGE.md, MODULES.md and this file**. Syntax shown as `<name>` is a placeholder (`[guarantee.placeholders]`): take names and numbers from your packages and your task, never from a snippet.

**[wb.serves]** A workbench runs Programs of several packages together. Its rules are checked against workbenches that are not the founding three: **the designed camera** (a lens design wired into a scene photographed through it: a record value whose fields are in millimeters on one side and meters on the other, two edges, a delayed focus request back) and **the survey** (three packages: a rover's position into a site's probe per declared name, each sample the site takes into a tally as an Event with a field renamed, and 2-D frames placed by offsets; under exact matching, `[wb.wire-fit]`, the tally's input must also take the site's position field, since the wire no longer drops it). The kit hardcodes no workbench's vocabulary: every part, port, field and frame is a package's own, named by a handle.

## The file

```
bench 1
use "workbench" { Workbench }
use "<package1>" { <B1> }
use "<package2>"

let <slider> = param(<value>, in: <lo>...<hi>)

let <part1> = <B1>()
  .<field>(<label>: <value>, …)
let <part2> = <package2>.<program>

pub let <workbench> = Workbench()
  .part(<part1>)
  .part(<part2>)
  .wire(from: <part1>.out.<output>, to: <part2>.in.<input>)
  .wire(from: <part2>.out.<output2>, to: <part1>.in.<input2>, delay: true)
  .rename(<part1>.out.<output>.<field1>, <part2>.in.<input>.<field2>)
  .set(<part2>.in.<input>.<field3>, <value>)
  .wire(from: <part1>.out.<output3>, to: <slider>)
  .edge(from: <part1>.frame.<frame1>, to: <part2>.frame.<frame2>, scale: [<n>], offset: [<x>, <y>])
  .clock(.none)
  .show(.row(items: [(<share>, <part1>), (<share>, .controls)]))
```

- **[wb.file]** **A workbench file is a Program file whose root is the kit's `Workbench` builder.** It `use`s the kit's `workbench` package and its parts' packages, writes or names each part as a top-level `let`, and ends in `pub let <workbench> = Workbench()…`. The workbench's name is its `let`'s (`[program.let]`).
- **[wb.kit-package]** **`use "workbench"` is built in** (so are `view` and `shade`: no folder beside the file): it resolves to the kit's package before any `packages/` folder, and a package folder of that name with other text is refused (A078). So is `use "units"` (`[wb.units]`).
- **[wb.several]** **A file may hold several workbenches**, each a `pub let` of a `Workbench` chain; `wb` picks one with `--workbench <workbench>` when there is more than one. The file may also hold top-level `let`s, functions, records, unions and enums its chains use (`[program.file]`); `language`, `builder`, `name`, `frame`, `file` and `export` are refused, since a workbench file is no package.
- **[wb.every-part]** **Every part `let` in the file is handed to some workbench's `.part`.** A Program `let` handed to nothing is refused (B020): nothing would run it.
- **[wb.part-let]** **A part's name is the `let` that holds it.** In a workbench file, any top-level `let` whose value is a chain of a language's root builder, or a package's exported Program (`<package>.<program>`, `[pkg.per-program]`), is a part's `let`, `pub` or not; the workbenches are the `pub let`s of a `Workbench` chain. Two `let`s of one value, `let <part1> = <package>.<program>` and `let <part2> = <package>.<program>`, are two parts: two runs and two states of one built value, whose params they share (`[wb.package-param]`). Outside a workbench file (one that `use`s `"workbench"`) a Program is still a `pub let` (`[settle.program-def]`): A065 refuses a part chain's names there, and offers the `pub` edit.
- **[wb.handle-names]** **A builder may not declare a field named `in`, `out` or `frame`**, since a Program value's handles use those names (`[wb.handles]`), as it may not declare `name` (`[settle.builder-names]`). A refusal at the declaration (A063).
- **[wb.check]** **The composition check is the kit's own**, in Rust (`crates/wb-workbench`), registered as the `Workbench` language's `check`: it reads every part's ports, clock and frames, plans every wire as data, and runs nothing. A package's `language` block still takes Bench hooks alone (`[mod.guarantee]`). **A part's own problems stop the workbench's checks**: the wires are judged once every part builds.

## Parts and handles

- **[wb.part]** **`.part(<part>)` adds one part**, once per part, in the order the file declares them. It takes any Program value: a `let` of a language's root builder chain, or a package's exported Program. A `Workbench` value is no part (S102).
- **[wb.handles]** **A part's ports, fields and frames are reached through typed handles**, which the checker resolves from the part's `language`; no string names a port, a field or a frame. The handle types are the kit's, like `Site` and `Param< <T> >`: opaque, made only by the checker from a Program value, never constructed, compared or printed. **Each name in a handle path is the part's own**: after `<part>.in.<port>.`, a name is one the part declared (`[port.each]`) or a field of the port's record, looked up in the part alone, never a local, a slider or another part's `let`, even one spelled the same.

  | Handle | Type | Names |
  |---|---|---|
  | `<part>` | `Part` | the part itself |
  | `<part>.in.<port>` | `In` | an event input or a value input: a `step` port parameter (`[port.params]`) |
  | `<part>.in.<case>` | `In` | the event input of one case of a union input (`[port.union]`) |
  | `<part>.in.<port>.<name>` | `In` | the input of one declared name, of a port per declared name (`[port.each]`, `[port.each-events]`) |
  | `<part>.out.<port>` | `Out` | an event output (`[port.event-out]`), a value output, a state's `out` field (`[port.out]`), or (drafted) an audio output, the `inout Mono` or `Stereo` parameter of `step` under its own name (MODULES.md `[audio.output]`), which `.clock(.audio(play: …))` takes (`[wb.audio]`) |
  | `<part>.in.<port>.<field>`, `<part>.out.<port>.<field>` | `Field< <T> >` | a top-level field of the port's record: an Event's record, a record value, or a list's item. `<T>` is the field's type. Of a port per declared name, the name comes first: `<part>.in.<port>.<name>.<field>` |
  | `<part>.frame.<frame>` | `Frame` | a frame the part's language declares (`[frame.decl]`), or a unit its package imports, by name or qualified (`[frame.unit]`), under its bare spelling; whether or not a port is tagged with it |

- **[wb.handle-miss]** **A name the part lacks is refused with the nearest and the list**, as a field is (`[decide.did-you-mean]`): a port, a case, a declared name, a field or a frame. `t` and `rng` are no ports (`[port.time]`, `[port.rng]`).
- **[wb.handle-use]** **A handle goes only into the workbench's steps**: `.part`, `.wire`, `.rename`, `.set`, `.edge` and `.show`. Read as a value anywhere else (in a function, a `let`, a string) it is refused (S301's meaning).
- **[wb.required-input]** **A value input with no default must be wired** (`[settle.port-default]`, S113), and so must every input of a `[<Name>: <T>]` port per declared name (`[port.each-required]`). An event input is never required: unwired, its step reads no records.
- **[wb.each-in]** **Feeding a port per declared name.** The part's chain declares a name for each source, and each source is wired into its own input:

  ```
  let <part1> = <B1>()
    .<field>(<name>)                                         // the step that declares a <Name>
  …
    .wire(from: <part2>.out.<output>, to: <part1>.in.<port>.<name>)
  ```

- **[wb.name-on-arrival]** **A name field crossing a wire is checked when the record arrives**: a field of a name kind in an Event's record is read by its spelling against the consumer Program's names (`[dataname.from-text]`, `[settle.name-from-text]`), and a record whose name the consumer lacks is refused at delivery, in the run, not at check time.

## Wires

```
.wire(from: <part1>.out.<output>, to: <part2>.in.<input>)
.wire(from: <part1>.out.<output>, to: <part2>.in.<input>, delay: true)
.wire(from: <part1>.out.<output>, to: <part2>.in.<input>, overflow: .keepLast)
.rename(<part1>.out.<output>.<field1>, <part2>.in.<input>.<field2>)
.set(<part2>.in.<input>.<field3>, <value>)
```

- **[wb.wire]** **`.wire(from:, to:)` connects an output to an input.** `from:` takes any `Out`, `to:` any `In` or a slider (`[wb.param-wire]`). Whether the two fit is not a type question: the composition compares them structurally (`[wb.wire-fit]`), printing both sides.
- **[wb.wire-fit]** **Two ports fit when their types match exactly, both ways**: the same fields with the same types, whatever each package calls its record, in any field order (`[port.shape]`, `[settle.port-shape]`), after the wire's `.rename`s and `.set`s are applied. Nothing is dropped, filled or widened, since that would lose or invent data. Refused, each with both sides printed in Bench's type syntax (wb-run's `seam` codes): kinds that differ, such as an Event into a value input (S201); a field one side has and the other lacks, a field of another type, or `<T>?` against `<T>` (S202), so **a producer's extra field is refused, not dropped, and a consumer's defaulted field the producer lacks is refused, not filled**; enums or unions whose member or case names differ (S203); lists whose `max` differs, or one with none (S204), so a list into a larger `max` is refused; ranged numbers with other bounds, or a range against a plain number (S209); a name kind against anything but itself (S210); a type a seam cannot carry, a function or a type parameter (S211). A value that is not of its type is S212, a run's error, never a panic. A field the consumer takes and the producer lacks is given by `.set` (`[wb.set]`); one named differently, by `.rename`. Tagged numbers convert along their frames' path (`[wb.frames]`). *(Exact matching is wb-run's decision, session 53; kit/seam's leniencies are parked in the backlog.)*
- **[wb.one-wire]** **An input takes one wire** (S112), an event input as a value input; an output may feed any number of inputs, one `.wire` each (there is no list in `to:`):

  ```
  .wire(from: <part1>.out.<output>, to: <part2>.in.<input>)
  .wire(from: <part1>.out.<output>, to: <part3>.in.<input>)
  ```

  To feed one input from several sources, the consumer's package declares a port per declared name (`[port.each]`).
- **[wb.self-loop]** A part wired to itself is refused (S114). **A loop of wires needs a delayed wire in it** (S115, naming the loop): `delay: true` makes the consumer read the previous instant's value, and on an Event wire take only the records sent before its instant. A loop whose way back also renames a field:

  ```
  .wire(from: <part1>.out.<output>, to: <part2>.in.<input>)
  .wire(from: <part2>.out.<output2>, to: <part1>.in.<input2>, delay: true)
  .rename(<part2>.out.<output2>.<field1>, <part1>.in.<input2>.<field2>)
  ```

- **[wb.wire-options]** **`delay:` and `overflow:` are labeled on `.wire`**, both optional: `delay: bool = false`, and `overflow: .keepLast | .keepFirst` on an Event wire only (S102 on a value wire), saying which records a step that cannot take them all keeps, the newest or the first. **An Event wire whose queue can overflow** is refused unless it says `overflow:` (S116, a warning with it): its size comes from the two parts' clocks and the producer's `max`, against the consumer's `max` (records past it wait for the next step, `[decide.event-overflow]`). Into a union input, a case with its own limit (`[port.case-max]`) is held to that limit, and **the wires into a union input's cases share its one queue**: their sizes together are held to the port's `max` (S116 at the group's last wire; a warning only when every wire in the group says `overflow:`). **A wire into a `last <n>` input cannot overflow** (`[port.last]`): the input keeps the latest `<n>` by its own declaration, so it takes no `overflow:` (S102). Where one is needed, choose by what the consumer does with the records: **`.keepLast` when the latest state matters** (a position, a request or a setting that a newer record replaces), **`.keepFirst` when the order of work matters** (each record is a job done in turn, so the queue keeps those that came first and drops what arrives while it is full). When no record may be lost, neither fits: raise the consumer's `max`, or ask its package for a faster clock.
- **[wb.rename]** **`.rename(<from field>, <to field>)` renames one field of a wire's record**, as data: a field handle of the producer's output and one of the consumer's input. An input takes one wire, so the consumer's field names the wire. A `.rename` on an input no wire feeds, of a field the producer lacks or the consumer does not take, two renames into one field, or one into a field the producer already sends, is refused (S205, with the nearest).
- **[wb.set]** **`.set(<to field>, <value>)` gives a field of a wire's record a constant**, as data: `<value>` is the field's type `<T>` (the handle is a `Field< <T> >`), checked where it is written. A `.set` on an input no wire feeds, or on a field the producer also sends (a set never overrides), is refused (S207, S208).
- **[wb.no-compute]** **A wire does not compute.** It moves, renames, sets and converts, all of it data that `wb show` prints, and nothing else: no lambda, no formula, no merge of two wires. A rule of the composer's own goes in a small package of its own, wired in between. *(Ben, 2026-12-05, Call 2: "no, a wire does not compute, for now.")*

## Params

```
let <slider> = param(<value>, in: <lo>...<hi>)
let <part1> = <B1>().<field>(<slider>)
…
  .wire(from: <part2>.out.<output>, to: <slider>)
```

- **[wb.params]** **A workbench file's params are its parts' params.** A top-level `param(…)` in the file is a slider by itself (`[param.slider]`), named by its `let`, and any part's chain written in the file may read it. **One slider for two parts** is one `let` both chains read: no wire is needed. **A `///` doc above the `let` titles the slider** (its first line is the label, the rest the tooltip) and **`unit: "<text>"` in the call names what it measures** (`[param.unit]`) and **`curve: .log` makes a range of decades reachable by slider** (`[param.curve]`). **A top-level `param` takes its type from its own literals** (`[settle.param-call]`): integer literals alone make a `Param<int>`, which a `Param<f64>` field refuses (A007, naming the `let`, with the edit). For a field that takes a `Param<f64>`, write float literals: `let <slider> = param(<value>.0, in: <lo>.0...<hi>.0)`. Written inline as the field's argument, `.<field>(param(<value>, in: <lo>...<hi>))`, the field is the place and integer literals are fine.
- **[wb.param-wire]** **A param wire feeds the slider itself**: `.wire(from: <part>.out.<output>, to: <slider>)`, the output a value output whose type is the param's base type (`f64` for a `Param<f64>`, `int` for a `Param<int>`; S201 otherwise), applied between instants, only when the value changes. It takes neither `delay:` nor `overflow:` (S102), and a slider takes one wire (S112). A param wire from the part that reads the slider, or a loop of param wires alone, is refused (S117); one fed by a part that steps at a rate warns (S118): each change rebuilds the parts that read it.
- **[wb.package-param]** **A param inside a package's Program** (`<package>.<program>`) is that package file's: its page name is `<package>.<param>`, and every part built from that Program shares it. To give two parts their own sliders, write their chains in the workbench file, each reading its own `let`.

## The clock, and the instant at 0

- **[wb.clock]** **`.clock(.display | .none)`**, at most once (A064, B006's meaning), `.display` when left out: `.display` steps the run on display frames; `.none` is a workbench with nothing to animate, which steps only when an input arrives. `.none` beside a part whose clock is `.tick` or `.frame` is refused, once per such part (S123). There is no audio case: the sound is a part's own clock (`[wb.audio]`).

- **[wb.audio]** **A composed run plays the sound of its part with an audio output**, as a Program run alone plays its own (MODULES.md "Audio out", `[audio.pull]`; built, leaf `bZwztV`). The part's `.audio` clock (`[audio.clock]`) is its grid: the run steps as the device pulls the blocks of that output, T moves by blocks and nothing is logged for a pull, and every other part steps on the same T by its own clock (a `.tick` part at its ticks, a `.frame` part at the display's frames, a `.demand` part when an input reaches it); the page draws views at the display's own pace from the latest instant. **One output is heard**: the first part in `.part` order that has one; another audio part runs on its grid and is not played, since a mix of several is a package of its own wired in between (`[wb.no-compute]`; an audio output cannot be wired yet, S201, backlog 2026-12-07 "audio wires, inputs and more channels"). A Control that plays an input of the heard part is heard in the next block the run has not made (`[audio.inputs]`), however short a block is. The page waits for its first gesture before any sound starts, as it does for a Program. *(This replaces the draft `.clock(.audio(play: <part>.out.<port>))`, ruled out by Ben's smaller-API-surface rule: the part's own clock already says it, and S122, its refusal, is retired.)*
- **[wb.part-clock]** **A part's own clock is its language's `clock(p)` hook** (`[lang.clock]`, `.demand` when there is none, `[decide.default-clock]`). One that traps, or a `.tick` that is no simple fraction of a second, is refused at the part's `.part` (S128).
- **[wb.instant-zero]** **A composed run has an instant at 0 at which every part steps once**, in wire order, so a value output reaches its consumer before anyone acts (the lens's output reaches the scene before its first picture). Under `.none` this is the run's only instant until an input arrives. One Program run alone (`wb bench play`) keeps its own rule: a `.demand` Program has no instant at 0.
- **[wb.order]** **Within an instant, parts step in wire order**: a producer before its consumer, a delayed wire read from the instant before. The order of the calls in the file does not matter.

## Frames and edges

```
.edge(from: <part1>.frame.<frame1>, to: <part2>.frame.<frame2>, scale: [<n>])
.edge(from: <part1>.frame.<frame1>, to: <part2>.frame.<frame2>, scale: [<n>], offset: [<x>, <y>])
.edge(from: <part1>.frame.<frame1>, to: <part2>.frame.<frame2>, scale: [<sx>, <sy>], offset: [<x>, <y>])
```

- **[wb.frames]** **A tagged number converts along its frames' path** whenever it crosses a wire (`[frame.ports]`): from the producer's frame to the consumer's, through every edge on the way, run backward where needed, by its kind (`[frame.tag]`): a quantity by the scale's magnitude, a point by scale and offset, a vector by scale alone, a rate as its quantity or vector. The plan lists each conversion, and `wb show` prints it. **So a quantity (a length, a size) crosses an edge by the scale alone, and a point (a place, a distance from the frame's origin) by the scale and the offset.** Across `.edge(from: <part1>.frame.<F1>, to: <part2>.frame.<F2>, scale: [<s>], offset: [<o>])`:

  ```
  <q>  of type  f64 @ <F1>      arrives as  <q> * <s>          // a quantity
  <p>  of type  point1 @ <F1>   arrives as  <p> * <s> + <o>    // a point
  ```

  Which a port carries is its tag's kind (`[frame.tag]`), written in its package; the composer does not choose it.
- **[wb.edge]** **`.edge(from:, to:, scale:, offset:)` says where frame `from` sits in frame `to`**: a point `<p>` in `from` is `<p> * scale + offset` in `to`. **`scale` is in `to`'s units per unit of `from`** (from millimeters to meters is `[0.001]`), and **`offset` is where `from`'s origin sits in `to`**, in `to`'s units. A frame's origin is part of its meaning (`[frame.decl]`: its package's doc comment states it), so two frames in one unit whose origins differ are related by an offset, not by `scale` alone; an offset of 0 says the two origins coincide. `scale` and `offset` are each a list of one number for every axis, or one number per axis; `scale` is `[1.0]` and `offset` `[0.0]` when left out. Both frames have the same dims (a unit, which has none, goes with any), and each belongs to a different part. A scale of 0, the wrong number of numbers, frames of different dims, two frames of one part, an offset on an edge into or out of a unit, and an edge between two units of one module (theirs is derived, `[wb.units]`) are refused (S257).
- **[wb.edge-words]** **`word:` and `anchor:` have the kit compute an edge from the two frames' extents** (`frame <F>(st, p) -> Extent` in the package's `ui` block, `[frame.extent]`, read on the part's first state; an extent is 2-D). `.edge(from:, to:, word: .fit)` puts `from`'s extent inside `to`'s with **one** scale for every axis, centered (`from`'s aspect is kept, so one axis may not reach `to`'s ends); `word: .stretch` maps one extent onto the other with a scale **per axis**, min to min and max to max (it covers `to` whatever the two aspects; a quantity cannot cross, S254). `anchor: .(from: [<place>, …], to: [<place>, …])` puts a point of `from`'s extent (`.min`, `.center` or `.max`, one place for every axis or one per axis) on a point of `to`'s: `scale:` is the edge's (`[1.0]` left out) and `offset:` a nudge after, in `to`'s units. A word takes no `anchor`, and all of it comes from the two extents. A frame that declares no extent or is not 2-D, a word between frames of different dims, a word with an anchor, and an extent with no size on an axis are refused (S256). The numbers are computed once, from the first state; a rebuild that changes an extent makes a new composition.
- **[wb.units]** **Two units of the kit's `units` package need no edge.** `use "units" { <unit> }` in a package gives its ports units every package shares: two parts whose ports measure in two of its units are related by the units' own scales (`[frame.unit]`), and a wire between them converts with no `.edge` in the file. The units, each against an SI base: length `m`, `km`, `cm`, `mm`, `um`, `inch`, `px` (1/96 in), `pt` (1/72 in); time `s`, `ms`, `us`, `minute`, `hour`; mass `kg`, `g`; angle `rad`, `deg`. A package's own frames still take explicit edges. **Only a unit imported from `units` is shared**: a frame a package declares is its own (`[frame.nominal]`) whatever its spelling, and a package may not declare a frame whose name is a unit it imports (`[frame.decl]`), so a `<part>.frame.<frame>` spelled like a unit is the shared unit only when the part's package imports it. A conversion that is no scale (decibels, a temperature's offset) is a package of its own (`[wb.no-compute]`).
- **[wb.untagged]** **A tagged port wired to an untagged one is refused** (S252), whichever way, with a fix-it naming the two ways out: tag the other side in its package, or relate the frames with an edge. Two untagged ports connect as they always have.
- **[wb.frame-path]** **Tagged on both sides with no path between the frames** is refused (S251), with the `.edge` that would join them. A second path between two frames must agree with the first (S253, naming both). A point into a vector or a vector into a point is refused (S255), and so is a quantity across an edge whose scale differs per axis (S254).

## The page tree before stage 3

```
.show(<part>)
.show(.controls)
.show(.row(items: [(<share>, <cell>), (<share>, <cell>)]))
.show(.column(items: [(<share>, <cell>), (<share>, <cell>)]))
.show(.tabs(items: [<cell>, <cell>]))
```

- **[wb.page]** **`.show(<cell>)` says what the page shows**: required, once (A064: B005 and B006's meanings). A `<cell>` is a part, a generated view (`.editor`, `.diagnostics`, `.controls`, `.book`, `.params`, `.readouts`, `.traces`, `.state`, `.text`), or a split of cells: `.row` (left to right) or `.column` (top to bottom), each item a `(<share>, <cell>)` pair whose share is a positive number, or `.tabs`, one tab per cell. A split's cases take their field with its label, `items:`, as any case outside a step does (`[settle.construct]`).
- **[wb.page-book]** **`.book` is the workbench's book as a pane** (BOOK.md, `[book.cell]`): the Quick Start and the pages beside it, read in the page, their links acting on it. It is a generated view like `.editor`, written with its dot, placed once, and needs a `book/` folder beside the file (the check will refuse a `.book` with none). With no placement, a workbench that has a book puts the Book pane in the editor's tile; a person's first visit opens it at the Quick Start. *(Drawn by the Book pane: the word is the rule; the pane itself is not built yet.)*
- **[wb.bare-handles]** **A handle or a slider written bare picks its case**: a part in a `<cell>` place is the part's cell, and in `to:` an `In` is an input and a slider a param, as a name picks its case in a name union (`[arg.name-union]`, widened from names to the kit's handle types). A generated view is always written with its dot, `.<view>`, so a part may share its spelling.
- **[wb.page-text]** **Before stage 3 a part's cell shows its `text` hook** (`[lang.text]`). **A part need not be placed**: one left out of the tree still runs and is wired like any other; it only shows nothing. A part with no `text` placed in the tree, and a part or a generated view placed twice, are refused (S405's meaning); nothing else is. A split may hold a split, each item with its share:

  ```
  .show(.column(items: [
    (<share>, .controls),
    (<share>, .row(items: [(<share>, <part1>), (<share>, <part2>)])),
  ]))
  ```
- **[wb.views]** **`<part>.view.<view>` is a cell: one view or panel its package's `ui` block declares** (`[ui.view]`, `[ui.panel]`), drawn from that part's run (leaf `4jWnye`). The handle's type is `PartView`, written bare in a `<cell>` place. A view the part's package lacks is refused with the nearest and the list (B003). **Every view the tree places is a pane of its own in the page's dock** (Ben, 2026-12-07): the tree is the default arrangement of those panes, not a fixed layout inside one pane. A view is placed once (S405's meaning).
- **[wb.page-controls]** **The page plays every Control without a wire for it**: an Event input a part's `ui` block declares a Control for (`[control.decl]`) is played from the page as `<part>.<control>`. Write a wire only to share one: `.wire(from: page.out.<control>, to: <part>.in.<input>)` makes one Control `<control>` (declared by the first part, in `.part` order, whose `ui` block declares it) that plays every input a `page.out.<control>` wire names, and a part so wired loses its own Control for that input. `.hide(<part>.in.<control>)` takes a Control away, with no wire (a hidden input reads what its language gives an unwired one). `page` is no part and `page.out.<control>` is written only as a wire's `from:` (S301 elsewhere); a Control no part declares is S111, one declared two ways by the parts it plays is S119, hiding an input no Control plays, a hidden input a page wire feeds, or one input twice is S102, and a page wire into a slider is S102. **`page.out["<part>.<control>"]` names a part's own Control** (the Control the page plays as `<part>.<control>`), so a wire can feed another part from it: `.wire(from: page.out["<part1>.<control>"], to: <part2>.in.<input>)` plays `<part1>`'s input and `<part2>`'s with one record; `<part2>.in.<input>` has no Control of its own. The index is a plain string (B003 otherwise); a name no part declares is S111, which lists each part's own. Hiding `<part1>`'s own input leaves the Control on the page, playing only the wire's targets.
  **Keys.** A Control's keys (`[control.keys]`) are the page's: a code goes down and up as a held button, trigger or nudge, once the page has had its first gesture (the page waits behind a cover, as for a device). Two Controls claiming one code are **S129, an error, when the clash is the file's to answer** (between parts, or a part's own Control and its share of one name) **and either is played automatically**: the kit picks for nobody who has said nothing, and the finding offers sharing them, `.hide` of one, or writing each one's own wire. With every claimant written, or both one part's own (its package's choice), it is **S121, a warning**: the Control declared first takes the key (`.part` order; a shared Control is declared by the first part that declares it). A wire that only repeats the automatic one (a part's own Control into its own input, or a shared name that reaches that one input) is **S130, a warning: delete it**, unless a key clash asked for it. *(Built, leaf `4jWnye`.)*
- **[wb.stack]** **`.stack(items: [<layer>, …])` is a cell of views laid in one box**, the first at the bottom: a layer is a view, or `.over(view: <part>.view.<view>, hits: .marked | .all | .none)` (`Hits`; `.marked`, the default, takes only the view's marked elements). A stack is **one pane**, since its views are one picture; it is the one cell that holds several views. The page's Controls are `[wb.page-controls]`; the extent words are `[wb.edge]`.
- **[wb.log]** **Until stage 3, an unwired event input is fed only from a run's log**, addressed `<part>.<input>` (`<part>.<input>.<name>` for a port per declared name), and a slider as `<slider>`.

## Codes

**[wb.codes]** Each of kit/workbench's codes, and what it is in Bench. **Kept** codes keep their number and meaning; **changed** ones keep their number with the meaning the note gives; **retired** numbers are not reused; **stage 3** codes arrive with views and Controls; **parked** ones wait for a backlog item; **new** ones are Bench's own (S209 to S212 are wb-run's seam codes). Further new codes take the next free numbers.

| Code | In Bench | Meaning, and what changed |
|---|---|---|
| B002 | changed: the checker's own | two parts of one name is a duplicate `let`; a Program handed to `.part` twice stays a composition error |
| B003 | changed: the checker's own | a handle member the part lacks, with the nearest (`[wb.handle-miss]`); a handle of a Program that is no part |
| B004 | changed: the checker's own | a wrong type where a handle, an option, an edge or a cell goes; "text where a handle goes" cannot be written |
| B005 | changed: the checker's own | no `.show`: the builder's own required rule, A064 "never called" |
| B006 | changed: the checker's own | a second `.show` or `.clock`: the builder's own once rule, A064 "called 2 times" |
| B017 | retired | a file returns nothing: it has `pub let`s |
| B020 | kept | a Program `let` no workbench parts (`[wb.every-part]`) |
| S102 | changed | kept: a part that is a workbench, an option on a param wire, `overflow:` on a value wire; new: `overflow:` on a wire into a `last <n>` input (`[wb.wire-options]`). Retired: the workbench name's spelling (it is a `let`), a part named as a generated view is (those are dotted). Stage 3: a part named `page`, the `.hide` cases. Parked: a second `.wireEach` |
| S111 | built | a page Control there is none of: no part declares it |
| S112 | kept | an input or a slider wired twice |
| S113 | kept | a required input with no wire, now also an input of a `[<Name>: <T>]` port per declared name |
| S114 | kept | a part wired to itself |
| S115 | kept | a loop of wires with no delayed wire |
| S116 | kept | an Event wire whose queue can overflow |
| S117 | kept | a param wire from the part that reads the slider, or a loop of param wires |
| S118 | kept | a warning: a param wire fed at a rate |
| S119 | built | one shared Control declared two ways |
| S121 | built | a warning: one key bound by two Controls |
| S122 | retired | the workbench's audio clock, `.clock(.audio)`: `audio` is no member of `Pace`, a part's own audio clock paces the run (`[wb.audio]`), so the checker's A033 refuses the member and there is nothing for the composition to say |
| S123 | kept | `.clock(.none)` beside a part that must tick |
| S124 to S127 | parked | `to` port families, `.wireEach`, `.leave` (backlog) |
| S128 | kept | a part's `clock(p)` cannot be read |
| S129 | built | one key claimed by two parts' Controls |
| S130 | built | a warning: a page wire that repeats the automatic one |
| S201 | kept | port types of different kinds, both sides printed in Bench's type syntax |
| S202 | changed | a field one side has and the other lacks, or of another type: a producer's extra field is refused, not dropped, and a consumer's defaulted field is not filled (`[wb.wire-fit]`) |
| S203 | changed | enums or unions whose member or case names differ, either way (an enum the consumer does not accept, and the reverse) |
| S204 | changed | lists whose `max` differs, or one with none: a list into a larger `max` is refused |
| S205 | kept | `.rename` |
| S206 | retired | a warning that a dropped field could fill a defaulted one: exact matching neither drops nor fills, so it has no case |
| S207, S208 | kept | `.set` |
| S209 (new) | new | ranged numbers with other bounds, or a range against a plain number (wb-run's `seam`) |
| S210 (new) | new | a name kind against anything but itself |
| S211 (new) | new | a type a seam cannot carry: a function, a type parameter, nesting deeper than 256 levels |
| S212 (new) | new | a value that is not of the type it was given with (a run's error) |
| S251 | changed | kept: no frame path; the stack case is stage 3 |
| S252 | changed | a tagged port into an untagged one, now with a fix-it (`[wb.untagged]`) |
| S253 | kept | two frame paths disagree |
| S254 | kept | a quantity across a per-axis scale |
| S255 | kept | a point into a vector, or the reverse |
| S256 | built | `fit`, `stretch` and anchors, which read extents: a frame with none (or a 3-D one, since an extent is 2-D), a word between frames of different dims, a word with an anchor, an anchor side with no place or more than two |
| S257 | changed | an edge that is still wrong, now also an offset on a unit, or an edge between two units of one module (`[wb.edge]`) |
| S301 | changed: the checker's own | a handle read as a value (`[wb.handle-use]`) |
| S405 | changed | kept: a part with no `text` in the tree, a part or a generated view placed twice. Built: a part with neither a `text` hook nor a view (a part with views and no `text` shows its views, each a cell, so it and its own `view` cell are placed twice together), a stacked view with no frame or one that is not 2-D |

## What the composition checks

The kit's packages live in [`packages/`](packages/) beside this file: `workbench` (its records, unions and builder, minus the native check hook) and `units`; both are built into the checker, and `wb bench check --deny-warnings kit/bench/packages/check.bench` checks them. bench-check checks a workbench file as it does any Bench file: names, types, the handles (`<part>.in.<port>` and the rest), frames and tags, parts, the page's cells. **The composition is `crates/wb-workbench`** ([its README](../../crates/wb-workbench/README.md)): it reads the built `Workbench` value and reports whether two wires fit exactly, a loop has a delayed wire, an input is wired, an edge connects two frames of the right kinds and the frames' path exists, `overflow:` fits its wire, a part's clock reads, and the page tree holds what it can show. Those rules (`[wb.wire-fit]`, `[wb.one-wire]`, `[wb.self-loop]`, `[wb.wire-options]`, `[wb.required-input]`, `[wb.rename]`, `[wb.set]`, `[wb.param-wire]`, `[wb.frames]`, `[wb.edge]`, `[wb.units]`, `[wb.untagged]`, `[wb.frame-path]`, `[wb.part-clock]`, `[wb.clock]`, `[wb.page-text]`) and their codes (S1xx, S2xx, S405) are the table's. **The composed run** (`[wb.instant-zero]`, `[wb.order]`, `[wb.name-on-arrival]`) is wb-run's ([its README](../../crates/wb-run/README.md)), and `wb check`, `wb play` and `wb show` run over a workbench file ([wb-commands](../../crates/wb-commands/README.md)).

Two notes on what a rule means in the check:

- **A `.rename` and a `.set` are judged by their direction and their wire.** A rename takes the producer's output field, then the consumer's input field; a set is on an input's field. The field handle type carries no direction, so the composition refuses a rename written the other way and a set on an output's field (S205, S207).
- **A part may name any frame its package declares**, whether or not a port is tagged with it: an edge between two frames no wire carries is accepted, and records the relation. (The survey's `d`, `m` and `c` are declared and untagged.)

What the composition reads from bench-check:

- **A handle is a value** in the built `Workbench`: a tuple `(kind, part, port, name?, field?)` of strings (`bench-eval`'s README, "Handles"), the part named by its `let`.
- **A port's tag** is `CheckedFile::tags`, keyed by the tagged type's syntax node (`FrameTag`: the kind, `/s`, the frame's declaration); the type itself is erased (`[frame.erased]`). Reading the ports of a language: `DeclInfo::Frame` for a frame or unit, its `dims` and its `unit in <G>(scale: <n>)`.
- **bench-check's own codes** for this file: B003 (a handle name the part lacks, with the nearest and the list), B004 (a value that is no part where a part goes), B020 (a part `let` no workbench takes), S102 (a part that is a workbench), S301 (a handle read outside the workbench's steps), A064 (`.show` missing or a step called twice), A077 (a frame, a unit or a tag that does not fit MODULES.md `[frame.*]`), A078 (a package folder named `workbench` or `units` with other text), A079 (a `language`, `builder`, `name`, `frame`, `file` or `export` in a workbench file).

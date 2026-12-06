# Design: workbench files in Bench (design stage 4)

*2026-12-05, session 53, leaf `s1wyR6` (its design part, criterion `6e0`), by wbd53. Settles what [the native definitions design](2026-12-04-bench-native-definitions-design.md) leaves open at stage 4: a workbench file in Bench, the composition builder as a Bench builder, held Programs as typed fields, and what `crates/wb-workbench`'s check keeps of [kit/workbench](../kit/workbench/README.md). Words in angle brackets are placeholders.*

**Serves:** Lens Bench plus the virtual camera ([the designed-camera composition](../examples/gallery/designed-camera/workbench.js): a value wire whose units differ, mm into m, and two edges), and **the survey** ([examples/survey/workbench.js](../examples/survey/workbench.js): three packages, Event wires, a field rename, an input per declared name, 2-D frames with offsets, a stack). Neither is founding. Every recommendation below was checked against both; where one passes and the other fails, it says so.

## The short version

- **A workbench file is a Program file whose root is the kit's `Workbench` builder.** It `use`s the kit package `workbench` and its parts' packages, writes or names each part's Program as a top-level `let`, and ends in `pub let <workbench> = Workbench()…`. The workbench's name is its `let`'s.
- **A part is a Program value, held in a typed field.** `part: [Part min 1]`, where any Program value goes in a `Part` place. Ports, frames and declared names are reached through **typed handles** the checker resolves from the part's `language`: `<part>.in.<port>`, `<part>.out.<port>`, `<part>.frame.<frame>`, `<part>.in.<port>.<name>`. No string names a port, a field or a frame.
- **Wire options are typed too:** `.wire(from:, to:, delay:, overflow:)`, and a field rename or a wire constant is its own step on field handles, `.rename(<from field>, <to field>)` and `.set(<to field>, <value>)`.
- **The check is kit code in Rust** (`crates/wb-workbench`), registered as the `Workbench` language's `check`; the builder, its records and unions are Bench in a kit module. Its codes keep kit/workbench's numbers where the meaning carries over.
- **Stage 4 is built before stage 3** (the migration plan's order). So the first build covers parts, wires, params, edges by scale and offset, the clock and a page tree of parts and generated views. Page Controls (`page.out`, `.hide`, keys), view cells, stacks and the extent words (`fit`, `stretch`, anchors) arrive with stage 3's UI declarations.
- **Two calls for Ben:** units and frames in Bench's types (the survey and the designed camera both need them, and so does the seams leaf), and whether a wire may compute now that its code would lower.

## 1. A workbench file

```
bench 1
use "workbench" { Workbench }
use "<package1>" { <B1> }
use "<package2>"

let <slider> = param(<value>, in: <lo>...<hi>)            // a slider on the page, named <slider>; any part may read it

let <part1> = <B1>()
  .<field>(<label>: <value>, …)
let <part2> = <package2>.<program>                         // a package's exported Program, as the part <part2>

pub let <workbench> = Workbench()
  .part(<part1>)
  .part(<part2>)
  .wire(from: <part1>.out.<output>, to: <part2>.in.<input>)
  .wire(from: <part2>.out.<output2>, to: <part1>.in.<input2>, delay: true)
  .rename(<part1>.out.<output>.<field1>, <part2>.in.<input>.<field2>)
  .set(<part2>.in.<input>.<field3>, <value>)
  .wire(from: <part1>.out.<output3>, to: <slider>)
  .edge(from: <part1>.frame.<frame1>, to: <part2>.frame.<frame2>, scale: <n>, offset: [<x>, <y>])
  .clock(.none)
  .show(.row([(<share>, <part1>), (<share>, .controls)]))
```

The rules a file follows, beside a Program file's own ([program.file]):

- **The kit's `workbench` package** is built in: `use "workbench"` resolves to it before any `packages/` folder, and a folder of that name is refused.
- **A file may hold several workbenches**, as a Program file holds several Programs; `wb` picks one by `--workbench <name>` when there is more than one. Top-level `let`s and functions the chains use are allowed; `language`, `builder` and `export` are not (a workbench file is no package).
- **Every Program `let` in the file is handed to some workbench's `.part`** (B020's meaning: a Program handed to nothing is refused, since nothing would run it).
- **A part's name is the `let` that holds it in this file.** A top-level `let` whose value is a Program names it, so `let <a> = <package>.<program>` and `let <b> = <package>.<program>` are two parts of one Program: two runs, two states, one built value (its params included: section 6).
- **A builder may not declare a field named `in`, `out` or `frame`**, since a Program value's handles use those names. (`name` is already every builder value's.)

## 2. Open questions, settled

Each: the options, the recommendation, and what would make another right.

### 2.1 Who writes the composition check

| Option | For | Against |
|---|---|---|
| **A. The builder in a Bench kit module, its `check` in Rust** (`wb-workbench`) | the surface is checked and printed like any builder; the check reads Programs' ports, clocks and frames, which no Bench code can reflect on | one hook no package can write |
| B. Workbench syntax built into the checker, no builder | no kit module | a second way to write a chain; the file stops being "one language" |
| C. The check in Bench | dogfoods Bench | needs reflection on Programs (types as values) and a frame graph in Bench: a language feature with one user |

**Recommended: A.** The migration plan already puts the check in `crates/wb-workbench`. The native hook is the kit's only: a package's `language` block still takes Bench functions alone, so the no-escape-hatch rule is untouched. **C would be right** if a second need for reflection on Programs appears (a package that inspects another's ports).

### 2.2 How a part is held

| Option | Written |
|---|---|
| **A. `part: [Part min 1]`, any Program value in a `Part` place** | `.part(<part1>)` |
| B. Parts declared as names, `part: [PartName: Part]` | `.part(<p>, <package>.<program>)` |
| C. No `.part`: every Program `let` in the file is a part | nothing |

**Recommended: A.** It keeps the file's `let` as the one place a part gets its name (B makes two), and `.part` order stays the order of declaring, which key clashes read (S121) once Controls arrive. A handle needs the part's Program type, which the `let` carries and a name does not. **C would be right** if dogfood legs forget `.part` often (it would also retire B020); it needs one workbench per file.

`Part`, `In`, `Out`, `Frame` and `Field<T>` are kit types like `Site` and `Param<T>`: opaque, made only by the checker from a Program value. `Field<T>` carries its field's type, so `.set` is an ordinary generic step, `fn set<T>(w: Workbench, at: Field<T>, value: T) -> Workbench` ([2.2 of the native design](2026-12-04-bench-native-definitions-design.md): a step with logic is a function).

### 2.3 Ports as handles

- **Which ports a part has** is its language's `step` signature and its state's `out` fields ([port.params], [port.out]): `<part>.in.<port>` for an event or value input, `<part>.in.<case>` for each case of a union input ([port.union]), `<part>.out.<port>` for an event output or a value output. `t` and `rng` are no ports. A name the part lacks is refused with the nearest and the list, as any field is (B003's meaning, now the checker's own code).
- **Whether two ports fit** is not a type question: shapes match structurally ([port.shape], [settle.port-shape]), a producer's extra fields drop, a consumer's defaulted fields fill, and frames convert. So `.wire` takes any `Out` and any `In`, and the composition check compares them, printing both sides (S201 to S208).
- **A value input with no default must be wired** ([settle.port-default]): S113, as today.
- **A name field crossing a wire** is read by its spelling against the consumer Program's names when the record arrives ([dataname.from-text]); a name the consumer lacks is refused at delivery (an N code in the composed run), not at check time. **This differs from the JS kit**, where a name was a string.

### 2.4 Wire options

| Option | Written |
|---|---|
| **A. `delay` and `overflow` labeled on `.wire`; rename and constants as steps on field handles** | `.wire(from: …, to: …, delay: true)`, `.rename(<f1>, <f2>)`, `.set(<f3>, <v>)` |
| B. Everything labeled on `.wire`, `rename:` and `set:` as lists | `rename: [(<f1>, <f2>)]`, `set: [(<f3>, <v>)]`: a list of pairs whose values differ in type has no Bench type |
| C. JS's strings, checked against both seams | `rename: [("<a>", "<b>")]`: the stringly typed form Ben ruled out |

**Recommended: A.** An input takes one wire (S112), so a field handle on the consumer's side names its wire with no wire id. A `.rename` or `.set` on an input no wire feeds is refused. **B would be right** if Bench gains heterogeneous record literals (a partial record of the consumer's type would do).

`overflow:` is an enum, `.keepLast | .keepFirst`, on an Event wire only. `from:`/`to:` are labels because a record step takes its fields by label (`[arg.labels]`); if the dogfood finds them noise, a positional pair is a small rule.

### 2.5 Params

The JS rule "a workbench has no params" does not carry over. In Bench a top-level `param(…)` is a slider by itself ([param.slider]), and a workbench file writes its parts' chains, so its params are the parts' params:

- **One slider for two parts** is one `let` both chains read: no shared-param wire is needed.
- **A param wire** feeds the param itself: `.wire(from: <part>.out.<output>, to: <slider>)`, with the output's type compared to the param's (`Param<f64>`, `Param<int>`; a range is the param's own `in:`, [param.make]). S117 (param wires in a loop) and S118 (a param wire fed at a rate) keep their meanings.
- **A param inside a package's Program** (named `<package>.<program>`) is that package file's, page name `<package>.<param>`, shared by every part built from it. To give two parts their own, write their chains in the workbench file.

**What would make the JS rule right:** a page that must show each slider under its part. Then the page groups a param under the parts that read it, which the checker can compute.

### 2.6 The clock, and the instant at 0

`.clock(.display | .none)`, `.display` when left out; `.audio` is S122, and `.none` beside a `.tick` or `.frame` part is S123. A part's own clock is its `clock(p)` hook ([lang.clock]); one that traps or is no clock is S128.

**A composed run has an instant at 0 at which every part steps once**, in wire order. Ben ruled that one Program on `.demand` has no instant at 0 ([wb-run's decisions](../crates/wb-run/README.md)), and that ruling foresaw this: in the designed camera the lens's `camera` output must reach the scene, whose picture is made in `step`, before any person acts. The other options: step only parts with a wired value input (one more rule to learn), or no step and a picture from `init` (the scene's `init` takes no ports, so its first picture would ignore the lens). **Those would be right** if a composition's first frame never depends on another part.

`wb bench play` on one Program keeps Ben's rule; `wb play` on a workbench has the instant at 0.

### 2.7 Frames and edges

Both workbenches convert along edges: the designed camera's `.edge(<lens>.frame.ahead, <scene>.frame.depth, scale: 0.001)` turns the lens's focus distance in millimeters into the scene's meters, and the survey's rover and tally sit in the site's meters by offsets. **Bench has no frames today**: a port's `f64` carries no unit, and a `vec2` is no point. Whether it should is **Call 1**. The recommendation there, if Ben takes it: `.edge(from:, to:, scale:, offset:)` as in section 1, with `scale` a number or one per axis and `offset` one per axis, the S25x checks carried over, and `"fit"`, `"stretch"` and anchors with stage 3, since they read extents and only stacks of views use them.

### 2.8 The page tree before views exist

`show: Cell`, required once (B005, B006). `Cell` is a kit union, written as a literal at the call:

```
.show(.row([(<share>, <cell>), (<share>, <cell>)]))       // .column the same; a share is a positive number
.show(.tabs([<cell>, <cell>]))
.show(<part>)                                              // the part as its package lays it out
.show(.controls)                                           // a generated view: .editor .diagnostics .controls .params .readouts .traces .state .text
```

A part, or a generated view, written bare in a `Cell` place picks its case: `[arg.name-union]` widened from names to the kit's handle types. Before stage 3 a part is drawn by its `text` hook. **Stage 3 adds** `<part>.view.<view>` and `.stack([…])` with `hits:`, and the page edits a share through a key path ([2.7 of the native design](2026-12-04-bench-native-definitions-design.md)).

| Option | Against |
|---|---|
| **A union literal** | long trees are nested parentheses |
| Nested builders, `Row().cell(<share>, <cell>)` | each item its own call, as a list field's is; but a second chain kind inside one argument, and the JS tree's agents already read literals |

**A nested builder would be right** if the dogfood legs lose their place in a literal tree, or the page's share edits need a call per item to address.

### 2.9 What does not carry over yet

- **Port families of `to` members, `.wireEach`, `.leave`** (S124 to S127): no gallery workbench uses them; parked in [the backlog](backlog.md).
- **A Program holding another Program** (`program()`, `handle()`, `ctx.programs` in a package's Grammar): no gallery package uses one; the workbench's `part` is the only holder. Parked in [the backlog](backlog.md).
- **An input per declared name** (an `each` family: the survey's `ground.in.probe.scout`) **does** carry over, as a new port form: a `step` parameter typed by a map keyed by a name kind the Program declares, `<port>: [<Name>: <T>]` (one value input per name) or `<port>: [<Name>: [<Rec> max <n>]]` (one event input per name). The workbench writes `<part>.in.<port>.<name>`, typed by the Program's own names, and `step` reads the map. This is a MODULES.md rule and goes through the dogfood.
- **Page Controls** (`page.out.<control>`, `.hide`, S102's page cases, S111, S119, S121, S129, S130), **view cells and stacks** (S251's stack case, S405), **tools' views**: stage 3. Until then an unwired event input is fed only from a run's log, addressed `<part>.<input>`.

## 3. The check and the composed record

`wb-workbench` takes the checked files and the built `Workbench` value, and keeps beside it a **composed record**: the parts (each with its Program, package, version, clock and ports), every wire planned as data (both seams, the fields dropped and filled, each conversion along the frame path, the queue bound), the params and their wires, the edges, the clock and the page tree. It runs nothing. It is a Rust struct defined once, with a JSON form for `wb show --json` and later the page; the composed run reads the same struct ("one struct across a seam"). Exposing it to Bench code (a tool's view) waits for a view that needs it.

**A part's own problems stop the workbench's checks**, as in kit/define: the wires are judged once every part builds.

### Codes

| kit/workbench code | In Bench |
|---|---|
| B002, B003, B004, S301 | the checker's own: a duplicate `let`, an unknown handle member (with the nearest), a wrong type. B004's "text where a handle goes" cannot be written |
| B005, B006 | kept: no `.show`; a second `.show` or `.clock` (a builder field's own once rule, [settle.required-missing]) |
| B017 | retired: a file returns nothing; it has `pub let`s |
| B020 | kept: a Program `let` no workbench parts |
| S112 to S118, S122, S123, S128 | kept, same meanings |
| S201 to S208 | kept: the seam comparison, both sides printed, in Bench's type syntax |
| S251 to S257 | kept with edges (Call 1); S251's stack case with stage 3 |
| S102 | split: its address cases become checker codes; its page cases wait for stage 3 |
| S111, S119, S121, S129, S130, S405 | stage 3 |
| S124 to S127 | parked with `to` families |

New codes take the next free numbers; retired ones are not reused.

## 4. `wb check`, `wb play`, `wb show` over a workbench

Top-level verbs, beside `wb bench …` (which stays for one file or one Program):

- **`wb check <file>`**: check, build every part, the composition check; rows as `wb bench check` prints them (`file:line:col CODE message`, `  tip:`), then `checked <file>: …`. A package folder as target comes later.
- **`wb play <file> [<log.json>] [--workbench NAME] [--until T] [--last] [--record FILE] [--json]` / `--replay`**: the composed run. The log is wb-run's format with inputs addressed `<part>.<input>` or `<slider>`; each instant prints one `@ <T>` row with each stepped part's hash, text, outputs and emits, prefixed by the part. Exit codes as `wb bench play`'s.
- **`wb show <file> [--json]`**: parts, ports with their Bench types, wires with their plan (as kit/workbench's `convertText` prints a conversion), params, edges, frames and the clock: the rows `scripts/wb show` prints today, less Controls and views until stage 3.

## 5. Calls for Ben

**Call 1. Frames and units in Bench's types.** Both workbenches convert along edges, and the seams leaf (`D8IzOv`) needs to know what it compares.

- **A (recommended): frames declared in a module, tags on number types.** `frame <F>: <dims>` declares one; `f64 @ <F>` is a quantity, `point2 @ <F>` a position, `vec2 @ <F>` a displacement, `/s` a rate, as kit/seam's kinds. **Inside module code a tag is erased**: `f64 @ <F>` is an `f64` for arithmetic, so the core gains no unit algebra; tags are compared only on ports, by the composition. A point type (`point1`, `point2`, `point3`) is new to Bench.
- B: unit algebra in the core (F#'s units of measure): `f64 @ <F>` times `f64 @ <G>` is checked. Stronger, and a large change to the core for a need that lives at ports.
- C: no frames; a wire converts by a Bench function the file writes (Call 2). Simple, but nothing checks that two parts agree on meters, and stacks of views (stage 3) need frames anyway.

> **Ruled (Ben, 2026-12-05): A, plus a standard `units` module.** Authors declare their own frames (`frame <F>: <dims>`, tags `@ <F>` on number and point types, erased inside module code, compared only on ports); the composer relates two frames by an edge (`scale`, `offset`: data, printed by `wb show`). The kit also ships a small `units` module declaring common frames (`m`, `mm`, `s`, `px`, …), each defined against an SI base, so the edge between two standard units is derived and needs no `.edge` in the file; a package's own frames still take explicit edges. A non-linear conversion (decibels) is a glue package. **Also ruled:** a tag is written only on port types (a `step` parameter, a state's `out` field, a field of a record that travels on a port; an alias such as `type <Focus> = f64 @ mm` keeps it in one place); inside module code `f64 @ <F>` and `f64` are one type. A tagged port wired to an untagged one is refused, with a fix-it to tag the other side or add an edge; two untagged ports connect as today. Passed over: distinct (nominal) records plus glue packages, which would make every conversion a package `wb show` cannot see now that wires do not compute.

**What would make B right:** a package whose bugs are unit bugs inside its own code (a renderer mixing pixels and cells). **C:** if stage 3 places views without frames.

**Call 2. May a wire compute?** The JS kit forbids computing between parts (a merge, a formula) partly because the code would be JavaScript; a Bench lambda on a wire, `.wire(from:, to:, map: (<r>) => <expr>)`, would lower like any Program lambda. Recommended: **not now**. Keep wires as data (rename, constants, frames), so `wb show` can print every wire and a package's ports stay its contract; a rule of the composer's own goes in a small package (the glue finding: three of five tasks needed a package change anyway). **What would make yes right:** composers writing one-line glue packages repeatedly, or Call 1 going to C.

> **Ruled (Ben, 2026-12-05): no**, a wire does not compute, for now.

## 6. Decided here, and passed over

| Decided | Passed over | When the other would be right |
|---|---|---|
| The workbench's name is its `let`'s | a string, `Workbench("<name>")` | never: Programs already work this way |
| Several workbenches per file, picked by `--workbench` | one per file | if 2.2's C is taken |
| A Program `let` names a part; two `let`s of one Program are two parts sharing its params | a copy with fresh params per part | if two parts of one package Program must have separate sliders without writing chains out |
| Builders may not declare `in`, `out`, `frame` fields | handles under one prefix, `<part>.port.<name>` | if a package needs those field names |
| A name crossing a wire is checked on arrival | checked at build time by a shared kind | if names cross between packages often enough to need a shared kind |
| Stage 4's first build is before stage 3's UI | waiting for stage 3 | if the page needs a workbench file before a CLI does |

> **Decided in the spec (session 54):** the reference is [kit/bench/WORKBENCH.md](../kit/bench/WORKBENCH.md) (rule ids `[wb.*]`), with the port per declared name and frames in [MODULES.md](../kit/bench/MODULES.md) (`[port.each*]`, `[frame.*]`); the kit's packages are in `kit/bench/packages/`. Where this doc left a choice open:
>
> - **The reference is its own file**, beside MODULES.md: its reader composes packages and writes no module, and MODULES.md is already 400 lines. Passed over: a section of MODULES.md.
> - **Kit Bench packages live in `kit/bench/packages/<package>/`**, each with a hashed manifest, checked through `kit/bench/packages/check.bench` (no house convention existed). Passed over: a folder per package under `kit/`, which mixes them with the JS modules.
> - **`.edge` takes `from:` and `to:` labels**, as `.wire` does (section 1 had labels, 2.7 had them positional).
> - **`scale:` and `offset:` are lists, `[f64 max 3]`, of one number for every axis or one per axis**, defaulting to `[1.0]` and `[0.0]`: Bench has no number-or-list type, and the gallery uses a per-axis scale (`examples/render`: `scale: [-6, 6]`). Passed over: a bare number for `scale` (no per-axis mirror) and a union with literal widening (a new rule for one field). The dogfood should watch for `scale: <n>`.
> - **The clock's enum is `Pace { display, none }`**, so `.clock(.none)` as written above (checked: `.none` in an enum place is the member).
> - **`Cell`'s splits take their field with its label**: `.row(items: […])`, `.column(items: […])`, `.tabs(items: […])`, as every case outside a builder step does (`[settle.construct]`). Passed over: section 1's `.row([…])`, which needs an exception for one union.
> - **A param wire's `to:` is a union, `Sink`, of an `In` and a slider**, picked by the bare handle as a `Cell` is (2.8's widening of `[arg.name-union]`, extended to `to:`).
> - **A part's `let` needs no `pub`**: in a workbench file any top-level `let` of a language's root builder chain or of a package's Program is a part, and `pub` marks the workbenches. Today's checker makes a Program only of a `pub let` (`[settle.program-def]`), so the handles leaf widens it for workbench files.
> - **Units are `frame <F>: unit` and `frame <F>: unit in <G>(scale: <n>)`**: a unit has no origin and no dims of its own, tags quantities, vectors and rates of any dims and never a point, and only units take `in` (within their module). The units module's list: `m km cm mm um inch px pt`, `s ms us minute hour`, `kg g`, `rad deg`; `px` is the CSS pixel (1/96 in). A package's own frame related to another of its own frames (kit/define's `edges(record)`) is parked.
> - **`point1` to `point3` are written only with a tag** and are `f64`, `vec2`, `vec3` inside module code, so the core gains no type.
> - **A tag may be written on** a `step` port parameter, a state's `out` field, a field of a record a port carries (directly, nested or through an `out` path) and an alias; anywhere else it is refused with a fix-it to delete it.
> - **A port per declared name has no default per input**: `[<Name>: <T>]` inputs are each required, `[<Name>: <T>?]` ones read `none` unwired, and the step writes the fallback (the survey's site: `<port>[<n>] ?? <fallback>`). An output per declared name is not carried.
> - **`<part>.frame.<frame>` also names the units a part's ports use**; an edge between two units of one module, or an offset on an edge into or out of a unit, is S257.
> - **A field handle names a top-level field** of a port's record (`<part>.in.<port>.<field>`); of a port per declared name, the name comes first.
> - **Wires match exactly, both ways** (wb-run's seams, session 53), which corrects 2.3 and 2.4 above: a producer's extra field is refused (S202), not dropped; a consumer's defaulted field the producer lacks is refused, not filled, unless `.set` gives it; a list into a larger `max` is refused (S204); S206 retires, and wb-run's S209 to S212 are new. So the survey's `taken` into the tally's `mark` no longer drops `at`: the tally's fixture input must take it, or kit/seam's leniencies come back as a wire option (backlog).
> - **The stand-ins:** bench-check has no opaque types a module declares, no generic records and no frames, so `kit/bench/packages/workbench/handles.bench` holds one-field records for `Part`, `In`, `Out`, `Frame`, `Field` and `Value`, and `units.bench` holds its units as data with the frames' names and numbers. Both go when the handles leaf builds the real ones.

> **Decided after the dogfood (session 54):** six blind legs wrote the camera, the survey and a typeface from WORKBENCH.md ([the findings](2026-12-06-stage4-dogfood-findings.md)). The design stands; these rulings make it explicit where the legs had to guess:
>
> - **A top-level `param(<int literals>)` stays a `Param<int>`**, and the A007 it causes at a `Param<f64>` field now names the `let` and offers float literals (a suggested fix-it). Passed over: typing the `let` from where it is read, which `[settle.inference-basic]` rules out (a use site never settles a type).
> - **`[wb.part-let]` stands** (a part `let` needs no `pub`); until the handles leaf widens `[settle.program-def]`, A065 offers the `pub` edit and WORKBENCH.md lists the case under "What does not check yet".
> - **An edge's `offset` is where `from`'s origin sits in `to`, and its `scale` is `to`-units per `from`-unit.** A frame's origin is part of its meaning, so `[frame.decl]` now requires each frame's doc comment to state its unit, origin and axes; a quantity crosses an edge by the scale alone, a point by the scale and the offset (2.7).
> - **A wire into a `last <n>` input cannot overflow** (the input drops by its own declaration), so it takes no `overflow:` (S102). Elsewhere `.keepLast` is for the latest state and `.keepFirst` for work done in order (2.4).
> - **A package may not declare a frame named like a unit it imports from `units`** (refused, naming the `use`): `<part>.frame.<frame>` has no qualifier, so one spelling names one frame; only an imported unit is shared. Passed over: allowing it with `<package>.<frame>` qualification (`[pkg.clash]`), which a handle path cannot write.
> - **A part need not be placed in the page tree**; S405 is only a placed part with no `text`, or a cell placed twice.
> - **In a handle path, the name after `<part>.in.<port>.` is the part's own declared name**, never a local or another part's `let`.

> **Decided in the build (session 55, leaf `sm4O4Z`):** bench-check, bench-eval and wb-run's port reading build the handles. Where the build had to choose:
>
> - **`.rename` and `.set` are exported step functions of the built-in `workbench` package**, found with no `use`, over builder fields `renames` and `sets` (no tuple fields): `fn rename(w, from: Field, to: Field)` and `fn set<T>(w, at: Field<T>, value: T)`. `Field<T>` assigns to the erased `Field`; a `Value` takes any constant (a rule of the checker's `assignable`, no core function, so no backend changes). Passed over: tuple builder fields `[(Field, Value)]`, which cannot tie a value's type to its field's.
> - **A handle is a tuple of strings at build time** (`(kind, part, port, name?, field?)`, bench-eval's README): no new `Val` variant, and the composition reads it from the built `Workbench`. Passed over: a typed record per handle (a new core record per kind).
> - **A tag is kept beside its erased type** (`CheckedFile::tags`, keyed by the type's syntax node), so the type rules never see a frame (`[frame.erased]`) and the composition can read each port's tag.
> - **The built-in packages are the kit's files** (`include_str!` of `kit/bench/packages/<name>/<name>.bench`); a host's package of that name with other text is A078, and the kit's own folder (identical text) is no finding.
> - **A bare part, handle or slider picks its union's case by the one single-field case whose type takes it** (`Cell::part`, `Sink::port`, `Sink::real` and `Sink::count`), item by item inside a tuple; two cases that both take it would be left to the ordinary mismatch.
> - **`<port>[<n>]` of a port per declared name never fails** (the `MapKnown` read of a `step` parameter keyed by a name kind the Program declares), which retires the `?? <fallback>` the survey's `site` fixture needed; the fixture changed with it.
> - **Frames named by a part** are the frames its package declares and the frames its package's files import (a unit imported from `units`, or a frame of another package).

> **Decided in the build (session 55, leaf `3UM9Wl`):** `crates/wb-workbench` ([its README](../crates/wb-workbench/README.md)) builds the composition check and the composed record. Where the build had to choose:
>
> - **One struct, `Composed`, with a JSON form** (`to_json`, `to_text`); the composed run reads the struct, `wb show --json` prints the text. Reading it back is not built.
> - **A frame no port uses may still be named and joined by an edge**: WORKBENCH.md's handle table says "a frame the part's language declares", and the survey fixture's frames are declared and untagged. Passed over: refusing such an edge (the review note of 3f837d40), which would refuse the survey. It would be right if an edge to an unused frame were a likelier typo than a package that tags later.
> - **`.rename` and `.set` are judged by direction** (the field handle type has none): a rename written input first and a set on an output's field are S205 and S207. Passed over: two field handle types, `Field` of an input and of an output, which would move the check into the checker and double the kit's handle types for one rule.
> - **B005 and B006 are the builder's own count rules** (A064, "never called" and "called 2 times"), not composition codes; the table says so.
> - **`audio` is a member of `Pace`** so that S122 can be written and tested. Passed over: leaving S122 with no way to reach it.
> - **A qualified `use "units"` lists its units under their bare spelling** in `<part>.frame.<frame>`, and a frame named like one is A077 (leaf `eELwO6`). Passed over: allowing the clash and naming the frame qualified, which a handle path cannot write.
> - **Three small additions to bench-eval** (`Program::hook_of`, `site_span`, `program_decl`): a workbench holds several languages, so `hook` finds the wrong `clock`; sites are what put a finding at its step.

> **Decided in the build (session 56, leaf `8PaaPx`):** wb-run's `WorkbenchRun` plays the composed record ([wb-run's README](../crates/wb-run/README.md), "The composed run"). Where the build had to choose:
>
> - **The composed record moved into wb-run** (`wb_run::composed`, re-exported by wb-workbench), since wb-workbench depends on wb-run and the run reads the struct: still one struct. Passed over: the run in wb-workbench (the leaf puts it in wb-run) and a twin plan struct in wb-run.
> - **Each part is a `Run` of its own `let`**, and the composed run carries the wires between them: the part runs keep every one-Program rule (queues, `last`, case limits, defaults read live, params, hashes), and a part's run steps at 0 only when the composed run says so, which keeps Ben's no-instant-at-0 rule for one Program. Passed over: a second scheduler over the engines, which would copy those rules.
> - **What crosses a wire is JSON** carried as kit/run's `carry.js` does, then read by the consumer's own reader, which checks a name field against the consumer's names (`[wb.name-on-arrival]`): a refused delivery is dropped with an N012 note naming the wire. Passed over: `seam::convert`, which renames and sets nothing.
> - **A delayed wire and a param wire deliver a millisecond after the instant** (or at a clocked part's next instant, if sooner), so a demand consumer steps then: in the camera, the lens takes a tap's focus request 1 ms after it and the scene its new camera in the same instant. Passed over: kit/run's next instant, which in a run of demand parts waits for the next input (its N014). It follows Ben's ruling for records past a max.
> - **An overflow policy keeps what one step takes**: deliveries wait in the composed run until the consumer runs; past its input's limit `.keepLast` drops the oldest, `.keepFirst` the newest. Without a policy records wait (MODULES.md).
> - **A display-driven composed run is not built** (N022); `.display` runs headless on the nominal grid. Rebuilds and frames in a composed log are N011.
> - **Each part's `Rng` seed** is the run's seed XOR the FNV-1a hash of the part's name.

## 7. Order

The JS path stays until the gallery's packages are Bench (the native design's section 6), so the Rust check is compared with kit/workbench on the same compositions by the composed record, not by a shadow run of one file in both languages: a JS workbench file and its Bench rewrite are two files. The designed camera and the survey cannot run whole in Bench until Lens Bench, the scene, the site, the rover and the tally are Bench packages (leaf `lens` and the gallery rewrite), so the build's tests use **fixture packages with those packages' port surfaces**: a lens part with the `camera` value output, a scene part with the `lens` value input and the `focusRequest` event output, and a site, rover and tally with the survey's wires. The real compositions replace the fixtures when their packages are ported.

## Proposed leaves

Not imported. They would replace `s1wyR6`'s build part (its criterion `AY2`), under `pYWHkX`; `s1wyR6` keeps the design part this doc closes.

```yaml
tasks:
  - title: 'Decide: frames and units in Bench types (Call 1)'
    ref: frames-call
    labels: [decision]
    desc: |
      Why: the designed camera (mm into m) and the survey (rover and tally placed in the site's meters) convert along edges, and Bench ports carry no unit. The seams leaf (D8IzOv) and the composition check both wait on what a port's type says about frames.

      Options (project/2026-12-05-workbench-files-in-bench-design.md, section 5, Call 1): A, frames declared in a module and tags on number types, erased inside module code and compared only on ports (recommended); B, unit algebra in the core; C, no frames, a wire converts by a Bench function (with Call 2).

      Ben's call. Record the ruling in the design doc as a marked block and in kit/bench/MODULES.md's rulings.
    criteria:
      - Ben's ruling on Call 1, and on Call 2, is recorded in the design doc and MODULES.md
  - title: 'Spec: workbench files in Bench'
    ref: spec
    blockedBy: [frames-call]
    desc: |
      Why: agents write workbench files from the reference, so the rules need ids and placeholder syntax before the checker is built, and a dogfood before they freeze.

      What: a reference for workbench files (a WORKBENCH.md beside kit/bench/MODULES.md, or a section of it), with a rule id each: the file (section 1 of project/2026-12-05-workbench-files-in-bench-design.md), parts and handles (2.2, 2.3), wires and their steps (2.4), params and param wires (2.5), the clock and the instant at 0 (2.6), edges (2.7, per Ben's Call 1), the page tree before stage 3 (2.8), the event and value port per declared name (2.9) as a MODULES.md port rule, and the codes table (section 3). The kit module `workbench` itself (records, unions, the builder) written in Bench and checking under bench-check, minus the native hook.

      Honor: placeholders, never made-up names (agents copy examples); no string names a port, field or frame; serve the designed camera and the survey; no founding example's set as a floor. Add the parked items to project/backlog.md if not there.

      Out of scope: page Controls, views, stacks, extent words (stage 3).
    criteria:
      - Every rule has an id and a placeholder snippet, and the codes table lists each kit/workbench code as kept, changed, retired or stage 3
      - The workbench module checks clean with wb bench check
  - title: 'Dogfood: blind legs write the designed camera and the survey as Bench workbench files'
    ref: dogfood
    blockedBy: [spec]
    desc: |
      Why: the dogfood ruling (AGENTS.md): a design agents use is tried by fresh agents before it is frozen and built.

      What: Sonnet and Haiku legs (never Opus), each given kit/bench/START.md, API.md, MODULES.md, the new workbench reference, the fixture packages' modules (their port surfaces), a task and a checker script where one exists. Tasks: the designed camera (lens into scene, a delayed focus request back, mm into m); the survey (three packages, a rename, an input per declared name, offsets); one non-game task of the legs' choosing from the gallery. Gang with any other dogfood due (batch-dogfood rule). Findings in a dated doc; change the design, then the spec.

      Read the legs as design research: a guess is friction in our context, not a spec.
    criteria:
      - A dated findings doc records each leg's difficulty, guesses and what changed in the design and spec
  - title: 'bench-check: the workbench builder, parts and typed handles'
    ref: handles
    blockedBy: [dogfood]
    desc: |
      Why: a workbench file is checked like any Bench file; the handles are what make ports, fields and frames typed rather than strings.

      What: in bench-check (and bench-eval for building): the built-in `workbench` package; `Part`, `In`, `Out`, `Frame`, `Field<T>` as kit types made only from a Program value; `<part>.in.<port>`, `.out.<port>`, `.in.<case>`, `.in.<port>.<name>`, `.frame.<frame>`, a port's `.<field>`, resolved from the part's language with the nearest name on a miss; a Program `let` names its part; B020 (a Program `let` no workbench parts); builders may not declare `in`, `out` or `frame` fields; the port per declared name (the spec's MODULES.md rule) in wb-run's port reading too; a bare part or generated view picks its `Cell` case. Per-rule ok/bad tests marked as bench-check's coverage tests read them.

      Seams: bench-check, bench-eval, wb-run's port reading. Others work in crates/wb-run, bench-ir and bench-lir at once: keep changes there small and say so.
    criteria:
      - Each new rule has an ok and a bad test, shown by the coverage test
      - The fixture workbench files for the designed camera and the survey check clean, and a misspelled port, field or frame is refused with the nearest
  - title: 'wb-workbench: the composition check and the composed record'
    ref: check
    blockedBy: [handles, D8IzOv]
    desc: |
      Why: wires are planned as data before anything runs; the composed record is what the run, `wb show` and later the page read.

      What: crates/wb-workbench: from the built Workbench value, the composed record (one Rust struct with a JSON form) and the plan; the kept codes of the design doc's section 3 (S112 to S118, S122, S123, S128, S201 to S208, S25x for scale and offset edges, B005, B006, B020), each with kit/workbench's meaning; seams compared through D8IzOv's structural compare and frame math; queue bounds from per-step maxes; diagnostics at the step that caused them. kit/workbench's tests' cases become goldens where the meaning carries over; list the ones that do not, and why.

      Honor: the check runs nothing; a part's own problems stop the workbench's checks; one struct for the composed record, shared with the run (no twin).

      Out of scope: page Controls, views, stacks, extent words (stage 3); `to` families.
    criteria:
      - Each kept code has a test on a Bench fixture, and the goldens from kit/workbench's cases pass
      - The designed-camera and survey fixtures compose, and their composed records match a reviewed golden
  - title: 'wb-run: the composed run'
    ref: run
    blockedBy: [check]
    desc: |
      Why: `wb play` and later the page run a workbench, not one Program.

      What: in crates/wb-run, a run over the composed record: every part's clock under the workbench's `.display` or `.none`; the instant at 0 at which every part steps once (design doc 2.6; one Program alone keeps Ben's no-instant-at-0 rule); parts in wire order within an instant; values and records crossing wires with renames, constants, defaults and frame conversions; `delay`; overflow; param wires between instants; a name field checked on arrival; a log addressed `<part>.<input>` and `<slider>`; a hash per part per instant, and replay. Coordinate with D8IzOv, which may already hold crossing a wire.

      Honor: kit/run's invariants as wb-run's README tables them; a run is a pure function of the record, params and log.
    criteria:
      - A seeded run of each fixture replays with the same hashes, natively and in wasm
      - The designed-camera fixture's scene reads the lens's camera output at instant 0, converted mm to m, shown by a test
  - title: 'wb-commands: wb check, wb play and wb show over a workbench file'
    ref: cli
    blockedBy: [run]
    desc: |
      Why: the CLI is how agents and tests see a composition before the page has one; it carries s1wyR6's criterion AY2.

      What: top-level `wb check`, `wb play`, `wb show` over a workbench file (design doc section 4), rows as scripts/wb prints them today where they apply, exit codes as the house table and `wb bench play`'s; `--workbench` when a file holds several; help per verb with an example (project/agents/cli-design.md). README rows for each verb.
    criteria:
      - wb check, play and show run on a two-package Bench workbench (the designed-camera fixture) and on the survey fixture, shown by CLI tests
  - title: 'The workbench page: Controls, view cells and stacks'
    ref: page
    blockedBy: [cli, Apu7z9]
    desc: |
      Why: stage 3's UI declarations give the page its Controls and views; the workbench then wires and places them.

      What: `page.out.<control>`, `.hide`, keys (S111, S119, S121, S129, S130, S102's page cases), `<part>.view.<view>` cells, `.stack` with `hits` and placement by frames (S251, S405), the extent words `fit`, `stretch` and anchors, and the page's share edits through key paths. Detail this leaf when wb-ui lands.
    criteria:
      - The designed camera and the survey run in the Rust page with their kit/workbench layouts, shown by screenshots
```

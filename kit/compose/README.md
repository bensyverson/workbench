# kit/compose: the glue program

Composes parts, each a Program built by its own package's Grammar, into one workbench ([the seams draft](../../project/2026-11-25-seams-draft.md), "The glue program", as ruled 2026-11-26). The composer owns every fact that spans two parts: which output feeds which input, and how one part's frame relates to another's. kit/compose checks each wire field by field, plans each conversion through the frame graph as data, and names both sides when something is wrong. It runs nothing: [kit/run](../run/README.md) runs the composed record; given the parts' runtimes, it sizes each reliable Event queue (S116). It draws nothing: a package shows its state with a view, and the glue places the views (`.show`). No Node built-ins.

```js
import { compose } from "kit/compose";
import { <grammar> } from "<package>";      // a package, by its name: the host resolves it to the package's Grammar
import { <grammar> } from "<package>";

export default ($) => {
  const <part> = <grammar>("<part>").<slot>(<arguments>);
  const <part> = <grammar>("<part>").<slot>(<arguments>);
  return compose("<name>")
    .part(<part>).part(<part>)
    .frame(<part>.frame.<frame>, <part>.frame.<frame>, "fit")   // or { scale: <n>, offset: <n> }, or { scale: <n>, anchor: "center" }
    .wire(<part>.out.<output>, <part>.in.<input>)                // options: { rename: { <field>: "<field>" }, set: { <field>: <value> }, delay: true }
    .wireEach(<part>.out.<family>)                               // a `to` family: each member to the input it names ("Port families")
    .show(<part>);                                               // or a layout of views: .show(stack(<part>.view.<view>, <part>.view.<view>))
};
```

## API

| Export | Does |
|---|---|
| `compose(name)` | a composition; `name` is lowercase letters, digits and `-` (S102). A part's own name has no dot (S102), since a dot separates a part from its output, input or Control (`<part>.out.x`, `<part>.<control>`) |
| `.part(builder)` | adds a part: any builder of a Program's chain. Its root's opening name is the part's name, unique (S101) |
| `.frame(a, b, edge \| "fit")` | relates a frame of one part to a frame of another: `{ scale, offset }` (a number for every axis, or one per axis: a point `p` in a is `p × scale + offset` in b), `{ scale, anchor, offset? }` (an anchored edge: the kit computes the offset from the two extents, "An anchored edge", below), or `"fit"` (a's extent into b's, one scale, centered) |
| `.wireEach(family, options?)`, `.leave(member)` | the wires of a whole `to` family, and a member that goes nowhere on purpose ("Port families", below) |
| `.wire(out, in, options?)` | an output handle to an input handle. `rename: { producerField: "consumerField" }` renames record fields, as data; `set: { consumerField: <value> }` is a wire constant (below); `delay: true` makes the consumer read the previous instant's snapshot, which breaks a cycle (on an Event wire the consumer takes only records stamped before its instant: one pushed at an instant where the consumer also steps waits for its next step, one pushed between its steps arrives as without it, and there is no delay of a stated length); `overflow: "keepLast" \| "keepFirst"` (an Event wire only) lets the wire drop what a consumer step cannot take (below). A rename reaches the records of an Event, of a record value and of a `list<{ … }, n>` value. `.wire(out, <part>.param.<name>)`, with no options, is a param wire (below) |
| `.clock(source)` | the run's clock source, what moves workbench time: `"display"` (a display's frames, each one logged; what a glue that makes no `.clock` call has) or `"none"` (no clock: the run makes its instant at 0 and then steps only when an input arrives, for a workbench with nothing to animate). Called at most once; anything else is S122 (`"audio"` is designed and not built, and is refused by name), and `"none"` beside a part that must tick is S123 ("The clock source", below). The values are `CLOCKS`, and the default `CLOCK_DEFAULT` |
| `.show(<part>)` | the part the page shows, or `.show(<layout>)`: web views in tabs, splits and stacks ("Layout", below). One thing, once. An output, no argument, or more than one argument is S102, and the fix says how several parts' pictures become one: each a view its package declares, stacked, `.show(stack(<part>.view.<view>, <part>.view.<view>))` |
| `.check(options?)` | every diagnostic at once: the S codes below, and a part's own (B, L, D) prefixed `part '<name>' (<dialect>): `, its warnings as warnings (**corrected 2026-11-26**, review M1, leaf `1Bfx8t`: until then only a part's errors were kept, so a part's B or L warnings, a preset's included, never reached the page) |
| `.build(options?)` | the composed record, or throws `ComposeError` (its `diagnostics`, and a message printed as below) when any diagnostic is an error; a warning (S206, S118, S116 with a policy or on a page wire) does not stop a build |
| `.plan(options?)` | each checked wire as text: `level.out.picked → fx.in.burst: at: maze.cell → particles.px, point, ×32 +[16, 48]`, then, for each `"fit"` or anchored step on the path, where its numbers came from: ` (fit at line 5: [-0.5, -0.5]..[9.5, 7.5] in [0, 0]..[320, 320])` |
| `formatDiagnostic(d, base?)` | a diagnostic as the draft prints it (below), its file with no line when it has no `loc`; `base` drops the glue's folder from the file |
| `scanGlue(text, packages, path?)` | a glue's text, from its syntax tree: its imports by kit/package's `scanImports` (`"kit/compose"`, `"kit/define"` and the package names only, no dynamic import; K007 otherwise), and S301 at the line of any test or comparison of a handle (by shape; see the S301 notes) |
| `rewriteGlue(text, urls, path?)` | a glue's text with each import's specifier replaced by its URL, code keeping its line and column (`urls`: `kit/compose`, `kit/define` and each package's name, to its Grammar entry's URL): `{ text, diagnostics }`, `text` null with what `scanGlue` refuses; throws when `urls` lacks a name the glue may import (the host's mistake). Importing the text is the host's: the kit holds no dynamic import |
| `callGlue(exported, path?)` | calls an imported glue's default export with the glue's `$`: `{ composition, diagnostics }`. A build-time read of `$` is S104 (below), even when the glue catches it; an export that is not a function, throws, or returns something other than a composition is S103; a thrown error carrying kit diagnostics (`diagnostics`) or a kit code (`code`, a handle's S301) keeps them |
| `replan(composed, framesOf)` | a composed record's conversions planned again for the parts' frames in force (`framesOf(part)`: each frame's dims, its extents and the Dialect's edges for the record now in force): `{ ok, convert, frames, edges }`, or `{ ok: false, diagnostics }` (S251, S253, S254, S256). kit/run calls it after a rebuild ("An anchored edge", below) |
| `planOf(kind, edge)`, `ANCHORS` | a conversion's numbers for an edge, by kind (shared with kit/run); the three anchor words |
| `page`, `PAGE`, `pageRuntimeFor(controls)` | the page part (below): its builder (`page.out.<control>`, an open handle judged against the parts' declared Controls), its name, and its sizing runtime, made from each Control's `perFrame`. The name `page` is the built-in page's: no Dialect (kit/define's D007) or package (a manifest's K002) may take it, so a part of a Dialect named `page` is always the built-in one. A part of any other Dialect may be named `page`, and is listed and stepped like any other; it cannot be composed with the built-in page (S101), and its wires make no view's Control playable |
| `queueProblems`, `stepsIn`, `catchUpOf`, `CATCH_UP`, `NOMINAL_FRAME`, `MIN_FRAME` | the queue bound (below), shared with [kit/run](../run/README.md) |
| `COMPOSE_CODES`, `ComposeError`, `isComposition`, `GLUE_SPECIFIERS` | |

**Loading a glue** ([`glue-load.js`](glue-load.js); review M2 and M4.4, leaf `1Bfx8t`). `rewriteGlue`, then the host's import, then `callGlue`: the page host used to rewrite the imports itself, call the export with `Object.freeze({})`, and turn a thrown error's code into its own, so a glue that read `$.n` at build time built its part with `undefined` and nothing said so. A glue has no params ("Each part keeps its own params; there is no glue-level `$`", below), so its `$` refuses every read. Answering a read with a part's declared param instead (one `$` over several parts' params, recorded as reads so kit/run could rebuild a glue part, issue `aRnKm8`) was not built: kit/define's `run` builds one Program, and which part a glue's `$.n` names is a design question.

`options` is `{ packages?, build?, runtimes?, catchUp? }`: `packages` gives each part's version (kit/package's `loadPackage` results, or `{ name, version }`, matched by Dialect, then by name); `build` is the `BuildOptions` each part is built with (its module scope); `runtimes` (kit/define's `defineRuntime` results, matched by Dialect name) turns on the queue bound below; `catchUp` is the most workbench time one display frame may cover (seconds, default 1/15).

**The composed record** is `{ name, clock, viewControls, parts: [{ name, dialect, version, record }], wires: [{ from, to, fromMember?, toMember?, convert, rename, delay, overflow?, dropped, fill?, set?, delivery }], frames: [{ from, to, line, given, edge }], show, layout? }`; `clock` is the run's clock source and `viewControls` the Controls each view may play, two decisions a player of the record reads here and does not make for itself ("The clock source" and "What a view may play", below); `frames` holds each glue `.frame` call that planned, in glue order (below, "An anchored edge"), which kit/run plans again after a rebuild; `show` is the shown part's name (null under a glue's layout) and `layout` the tree of views the page shows ("Layout", below); a wired page is a part like any other (`{ name: "page", dialect: "page" }`), which kit/run never steps. The record holds no picture field: until 2026-11-29 (leaf `62chBm`) a part entry could carry `layer` or `pointer` and the record `view` and a renderer's limits, and kit/run now refuses a record whose part entry carries `layer` (N007). Each `convert` entry is `{ field, kind, rate?, from, to, fromId, toId, scale, offset }` (`from` and `to` are the frames as messages print them, `<dialect>.<frame>`; `fromId` and `toId` are their ids in the frame graph, `<part>.<frame>` or `s`, which `replan` reads, since a Dialect's name may hold a dot): a point by scale and offset per axis, a vector (or a rate of one) by scale per axis with a zero offset, a quantity by one magnitude; a `point1` (a 1-D position) by one scale and one offset. A conversion's `field` is the consumer's name for the leaf, after the rename (rename applies first): `[].at` for a list's items' `at`. `dropped` lists the producer's record fields the consumer does not take; `fill` (only when there is one) gives each field the producer's record lacks and the consumer's Event input declares a default for (`<field>: <type> = <value>`, [kit/define](../define/README.md)), with that default: the run adds it to every record after the conversions, since it is already in the consumer's frame, and never computes a value (the plan says `fills <field> = <value>`); `set` (only when there is one) is the wire constant, given the same way (the plan says `sets <field> = <value>`); a param wire's `to` is `<part>.param.<name>`, with no conversions and no `delivery` (the plan says `sets the param between instants`); `delivery` is the consumer's (`"reliable"` or `{ keepLast: n }`) for an Event wire.

**A wire constant** (ruled 2026-11-26, leaf `8JTaDq`): `{ set: { <field>: <value> } }` sets fields of the consumer's record, as data. Each value is a literal (a number, `true` or `false`, a string, or a list of these; else S102), checked against the consumer field's seam, and each field must be one the consumer's Event record or record value takes and the producer's record (after any rename) does not send: a set never overrides (S208). A field the consumer does not take, a value that does not fit, or a set on a wire with no record or into a list's items is S207. The rest of the consumer's record is compared as usual, so a set field needs no default. kit/run gives each record the set fields after the conversions, as it gives a fill ([kit/run](../run/README.md)).

**A param wire** (ruled 2026-11-26, leaf `x3iG6D`; [`param-wires.js`](param-wires.js)): `.wire(<part>.out.<port>, <part>.param.<name>)` sets a param of another part from a value output. A builder's `.param.<name>` is the handle of a param its Program declares (kit/define; where the Grammar's param slot is itself named `param`, the slot's method answers the handles too). The output's seam is compared with the seam the param's declaration gives: `f64` for a number, `bool`, `str`, or the enum of its `options` for a string (an Event output, another kind, a tagged value, or an enum the options do not cover is S201, S252 or S203). Bounds (`min`, `max`) are not in a seam, so kit/run checks each value as it applies it (N008). A param wire takes no options (S102) and one per param (S112); an unknown param is S111. kit/run applies it between instants, only when the value changes, as a logged `param` input, so the part rebuilds when build-time code reads the param, and replay and `why` see it. Because it applies between instants it orders nothing within one: a loop through a param wire and an ordinary wire is no cycle (no S115), since the ordinary wire's consumer steps between two rebuilds. A param wire from the part's own output, or a loop of param wires alone, is S117: a rebuild runs init, which can change the output that sets the param again with no step between. Given the runtimes, a param wire whose producer steps at a rate (a tick or frame clock) is S118, a warning: each change rebuilds. A host bridge (the host reading an output and logging a param input) stays possible, but nothing checks it.

**Bare package names.** A glue program imports its packages by name (`import { maze } from "maze"`). kit/compose does not resolve them: `scanGlue` refuses anything else before the glue runs, and the host maps each name to the Grammar entry of the package it loaded with kit/package (`loadPackage`; the manifest's `entry.grammar`). In Node that is a module hook (scripts/seams-trial does it); in the page it is the same blob URLs `rewriteSpecifiers` makes.

## Port families

A Dialect may declare a port with members (kit/define; [API.md](../API.md) ▸ Seams, "Port families"): `each`, one member per name the Program declares, or `to`, one Event output per input of a held Program that the holder names. A member's handle is a wire's end like any port:

```js
return compose("<name>")
  .part(<part>).part(<holder>).part(<part2>)
  .wire(<holder>.out.<family>.<part>.<input>, <part>.in.<input>)       // a `to` member, to the input it names
  .wire(<holder>.out.<family>.<part>.<input2>, <part2>.in.<input>)     // or to any input that fits
  .wire(<part2>.out.<output>, <holder>.in.<family2>.<name>)            // into a member of an input family
  .wireEach(<holder>.out.<family>, { <wire options> })                // every member no .wire starts from and no .leave names
  .leave(<holder>.out.<family>.<part2>.<input>);                       // this one goes nowhere, on purpose
```

- **Each member is a port of its own** to every check: its own queue, S112, S113 for a required member of an input family that no wire feeds, S116 against the runtime's max for the family (per member), a rename and S2xx against its own seam. A `to` member's seam is the whole seam of the input it names.
- **`.wireEach(<family>, <options>?)` is exactly** `.wire(<member>, <the input it names>, <options>)` for each member that no `.wire` starts from and no `.leave` names; the plan prints each. It takes a `to` family only (B004 otherwise), is called once per family (S102), and wires nothing of a family with no member (S127, a warning).
- **`.leave(<member>)`** takes a member of a `to` family (S125 otherwise; B004 for a family). A member both wired and left is S124.
- **A `to` member no line covers is S126, a warning** (ruled): it names the member and the three lines that would cover it. The composition builds and runs, and nothing is delivered from that member.
- **The order of `.wire`, `.wireEach` and `.leave` does not matter**: the expanded wires follow the written ones in the record, in the families' member order.
- **Every Program a member names is a part** (the same value, handed to `.part`), else B003. A Program held by a part and also a part is built once.
- **A family is not a port** (B004 where a port or a frame is taken), and a member the family lacks is B003 with the members it has.
- **In the composed record** a member wire is an ordinary wire whose `from` or `to` is `<part>.<side>.<port>.<member>`, with `fromMember` or `toMember`, `{ port, member }`: a member's name may hold dots, and kit/run reads the runtime's max under `port`.
- **A `declared` output** wired to a value input is read from the producer's record with no step of it, so such a wire orders nothing within an instant (no loop through one is S115) and, into a param, is no S118.

The decisions are functions of data ([`members.js`](members.js): a family's members and the names the calls hold), so whatever checks a composing Program can call them; [`ends.js`](ends.js) reads the handles (with `handleInfo`: a family answers any other name as a member) and turns the answers into diagnostics and wires.

## Invariants

- **Each part is a whole Program**, built, checked and lowered by its own Grammar as if it stood alone. A part that does not build stops there with its own diagnostics, and its wires are not judged.
- **Every S diagnostic about a wire or an edge carries both sides** as `from` and `to`: `{ part, dialect, version, port | frame, seam | dims }`, or, for a name the part lacks (S111), what it `has`. S101 carries the two parts. S113 (a required input nobody wires) has only the consumer, and S301 (a handle read as a value) only the handle: neither has a second side.
- **The frame graph** holds each part's frames as `<part>.<frame>` (two parts' frames never unify by name), the kit's `s` once for every part, each Dialect's own `edges(record)`, then the glue's `.frame` calls in order, a `"fit"` or anchored one computed from the two extents for the built records. A second path between two frames must agree with the first (S253). Each tagged leaf of a wire converts along the path between its frames, by kind. The graph is a function of the records: kit/run builds it again after a rebuild (`replan`).
- **Renames are data.** The glue has no lambdas. A rename names producer fields and consumer fields; a refused rename is one mistake, so that wire is not compared further.
- **Cycles.** A loop of wires is S115 unless one wire in it is `{ delay: true }`. Glue line order never decides it: the loop is found from the parts and wires, named from the part added first, and parallel wires between two parts are ordered by their port names. Delaying one of several parallel wires leaves the loop, so the fix names every wire of a hop (all the wires from one part to the next) to delay.
- **One wire per input** (S112); a part wired to itself is S114 (a cycle inside a part is its Dialect's business). Each part keeps its own params; there is no glue-level `$`.
- **A wire never computes.** A wire constant is literal data, and a param wire carries the output's value as it is.
- **S301 is a trap, a throw and a scan.** A handle read as a number or a string at build time (`level.out.player * 2`, a template, an ordering comparison) records the read on its Program, and the check reports it at that line. A handle read for a property it does not define (`level.out.picked.y`) throws S301 at once, because it would otherwise read as `undefined` and a test of it would take a branch silently; the properties the kit reads (`part`, `side`, `name`, `known`, `seam`, `dims`, ...), `then`, symbols and the Object.prototype members still work. A handle tested as a condition cannot be trapped (an object is always truthy), so `scanGlue` finds it in the glue's text: a member chain ending `.out.X`, `.in.X` or `.frame.X` (or going on past `.out.X` or `.in.X`, as a family member's does) in the test of an `if`, `while`, `for` or `?:`, the operand of `!` or `typeof`, the left operand of `&&`, `||` or `??`, the right operand of one of those only when the logical is itself in a test position (`const h = flag && level.out.picked` selects a handle and is fine), or either side of `===`, `!==`, `==`, `!=`, `in` or `instanceof` (`h !== undefined` and `h == null` hide the same mistake), the `switch` discriminant or a `case` value, and a comparison operand that may be a handle through a logical, a ternary's arms or a sequence's last value (`(flag && h) === 1`); a sequence or ternary in a test position is read through the same way (`(0, h) ? …`). Each report carries the handle chain's own line.
- **The S301 scan works by shape, so it has limits.** It misses a handle that was first aliased (`const h = a.out.x; if (h) {}`), destructured (`const { x } = a.out`) or passed to a helper that tests it. It also flags any chain of that shape, so an ordinary object with `in`, `out` or `frame` keys (`config.in.length`) is a false positive; rename the key.

**The page** ([`page.js`](page.js); Ben's ruling 5, 2026-11-26; declared Controls, 2026-11-27) is a built-in part whose Event outputs are the composed parts' declared Controls (kit/define's `defineUI`, `controls`): the kit knows no Control of its own. Each part's UI is read from the options' `packages` (kit/package's `loadPackage` results, or any entry with a `ui`), matched by Dialect, and `page.out.<control>` resolves to that Control's record seam; a name no part's UI declares is S111, listing the page's Controls, and, when the packages carry no UI, saying to pass the loaded packages. A glue wires one like any output, `.wire(page.out.<control>, <part>.in.<input>)`, with the usual seam, rename and S checks; a wire from the page adds it as a part, so no `.part(page)` is needed (one is allowed). **A keyed Control (`each`) or one with `to` is its part's own** (part-qualified Controls, Ben's ruling of 2026-11-27, leaf `ZNpW0f`): its instances come from its own part's record and its target is an address in its own part's Program, so it means nothing for another part. The page names it `<part>.<control>`, as a part's image is `<part>.<image>` (`scopedName`), always, so a second instance renames nothing. A glue's `page.out.<control>` into a part that declares it scoped resolves to that part's own (`pageControlFor`), which wins over a shared Control of the same name (that one then reaches only the parts that share it, so `page.out.gain` into a synth with a scoped `gain` and a mixer with a shared one wires each its own), so a glue that plays one instance plays two with nothing extra: `.wire(page.out.ratio, lead.in.ratio).wire(page.out.ratio, bass.in.ratio)` wires `page.out.lead.ratio` and `page.out.bass.ratio`. Into a part that does not declare it, the unqualified name is S111, listing the page names; `page.out["<part>.<control>"]` names one outright (to feed another part from one synth's knobs). Every other Control is shared by name: two parts' equal declarations (canonical data) are one Control the glue may wire to both, and differing ones are S119. A scoped Control never clashes with another scoped one or a shared one of its name: the two are different page names, and a glue's `page.out.<name>` picks by consumer as above. S120 warns of a declared Control whose input nothing wires; S121 of two Controls binding one key code (the first declared takes it). The composed page entry gains `controls: { <page name>: { kind, seam, records, perFrame, latency?, keyed?, part?, control?, decl } }` (`part` and `control`, the owner and its declared name, on a scoped one only) (the declaration as data, its functions left out), which kit/run checks page inputs against and a host builds its forms and key maps from. It has no frames, no inputs and no step: kit/run delivers each page input in the log to every wire from that Control at the input's own stamp. For S116 it is a frame part that sends each Control's `perFrame` records a display frame (`pageRuntimeFor`); its warning on a page wire says what happens past the consumer's max: a state Control **folds** (the first max − 1 in order, then the latest), a delta one (`triggers`) **carries over** (the rest wait for the next steps, none dropped). `callGlue(exported, path, { args })` builds a glue's parts with argument overrides (kit/define's `run`, `args`), for a Grip's preview inside a glue: the overrides are in force while the glue's function runs, and each part's builder puts a value in as it makes the call the address names, so the part is built as if the glue's text held the value (kit/define's README, "Argument overrides and sites"). Only a part the function itself makes takes them.

> **Corrected 2026-11-27 (declared Controls, leaf `FhnOhO`):** this paragraph described `PAGE_CONTROLS`, the DMG host's pad and four buttons, fixed in the kit, sized at `PAGE_CHANGES_PER_FRAME` (2) per control; both retired, with `pageInputProblem` and the `pageRuntime` constant.

**An overflow policy** (Ben's ruling 7, 2026-11-26): `{ overflow: "keepLast" | "keepFirst" }` on an Event wire turns its S116 into a warning that names the policy (the fix: raise the max and remove the policy if every record matters). At run time each consumer step takes at most the consumer's max, the newest or the first, and drops the rest, counted in `stats().overflow` and noted once per wire (kit/run). The consumer's max never changes, and a wire that cannot overflow is unchanged. A policy on a page wire replaces its default fold ("The page", above), and its S116 warning says so: keepFirst can then drop the final release and leave a button down. A policy on a value wire, or one that is neither, is S102. The plan says `overflow keepLast`.

**No picture on a wire** (Ben's ruling of 2026-11-29: no kit picture vocabulary; leaf `62chBm`). What crosses a seam between packages is data, never a picture: a wire carries values and Events, and each package draws its own state in a view its UI declares (kit/define, "Views"). Several parts' pictures become one as stacked views ("Layout", below), placed by the frame graph. A Dialect declares no picture port: kit/define refuses the seam that once named one (D025, whose tip says to declare a view), so every port a wire joins is a value or an Event. A part's seams are the Dialect's as declared, and a frame's edges and anchors serve every point, vector and quantity on a wire, and a stack.

**Queue bounds** ([`queues.js`](queues.js); the clocks draft's queue ruling). Queues live in workbench time, so their length depends only on rates and per-step maximums, as in synchronous dataflow. With the runtimes, each reliable Event wire's bound is the producer's per-step max (its runtime's `events.out`) times the most producer steps one consumer step can see: for a tick consumer, in a window of its period (a tick producer's `ceil(period_c / period_p)`); for a frame consumer, in a window of the catch-up cap; a demand consumer is woken by the Event, so one producer step. A frame producer counts as stepping at most every 1/240 s, except into a frame consumer: the two step on the same frames, so one producer step. A demand producer counts at most once per instant: the distinct instants of the tick clocks (where two tick clocks meet, one instant; exact while their combined pattern repeats within 100,000 steps, an upper bound past that), plus the frames. Into a frame consumer, whose window (its last frame, this frame] holds one frame, that is 1 plus the tick instants in the catch-up cap. A bound above the consumer's max (its runtime's `events.in`) is S116, naming both sides and the two fixes: raise the max, or `{ keepLast: n }` on the input. **2026-11-29 (issue `EVZck1`):** a run with no tick or frame part running makes one instant at T = 0 (kit/run, "A demand part"), where it used to have only its inputs' instants. No bound changes: a demand producer there steps once at 0, a demand consumer on an undelayed wire steps in the same instant and takes it, and a delayed wire holds one step's records to the next instant, as it does at any input's. `queueProblems(parts, wires, runtimes, { catchUp })` is exported for the scheduler, which refuses the same composition.

## The clock source

*Built 2026-11-29, leaf `y0oBwd` ([the view contract draft](../../project/2026-11-29-view-contract-draft.md), "Clocks"; [the workbench-as-a-Dialect spike](../../project/2026-11-29-workbench-as-a-dialect-spike.md), Rulings 1; [`clock.js`](clock.js)).* What moves a run's time was a thing each player assumed (the page asked for display frames, whatever the workbench was). It is now a fact of the composition, declared in the glue and carried by the record as `clock`, one of `CLOCKS`:

```js
return compose("<name>").part(<part>).part(<part>)
  .wire(<part>.out.<output>, <part>.in.<input>)
  .clock("none")            // or "display", which a glue with no .clock call has
  .show(<layout>);
```

| `clock` | The run | The parts |
|---|---|---|
| `"display"` | a display's frames move T (kit/run's driver logs each one); headless, `runUntil` moves it | any clock: tick, frame or demand |
| `"none"` | nothing moves T but an input: the run makes its one instant at 0 (kit/run, issue `EVZck1`) and then one per input, at the input's stamp. No frame is ever logged | every part steps on demand; a tick or frame part is S123 here, and N016 in kit/run for a record built without the runtimes |

- **The default is `"display"`**, so every glue written before the verb composes to the record it would have run as: nothing changes for a glue that does not call `.clock`. A workbench of demand parts alone still defaults to display (it ran that way), and says `.clock("none")` to stop its time between inputs.
- **`"audio"` is refused, not offered.** The draft designs a third source, an audio device's clock, and nothing drives a run by it yet. An agent that has read the draft may write it, so S122 names it and says it is designed and not built; `CLOCKS` does not hold it, so no code can pass it on as if it worked.
- **The contradiction is caught where the glue is written.** S123 needs the parts' runtimes (their `clock(record)`), as S116 does; a host passes them. Without them the record still builds and kit/run refuses the run (N016), so the contradiction never runs silently.
- **Serves beyond the founding examples:** a lens bench glued to a camera, two packages with nothing to animate, declares `.clock("none")` (`test/clock.test.js`; the host's `still-fixture.js`). No workbench's name or vocabulary is in the check: it reads only each part's declared clock.

## What a view may play

*Built 2026-11-29, leaf `y0oBwd` (issue `0LzVlH`; [the spike](../../project/2026-11-29-workbench-as-a-dialect-spike.md), "Against this session's evidence"; [`view-controls.js`](view-controls.js)).* A view reaches only its own part's Controls ([the view contract draft](../../project/2026-11-29-view-contract-draft.md), "What a view sends"). Which page Control each of those names plays was derived by the host, from the wires and the part's UI, each time an event came. It is now computed once, here, and the record carries it as `viewControls`:

```js
viewControls: {
  "<part>.view.<view>": { "<control>": "<page Control>" | null },
}
```

One entry per view each composed part's UI declares (placed by the layout or not), keyed by the view's address as its handle prints. In it, every Control the part's UI declares, by the name the UI declares it with:

| The Control | Its value |
|---|---|
| part-local (with `to`, no Event input) | `"<part>.<control>"`: it needs no wire |
| the part's own with an Event input (keyed) | `"<part>.<control>"` once a wire takes it from the page, else `null` |
| shared | `"<control>"` once a wire carries it to this part (`page.out.<control>` to `<part>.in.<input>`), else `null` |

A name the entry lacks is not the part's; `null` is declared and not playable in this composition. Only wires that built count. A host looks a view's `wb-control` up here and derives nothing from it (kit/page/host's `element-events.js`, `viewControl`), though it still requires the page to have that Control afterward (`page.controls()`: a second gate, never a looser one); `reachOf(viewControls, part, view?)` is the lookup. Every view of one part has the same entry today: the table is by view because a view is what sends, and a view that narrows its own reach later changes no reader. A composition given no packages knows no views, and its table is `{}`, never missing.

**Serves beyond the founding examples:** an FM synth of two voices of one package, each voice's face reaching that voice's own knobs and a shared one only where a wire carries it to that voice (`test/view-controls.test.js`; the host's `voice-fixture.js`).

## Printing

```
workbench.js:14: S251 level.out.picked cannot feed fx.in.burst: the field 'at' is a point in maze.cell; burst takes a point in particles.px, and no frame path joins them
  from: level.out.picked  Event<{ at: point2@cell }>  (maze 0.2.0)
  to:   fx.in.burst       Event<{ at: point2@px }>    (particles 0.3.0)
  fix: write .frame(level.frame.cell, fx.frame.px, "fit"), or give the edge: .frame(level.frame.cell, fx.frame.px, { scale: …, offset: … })
```

A diagnostic whose two sides name the same thing of one package (S253, when one Dialect's own edges disagree: both sides are the part) prints neither side line: the message already names it, and a `from` and a `to` that are the same reads as a mistake.

## Codes

| Code | When |
|---|---|
| S101 | two parts with one name |
| S102 | a call given the wrong thing: `.part` of a non-builder or twice, a handle of a part not added, `.wire` of anything but an output then an input or a param, wire options other than `{ rename, set, delay, overflow }` (or an overflow that is not `"keepLast"` or `"keepFirst"`, or one on a value wire, or a `set` that is not an object of literals), any option on a param wire, `.frame` of anything but two frames, `.show` of a non-part, of an output, of no argument or of more than one (the fix says to stack views: `.show(stack(<part>.view.<view>, <part>.view.<view>))`), or twice, a bad composition name |
| S103 | a glue's default export is not a function `($) => composition`, throws (a thrown kit code or kit diagnostics are kept instead), or returns something that is not a composition (`callGlue`) |
| S104 | a glue's build-time code reads its `$` (a param by name, `$` as a value, a spread, `in`): a glue has no params, so the read is refused, never `undefined` (`callGlue`) |
| S111 | an output, input, frame or param the part does not have (its names, with a did-you-mean) |
| S112 | an input or a param wired twice |
| S113 | a required input the glue does not wire (an input the glue wires is never S113, even when its wire is refused for another reason) |
| S114 | a part wired to itself |
| S115 | a loop of wires with no delayed wire in it (names the loop) |
| S116 | a reliable Event wire whose queue can hold more records at one consumer step than the consumer takes (needs the runtimes; names both sides and the fixes: raise the max, `{ keepLast: n }` on the input, or an overflow policy on the wire); a warning naming the policy on a wire with `overflow`, and a warning naming the fold on a page wire with none |
| S117 | a param wire from the part's own output, or a loop of param wires alone (names the loop) |
| S118 | a warning: a param wire whose producer steps at a rate (a tick or frame clock; needs the runtimes), so each change of the value rebuilds the param's part |
| S122 | a clock that is not one: `.clock` of anything but `"display"` or `"none"` (`"audio"` is designed and not built, and the message says so), or a second `.clock` call. The fix names both sources |
| S123 | `.clock("none")` beside a part that must tick (its runtime's clock is a tick or a frame clock; needs the runtimes, as S116 does): a run with no clock steps only when an input arrives, so the part would never step on its own. One per such part, at the `.clock` line, naming the part and its clock; the fix is `.clock("display")`, or a demand clock in that package's runtime |
| S124 | a member of a `to` family both wired and left ("Port families") |
| S125 | `.leave` of something that is not a member of a `to` family |
| S126 | a warning: a member of a `to` family that no `.wire`, `.wireEach` or `.leave` covers |
| S127 | a warning: `.wireEach` of a family with no member |
| B003, B004 | a member the family lacks, or one naming a Program that is not a part (B003); a family where a port or a frame is taken, and `.wireEach` of anything but a `to` family (B004) |
| S201 | seam kinds differ: an Event into a value input or a param, a record into a scalar, a rate into a non-rate |
| S202 | a record field the consumer takes and the producer lacks (after any rename) and the consumer gives no default for, or one of another kind |
| S203 | an enum the consumer does not accept |
| S204 | a list longer than the consumer's max |
| S205 | a rename naming a field either side lacks (with a did-you-mean), two fields into one, into a field the producer has, or on a wire with no record (an Event, a record, or a list of records) |
| S206 | a warning (`severity: "warning"`), not an error: a wire that builds drops a producer field the consumer does not take and gives a consumer field its default, and the two fields' seams are compatible and any frames they are measured in are joined by a frame path (so a rename would plan). The message says what the wire will do; the fix offers `set: { <filled>: <value> }` and `rename: { <dropped>: "<filled>" }` alike; an intended default is stated as `set: { <filled>: <its default> }`, which silences the warning (leaf `twGnKT`: it said to ignore the warning, which then stayed on every check): a field of the same kind may not mean the same, as a running total is not a per-event amount. **Changed 2026-11-27** (leaf `r2GURg`): it opened "cannot feed" and offered the rename alone, which three M4 composers declined, since renaming the pickup's running total into the score's per-event points would score 1, 2, 3… |
| S207 | a wire constant (`set`) naming a field the consumer's record does not take (with a did-you-mean), with a value that does not fit the field's seam, or on a wire with no record into its input or into a list's items |
| S208 | a wire constant on a field the producer's record also sends (a set never overrides) |
| S251 | tagged on both sides, no frame path (the fix suggests `.frame`, `"fit"` when both frames declare an extent and, for a view stacked over another, an anchor first; says frames of different dims cannot join, or, when one side is the kit's `s`, that `s` relates to no package frame) |
| S252 | tagged on one side only |
| S253 | two frame paths disagree (both, with their edges) |
| S254 | a quantity across a non-uniform scale |
| S255 | a point into a vector, or a vector into a point |
| S256 | `"fit"` or an anchored edge with a frame that has no extent (naming it; the fix offers an ordinary edge), or `"fit"` with dims that differ |
| S257 | a malformed edge (a key other than `scale`, `offset` and `anchor`, a bad scale or offset, a malformed `anchor`), or `.frame` of two frames of one part or of different dims |
| S301 | a handle read as a value at build time (a read as a number or string, caught as the glue runs), or tested or compared (found by `scanGlue`) |

The codes are the relay trial checker's ([scripts/seams-trial](../../scripts/seams-trial/README.md)), kept where the meaning is unchanged, so its records still read; S115, S116 and S205 are new with the 2026-11-26 rulings, and S117, S118, S207 and S208 with the rulings on a wire constant and a param wire (the same day). The four codes that judged a picture (the S4 numbers below S405) retired with it on 2026-11-29 (leaf `62chBm`) and are not used again; S405 is the layout's ("Layout", below). In a run, a re-plan's S251, S253, S254 or S256 is a failed rebuild's diagnostic, in its build event ([kit/run](../run/README.md)).

## Layout: views in tabs, splits and stacks

*Built 2026-11-29 ([the view contract draft](../../project/2026-11-29-view-contract-draft.md), "Layout"; [`layout.js`](layout.js)). Since leaf `62chBm` of the same day a stack is the one way several parts' pictures become one: the part that drew other parts' pictures as one, and `.show` of several outputs, retired ([the deletion plan](../../project/2026-11-29-view-is-the-web-deletion-plan.md)).* A package's UI declares web views (kit/define, "Views"). A glue places them with one call, over the parts' `.view.<view>` handles and the generated views' names:

```js
import { compose, tabs, split, stack } from "kit/compose";

return compose("<name>").part(<part>).part(<part>)
  .frame(<part>.frame.<frame>, <part>.frame.<frame>, { scale: <n>, offset: [<x>, <y>] })
  .show(split("row", [<fraction>, <fraction>],
    stack(<part>.view.<view>, <part>.view.<view>),     // one box; the first view at the bottom
    tabs(<part>.view.<view>, "<generated view>")));
```

| Export or call | Does |
|---|---|
| `tabs(<item>, …)` | one of its items at a time, each under a tab |
| `split(<direction>, [<fraction>, …], <item>, …)` | its items side by side: `"row"` or `"column"`, and one positive relative size per item |
| `stack(<view>, <view>, …)` | two or more views in one box, the first at the bottom. The box is the bottom view's frame extent; every other view is placed by the frame path from its own frame to the bottom one's |
| `<part>.view.<view>` | a read-only handle of a view the part's package declares (kit/define's handles). The kit knows a part's views from its package's UI, so pass the loaded packages in `options.packages` |
| `"<generated view>"` | a view the page makes itself, placed by its name as text where a view handle goes (in `tabs` or `split`, or shown alone): one of `editor`, `diagnostics`, `controls`, `params`, `readouts`, `traces`, `state`, `text` (kit/define's `GENERATED_VIEWS`); any other text is S405 |
| `.show(<layout>)` | the page shows the layout; a view handle alone is one. The composed record gets `layout`, and `show` is null. The page shows one thing: a second `.show`, in either order, is S102 |
| `.show(<part>)` | as before; when the part's UI declares views, the record also gets `layout`: the UI's own `layout`, or its views in tabs |
| `stackPlan(composed, <stack node>, framesOf)` | a stack planned for the records in force: `{ ok: true, box, items }`, each item `{ left, top, width, height, flip }` as fractions of the box (the bottom one is the whole box; `flip` per axis, where the edge's scale is negative), or `{ ok: false, message }`. `framesOf` is `replan`'s, so a rebuild that moves an extent or an anchored edge moves the placement. A host turns an item into CSS |
| `LAYOUT_CODES` | S405, below |

**The composed record's `layout`** is the tree as data: `{ kind: "tabs", items }`, `{ kind: "split", direction, fractions, items }`, `{ kind: "stack", items }`, and the leaves `{ kind: "view", part, view, element, module, label, frame }` (`label` the view's name when its UI gives none, `frame` null when it declares none; in a stack every view but the bottom one also has `from` and `to`, the frame ids its placement runs between) and `{ kind: "generated", name }`.

**A stack is layout, not a part.** It has no output and cannot be wired: what crosses a seam between packages is data, never a picture. Two views stack because each lands its frame's points on its own element's box (kit/API.md's frame rule), and the frame graph says where one frame sits in the other.

**Checks.** A view the part's UI lacks is S111 (what it has, a did-you-mean; without `options.packages` the fix says to pass them). A handle of a part not in the composition is S102, as for a wire. A stacked view's frame with no extent is S256. A stacked view whose frame has no frame path to the bottom view's is **S251**: the message names both views and both frames, and the fix is the `.frame` call that would join them (none when a refused `.frame` meant to). Everything else is **S405** (`LAYOUT_CODES`, a table of its own): a leaf that is neither a view handle nor a generated view's name; empty `tabs`; a `split` with fewer than two items, a wrong direction or fractions that are not one positive number per item; a `stack` of fewer than two views, or one holding a layout, a generated view, a view with no frame or a frame that is not 2-D; a view placed twice. A view handle given to `.wire` or `.frame` is S102, which says a layout places it.

## An anchored edge

Drafted in leaf `JBkhsf`, dogfooded in leaf `wCDTzk` ([findings](../../project/2026-11-27-anchor-dogfood-findings.md)), and built in leaf `QqirvU` (2026-11-27), with the re-plan on rebuild that also fixes issue `Wd9nH5` ("fit" edges, a Dialect's edges and the page box stayed stale after a rebuild changed an extent). Why: every blind composer who placed one package's picture on another's (three dogfood legs and two rerun legs, [the layer dogfood findings](../../project/2026-11-27-layer-dogfood-findings.md), [the rerun findings](../../project/2026-11-27-layer-rerun-findings.md)) computed the offset by hand from the two extents, and asked for an anchored edge. A hand offset goes stale when an extent changes, and `"fit"` cannot help a view that should keep its own size, a label or a legend. Ben un-parked it on 2026-11-27 ("I guess we should design the anchor API"). Each decision gives its reason; the dogfood's result is at the end.

**Ruled (Ben, 2026-11-27):** the re-plan on rebuild (kit/run recomputes every wire's conversions after a rebuild; a failing re-plan fails the rebuild). A second ruling of that day, on the box of the part that drew several pictures as one, retired with that part on 2026-11-29 (leaf `62chBm`): a stack's box is its bottom view's frame extent ("A view that leaves the bottom view's box", below).

**What uses it.** An edge relates two frames, so an anchored one serves whatever crosses between them: a point, a vector or a quantity on a wire, and a view stacked on another (`stack`, "Layout", above). The examples below are stacks, since that is where a placement is seen.

An anchored edge is an ordinary `.frame` edge whose offset the kit computes from the two frames' extents. It adds one key, `anchor`, to the edge the glue already writes:

```js
.frame(<part>.frame.<frame>, <part>.frame.<frame>, { scale: <n>, anchor: [<x anchor>, <y anchor>] })
.frame(<part>.frame.<frame>, <part>.frame.<frame>, { scale: <n>, anchor: [<x anchor>, <y anchor>], offset: [<x>, <y>] })
.frame(<part>.frame.<frame>, <part>.frame.<frame>, { scale: <n>, anchor: <anchor> })   // one anchor for every axis
// each <anchor> is "min", "center" or "max": where on that axis the first frame's box meets the second's
.frame(<part>.frame.<frame>, <part>.frame.<frame>, { scale: <n>, anchor: { from: <anchor>, to: <anchor> } })
// the pair form (added after the dogfood, leaf `wCDTzk`): the first frame's `from` point on the second's `to` point, each an <anchor> or an array of one per axis
```

### The form

| Key | Takes | Means |
|---|---|---|
| `scale` | a number for every axis, or one per axis (required, nonzero, as today) | as today: a point `p` in the first frame is `p × scale + offset` in the second |
| `anchor` | `"min"`, `"center"` or `"max"` for every axis, or an array of one per axis; or a pair `{ from, to }` of those (**changed 2026-11-27**) | on each axis, the first frame's extent, scaled, is aligned with the second frame's extent at that point: its low edge on the low edge (`min`), its middle on the middle (`center`), its high edge on the high edge (`max`). A single anchor is the pair `{ from: a, to: a }`; a pair puts the first frame's `from` point on the second's `to` point, so a caption's top on a figure's bottom is `{ from: ["center", "min"], to: ["center", "max"] }` |
| `offset` | a number for every axis, or one per axis (default 0) | with `anchor`, added after the alignment: a nudge from the anchored place, in the second frame's units. Positive moves toward `max` on that axis, so an inset from a `max` side is negative and from a `min` side positive (**changed 2026-11-27**: a leg had to derive the second) |

The kit's offset, per axis `i`: scale the first extent (`[min × s, max × s]`, its ends swapped when `s` is negative, so a flipped picture still lands inside), then take the second extent's point (its `to`, or the one anchor) minus the scaled box's point (its `from`, or the one anchor) (the low ends for `min`, the middles for `center`, the high ends for `max`), and add the glue's `offset`. The result is a plain `{ scale, offset }`: every check, path, conversion and printout downstream is the one an ordinary edge gets. In a frame whose y grows downward, as a view's pixels do, `"min"` on y is the top and `"max"` the bottom: a view in the bottom-right corner is `anchor: ["max", "max"]`.

### Decisions

- **Vocabulary: `min`, `center` and `max`, per axis, not named points.** The leg that named one asked for `"bottom-center"`. Named points (`top`, `bottom-left`, …) need 2-D and a known direction for y, but an edge relates frames of any dims (a 1-D time axis, a 3-D scene), and a frame's y can grow upward (a chart's data frame, a lens's millimeters about the optical axis). `min` and `max` are the fields of the extent itself (`{ min, max }`, [kit/seam](../seam/README.md)'s Box), so the word says which number is read, in any frame. And the per-axis shape is the one `scale` and `offset` already have (one value for every axis, or an array of one per axis), so it adds no second shape. The cost is a translation in a frame whose y grows downward (`min` on y is the top), stated in the table above. If a dogfood shows composers reach for compass words anyway, the fix is the words, not a second vocabulary beside these.
- **One anchor for both frames, or a pair `{ from, to }`. Changed 2026-11-27 after the anchor dogfood** (leaf `wCDTzk`, [findings](../../project/2026-11-27-anchor-dogfood-findings.md)): the first draft had only the single anchor (the first frame's `min` meets the second's `min`, and so on) and parked separate anchors (a caption's top on a figure's bottom, CSS's or Qt's self-and-parent pairs) until a case asked. Both blind legs given "a label centered under a box, touching its lower edge" asked for them: a single anchor can only put the label inside the box, flush with its bottom, and the only way left was a hand-computed offset of the label's height, which is the fault the anchor exists to remove. Two more legs wanted a panel that does not cover the picture under it, for the same reason. The single anchor stays as the shorthand for the pair with the same point twice, so the common case (a legend or a label in a corner) is unchanged. A pair is the one way a view can leave the other's box ("A view that leaves the bottom view's box", below).
- **Margin or inset: none; `offset` is the nudge.** A separate `margin` key would mean one more name, and an inward sign has no meaning for `center`. `offset` already exists and keeps its meaning (added after scaling); with an anchor it is relative to the anchored place. The one trap is the sign at a `max` side, which the table states and S257 cannot catch (both signs are valid). An inset is a glue literal: it cannot follow a part's param (a glue has no `$`, S104), so an inset that must track a part's own margin belongs in that part.
- **Scale: any scale, as today.** The alignment is computed on the scaled box, so `scale: 1` (a legend, a label: a view at its own size) and any other scale (a thumbnail at `0.5`, a flip at `-1`) need no second rule. Restricting it to 1 would add a code and help no one. **Added 2026-11-27 (dogfood):** two things composers asked about. The anchor aligns the two extents as numbers and does not check that `scale` makes their units agree (a `scale: 1` between a pixel frame and a cell frame is accepted, as for any edge), and a first picture larger than the second is aligned by the same arithmetic, so at `center` it overhangs both sides, with no warning.
- **What it needs: both frames' extents, for the built records.** Each frame's `extent(record)` ([kit/define](../define/README.md)), as `"fit"` needs. Either one missing is **S256**, its message extended from `"fit"` to an anchored edge, its fix naming the frame without one and offering an ordinary edge, `{ scale: …, offset: … }`. Two frames of different dims are **S257**, as for any edge. A bad `anchor` (a word other than the three, an array of the wrong length, a pair missing `from` or `to` or with another key) is **S257**, a malformed edge. No new code. An unknown edge key is S257 naming the edge's keys (`an edge takes scale, offset and anchor, not 'rotate'`), with a fix that gives each form for the frames at hand with placeholders and no numbers (`.frame(<a>, <b>, { scale: <n>, offset: [<x>, <y>] })`, the anchored form, or `"fit"`). Until leaf `QqirvU` it said `an edge takes only scale and offset, not 'anchor' (there is no rotation in v0)` with the fix `{ scale: 32, offset: 16 }`, which both dogfood panel legs called misleading. A Dialect's `edges(record)` keeps the old message: it takes no anchor.
- **When the offset is computed: when the composition is checked or built**, from each part's built record's extents (`part.extents`, as `"fit"` reads them), and again whenever a part's record changes (below). An anchored edge is a function of the two records; it is never a number the glue holds.
- **How kit/run sees a rebuilt extent: it plans the frames again.** Until leaf `QqirvU` kit/run copied every wire's conversions from the composed record at `createRun` (`kit/run/wires.js`), and the page's box was read from the composed record's part records, so a rebuild that changed an extent moved neither, for a `"fit"` edge or a Dialect's `edges(record)` alike (issue `Wd9nH5`, confirmed by its repro, `kit/run/test/replan.test.js`). A glue edit is not that case: the host composes again, so every anchored edge is computed afresh. A rebuild inside a run (a `rebuild` input, or a build-time param through `options.build`) is. So the composed record keeps the glue's edges as written (`frames`, below); when a rebuild changes a part's content key, kit/run plans each wire's conversions again with `replan` (the frame graph from the parts' frames, each Dialect's `edges(record)` for the record now in force, then `frames` in order, each anchored or fit edge computed from the extents now in force), and a host plans a stack from the record in force (`run.composed`, `stackPlan`). A plan that fails (two paths that now disagree, S253; and, by the same rule, a path the rebuild removed, S251, or a quantity's path that no longer scales its axes alike, S254; an extent the rebuild lost, S256, cannot arise today, since a frame's `extent` is the Dialect's and an extent that throws fails the lowering first) fails the rebuild as a rebuild fails today: the previous revision runs on, and the build event carries the S diagnostic. A plan that succeeds applies from the rebuild's stamp: a value wire read after it converts by the new edge; an Event record already queued keeps the conversion it got when it crossed (`kit/run/delivery.js` converts on push). The build event names each edge that moved, `{ from, to, before, after }`, so `why` can say which extent moved it. The plan is a function of the records in force, so a replay plans the same, and a rewind past the rebuild restores the earlier plan with the earlier record. This one rule also fixes the same staleness for `"fit"` and Dialect edges; it is the frog, and an anchor that went stale at the first param rebuild would repeat the hand offset's fault.
- **The plan prints the edge it applies, then where it came from.** A wire's line ends as today with the composed edge, and each anchored or fit step on its path adds `(anchored at line <n>: [<x anchor>, <y anchor>] +[<x>, <y>], <box> in <box>)` (for a pair, `[<from anchors>] on [<to anchors>]`) or `(fit at line <n>: <box> in <box>)`, each box `[<min>]..[<max>]` and the offset always one number per axis, so a reader sees which two extents gave the numbers. The path text in S253 prints an anchored step the same way.
- **`"fit"` stays as it is.** It is the case "scale to fit, then center" and suits a background; an anchor at a fixed scale suits a panel. Both are derived edges under the same rules (both extents, computed at check, planned again on a rebuild). The anchor does not cover `"fit"` (an anchor's scale is a number the glue gives; fit's is computed), so nothing is retired. Folding the two into one form, `{ scale: "fit", anchor: … }`, would let a fitted picture sit at a corner, which no case asks for, at the price of `scale` taking a word. Ben's call if such a case appears.
- **Existing edges.** A Dialect's `edges(record)` stays `{ scale, offset }`: a Dialect relating its own frames reads its own record and needs no anchor, and a key other than those two is refused there as today. Only the glue's `.frame` takes `anchor`.
- **S253 and chains.** An anchored edge is compared by its computed numbers. A second path between its two frames that agrees is no error; one that disagrees is S253, as for any edge, and its message prints the anchored step's derivation. Chains compose as today: an anchor relates the two frames it names, by their own extents, and a path through it composes it with the others (run backward when a wire goes the other way). Anchoring one frame on a second and the second on a third places the first in the third by both. An anchor reads the declared extent, never what a view paints, so a view that paints outside its extent anchors by its extent.

### The composed record

The record adds `frames`: each glue `.frame` call that planned, in glue order, `{ from: "<part>.<frame>", to: "<part>.<frame>", line, given, edge }`, where `given` is `"fit"` or the edge as written, normalized per axis (`{ scale, offset, anchor? }`, an anchor always as the pair `{ from, to }` of per-axis words, a single anchor the pair with one point twice), and `edge` is the `{ scale, offset }` computed for the records the composition was built with. Each wire's `convert` is unchanged in shape: it is what the path gives.

### Codes

No new code. **S256** is `"fit"` or an anchored edge with a frame that has no extent, or (`"fit"`) dims that differ. **S257** gains a malformed `anchor`. **S253** and **S251** are unchanged in meaning; S251's fix for a view stacked over another, when both frames have extents, offers `{ scale: 1, anchor: "min" }` first, then `"fit"`. In a run, a re-plan's S253 (or S251, S254 or S256) is a failed rebuild's diagnostic, in its build event.

### A label on a chart, a playhead on a piano roll

Neither is a game. A chart package's view draws in a frame whose extent is 192 by 128 for its data; a label package's view draws in its own frame, 160 by 24. The glue stacks the label on the chart, centered along its top, 4 down:

```js
.frame(<label part>.frame.<frame>, <chart part>.frame.<frame>, { scale: 1, anchor: ["center", "min"], offset: [0, 4] })
.show(stack(<chart part>.view.<view>, <label part>.view.<view>))
```

The kit computes `[96 − 80, 0 − 0] + [0, 4] = [16, 4]`, the offset a composer would otherwise work out by hand, and `stackPlan` places the label at `{ left: 16/192, top: 4/128, width: 160/192, height: 24/128 }` of the chart's box. A chart 64 wider moves the label to `[48, 4]` with no edit (`test/no-pictures.test.js`). Along the bottom it is `anchor: ["center", "max"]` with no offset, giving `[16, 104]`.

A sequencer's piano roll draws in a frame of beats by pitches, whose extent follows the pattern's length; a transport package's view draws a playhead in a frame of beats by one unit. Stacked at `{ scale: [1, <pitches>], anchor: "min" }`, the transport's box spans the roll's height from its first beat, a beat in one is a beat in the other, and when a rebuild lengthens the pattern the re-plan places the transport's box again in the longer roll.

### Other placements

```js
// a legend on a chart, inset from its top-right corner
.frame(<legend part>.frame.<frame>, <chart part>.frame.<frame>, { scale: 1, anchor: ["max", "min"], offset: [-<inset>, <inset>] })
// a caption under a figure: the pair form, touching, with no hand-computed height
.frame(<caption part>.frame.<frame>, <figure part>.frame.<frame>, { scale: 1, anchor: { from: ["center", "min"], to: ["center", "max"] } })
// a box at the same place on every page of a book: a running header, a page number, a fixed margin note
.frame(<box part>.frame.<frame>, <page part>.frame.<frame>, { scale: 1, anchor: ["center", "max"], offset: [0, -<inset>] })
```

- **A legend or a label on a chart or a lens cross-section: served.** Each is one view over another at its own size, at a corner of the other's extent; the anchor follows the chart's or the cross-section's extent when a param that sizes it rebuilds the part, by the re-plan above. If the cross-section's frame is millimeters with y up, the anchor still reads the right numbers (`min` and `max` are the extent's).
- **A sidebar or a footnote on a book's page: not served; a fixed box on the page is.** A sidebar's or a footnote's place follows the text flow: which page it lands on and how far down depends on pagination, which the book's runtime computes per page and per reflow. An anchored edge is one static edge per composition, computed again only on a rebuild, and relates whole frames, so it cannot put a box beside the line that cites it. The book's own view places its sidebars and footnotes, taking another package's content as data on a wire.
- **A view that leaves the bottom view's box.** A stack's box is its bottom view's frame extent. A pair anchor can place an upper view outside it (a caption under a figure): `stackPlan` then gives fractions below 0 or above 1, and whether that shows is the host's layout. A caption that must always show belongs in a `split` beside the figure, or the bottom view's frame is made to hold both.

### The dogfood

**Done 2026-11-27** (leaf `wCDTzk`; [findings](../../project/2026-11-27-anchor-dogfood-findings.md)): a Sonnet and a Haiku composer placed the M4 panel, and a Haiku leg placed a legend and a label on paper. Result: `min` on y read as the top in every leg (no compass words); the inset sign was right at a `max` side and a `min` side in both paper runs (the panel legs wrote no inset); the computed offset for the panel equals the hand offset; and the Haiku paper leg (both runs) and the Sonnet panel leg asked for separate anchors, which the anchor now has as the pair `{ from, to }`. Those legs placed pictures with the part that retired on 2026-11-29; the form and its arithmetic are the same for a stack of views. Still to try: the pair form, and an anchored stack, in a blind leg that is not a game.

## Traps

None yet.

# What a workbench Program means

*The rules a workbench Program is checked by, and the codes it can be refused with. The reference (reference.md) says how a Program is written; this page says what its wires, edges, clock and layout mean. A link that points outside this folder is not there to read.*


## Wire options

**A wire constant** (ruled 2026-11-26, leaf `8JTaDq`): `{ set: { <field>: <value> } }` sets fields of the consumer's record, as data. Each value is a literal (a number, `true` or `false`, a string, or a list of these; else S102), checked against the consumer field's seam, and each field must be one the consumer's Event record or record value takes and the producer's record (after any rename) does not send: a set never overrides (S208). A field the consumer does not take, a value that does not fit, or a set on a wire with no record or into a list's items is S207. The rest of the consumer's record is compared as usual, so a set field needs no default. kit/run gives each record the set fields after the conversions, as it gives a fill ([kit/run](../run/README.md)).

**A param wire** (ruled 2026-11-26, leaf `x3iG6D`; [`param-wires.js`](param-wires.js)): `.wire(<part>.out.<port>, <part>.param.<name>)` sets a param of another part from a value output. A builder's `.param.<name>` is the handle of a param its Program declares (kit/define; where the Grammar's param slot is itself named `param`, the slot's method answers the handles too). The output's seam is compared with the seam the param's declaration gives: `f64` for a number, `bool`, `str`, or the enum of its `options` for a string (an Event output, another kind, a tagged value, or an enum the options do not cover is S201, S252 or S203). Bounds (`min`, `max`) are not in a seam, so kit/run checks each value as it applies it (N008). A param wire takes no options (S102) and one per param (S112); an unknown param is S111. kit/run applies it between instants, only when the value changes, as a logged `param` input, so the part rebuilds when build-time code reads the param, and replay and `why` see it. Because it applies between instants it orders nothing within one: a loop through a param wire and an ordinary wire is no cycle (no S115), since the ordinary wire's consumer steps between two rebuilds. A param wire from the part's own output, or a loop of param wires alone, is S117: a rebuild runs init, which can change the output that sets the param again with no step between. Given the runtimes, a param wire whose producer steps at a rate (a tick or frame clock) is S118, a warning: each change rebuilds. A host bridge (the host reading an output and logging a param input) stays possible, but nothing checks it.

## Invariants

- **Each part is a whole Program**, built, checked and lowered by its own Grammar as if it stood alone. A part that does not build stops there with its own diagnostics, and its wires are not judged.
- **Every S diagnostic about a wire or an edge carries both sides** as `from` and `to`: `{ part, dialect, version, port | frame, seam | dims }`, or, for a name the part lacks (S111), what it `has`. S101 carries the two parts. S113 (a required input nobody wires) has only the consumer, and S301 (a handle read as a value) only the handle: neither has a second side.
- **The frame graph** holds each part's frames as `<part>.<frame>` (two parts' frames never unify by name), the kit's `s` once for every part, each Dialect's own `edges(record)`, then the workbench Program's `.edge` calls in order, a `"fit"` or anchored one computed from the two extents for the built records. A second path between two frames must agree with the first (S253). Each tagged leaf of a wire converts along the path between its frames, by kind. The graph is a function of the records: kit/run builds it again after a rebuild (`replan`).
- **Renames are data.** The workbench Program has no lambdas. A rename names producer fields and consumer fields; a refused rename is one mistake, so that wire is not compared further.
- **Cycles.** A loop of wires is S115 unless one wire in it is `{ delay: true }`. The order of the Program's calls never decides it: the loop is found from the parts and wires, named from the part added first, and parallel wires between two parts are ordered by their port names. Delaying one of several parallel wires leaves the loop, so the fix names every wire of a hop (all the wires from one part to the next) to delay.
- **One wire per input** (S112); a part wired to itself is S114 (a cycle inside a part is its Dialect's business). Each part keeps its own params; there is no workbench-level `$`.
- **A wire never computes.** A wire constant is literal data, and a param wire carries the output's value as it is.
- **S301 is a trap, a throw and a scan.** A handle read as a number or a string at build time (`level.out.player * 2`, a template, an ordering comparison) records the read on its Program, and the check reports it at that line. A handle read for a property it does not define (`level.out.picked.y`) throws S301 at once, because it would otherwise read as `undefined` and a test of it would take a branch silently; the properties the kit reads (`part`, `side`, `name`, `known`, `seam`, `dims`, ...), `then`, symbols and the Object.prototype members still work. A handle tested as a condition cannot be trapped (an object is always truthy), so the loader's scan finds it in the workbench Program's text: a member chain ending `.out.X`, `.in.X` or `.frame.X` in the test of an `if`, `while`, `for` or `?:`, the operand of `!` or `typeof`, the left operand of `&&`, `||` or `??`, the right operand of one of those only when the logical is itself in a test position (`const h = flag && level.out.picked` selects a handle and is fine), or either side of `===`, `!==`, `==`, `!=`, `in` or `instanceof` (`h !== undefined` and `h == null` hide the same mistake), the `switch` discriminant or a `case` value, and a comparison operand that may be a handle through a logical, a ternary's arms or a sequence's last value (`(flag && h) === 1`); a sequence or ternary in a test position is read through the same way (`(0, h) ? …`). Each report carries the handle chain's own line.
- **The S301 scan works by shape, so it has limits.** It misses a handle that was first aliased (`const h = a.out.x; if (h) {}`), destructured (`const { x } = a.out`) or passed to a helper that tests it. It also flags any chain of that shape, so an ordinary object with `in`, `out` or `frame` keys (`config.in.length`) is a false positive; rename the key.

**The page** ([`page.js`](page.js); Ben's ruling 5, 2026-11-26; declared Controls, 2026-11-27) is a built-in part whose Event outputs are the composed parts' declared Controls (kit/define's `defineUI`, `controls`): the kit knows no Control of its own. Each part's UI is read from the options' `packages` (kit/package's `loadPackage` results, or any entry with a `ui`), matched by Dialect, and `page.out.<control>` resolves to that Control's record seam; a name no part's UI declares is S111, listing the page's Controls, and, when the packages carry no UI, saying to pass the loaded packages. A workbench Program wires one like any output, `.wire(page.out.<control>, <part>.in.<input>)`, with the usual seam, rename and S checks; a wire from the page adds it as a part, so no `.part(page)` is needed (one is allowed). **A keyed Control (`each`) or one with `to` is its part's own** (part-qualified Controls, Ben's ruling of 2026-11-27, leaf `ZNpW0f`): its instances come from its own part's record and its target is an address in its own part's Program, so it means nothing for another part. The page names it `<part>.<control>`, as a part's image is `<part>.<image>` (`scopedName`), always, so a second instance renames nothing. A workbench Program's `page.out.<control>` into a part that declares it scoped resolves to that part's own (`pageControlFor`), which wins over a shared Control of the same name (that one then reaches only the parts that share it, so `page.out.gain` into a synth with a scoped `gain` and a mixer with a shared one wires each its own), so a workbench Program that plays one instance plays two with nothing extra: `.wire(page.out.ratio, lead.in.ratio).wire(page.out.ratio, bass.in.ratio)` wires `page.out.lead.ratio` and `page.out.bass.ratio`. Into a part that does not declare it, the unqualified name is S111, listing the page names; `page.out["<part>.<control>"]` names one outright (to feed another part from one synth's knobs). Every other Control is shared by name: two parts' equal declarations (canonical data) are one Control the workbench Program may wire to both, and differing ones are S119. A scoped Control never clashes with another scoped one or a shared one of its name: the two are different page names, and a workbench Program's `page.out.<name>` picks by consumer as above. S120 warns of a declared Control whose input nothing wires; S121 of two Controls binding one key code (the first declared takes it). The composed page entry gains `controls: { <page name>: { kind, seam, records, perFrame, latency?, keyed?, part?, control?, decl } }` (`part` and `control`, the owner and its declared name, on a scoped one only) (the declaration as data, its functions left out), which kit/run checks page inputs against and a host builds its forms and key maps from. It has no frames, no inputs and no step: kit/run delivers each page input in the log to every wire from that Control at the input's own stamp. For S116 it is a frame part that sends each Control's `perFrame` records a display frame (`pageRuntimeFor`); its warning on a page wire says what happens past the consumer's max: a state Control **folds** (the first max − 1 in order, then the latest), a delta one (`triggers`) **carries over** (the rest wait for the next steps, none dropped). The loader builds a workbench Program's parts with argument overrides (kit/define's `run`, `args`), for a Grip's preview inside a workbench Program: the overrides are in force while the workbench Program's function runs, and each part's builder puts a value in as it makes the call the address names, so the part is built as if the workbench Program's text held the value (kit/define's README, "Argument overrides and sites"). Only a part the function itself makes takes them.

**An overflow policy** (Ben's ruling 7, 2026-11-26): `{ overflow: "keepLast" | "keepFirst" }` on an Event wire turns its S116 into a warning that names the policy (the fix: raise the max and remove the policy if every record matters). At run time each consumer step takes at most the consumer's max, the newest or the first, and drops the rest, counted in `stats().overflow` and noted once per wire (kit/run). The consumer's max never changes, and a wire that cannot overflow is unchanged. A policy on a page wire replaces its default fold ("The page", above), and its S116 warning says so: keepFirst can then drop the final release and leave a button down. A policy on a value wire, or one that is neither, is S102. The plan says `overflow keepLast`.

**No picture on a wire** (Ben's ruling of 2026-11-29: no kit picture vocabulary; leaf `62chBm`). What crosses a seam between packages is data, never a picture: a wire carries values and Events, and each package draws its own state in a view its UI declares (kit/define, "Views"). Several parts' pictures become one as stacked views ("Layout", below), placed by the frame graph. A Dialect may still declare a picture port until kit/define's own cut; a `.wire` between two of them is S102, whose fix says to offer the data on a value or Event seam and to stack the views, and nothing reads what kit/define lowers for such a port. A part's seams are the Dialect's as declared, and a frame's edges and anchors serve every point, vector and quantity on a wire, and a stack.

**Queue bounds** ([`queues.js`](queues.js); the clocks draft's queue ruling). Queues live in workbench time, so their length depends only on rates and per-step maximums, as in synchronous dataflow. With the runtimes, each reliable Event wire's bound is the producer's per-step max (its runtime's `events.out`) times the most producer steps one consumer step can see: for a tick consumer, in a window of its period (a tick producer's `ceil(period_c / period_p)`); for a frame consumer, in a window of the catch-up cap; a demand consumer is woken by the Event, so one producer step. A frame producer counts as stepping at most every 1/240 s, except into a frame consumer: the two step on the same frames, so one producer step. A demand producer counts at most once per instant: the distinct instants of the tick clocks (where two tick clocks meet, one instant; exact while their combined pattern repeats within 100,000 steps, an upper bound past that), plus the frames. Into a frame consumer, whose window (its last frame, this frame] holds one frame, that is 1 plus the tick instants in the catch-up cap. A bound above the consumer's max (its runtime's `events.in`) is S116, naming both sides and the two fixes: raise the max, or `{ keepLast: n }` on the input. **2026-11-29 (issue `EVZck1`):** a run with no tick or frame part running makes one instant at T = 0 (kit/run, "A demand part"), where it used to have only its inputs' instants. No bound changes: a demand producer there steps once at 0, a demand consumer on an undelayed wire steps in the same instant and takes it, and a delayed wire holds one step's records to the next instant, as it does at any input's. `queueProblems(parts, wires, runtimes, { catchUp })` is exported for the scheduler, which refuses the same composition.

## The clock source

*Built 2026-11-29, leaf `y0oBwd` ([the view contract draft](../../project/2026-11-29-view-contract-draft.md), "Clocks"; [the workbench-as-a-Dialect spike](../../project/2026-11-29-workbench-as-a-dialect-spike.md), Rulings 1; [`clock.js`](clock.js)).* What moves a run's time was a thing each player assumed (the page asked for display frames, whatever the workbench was). It is now a fact of the composition, declared in the workbench Program and carried by the record as `clock`, one of `CLOCKS`:

```js
return workbench("<name>").part(<part>).part(<part>)
  .wire(<part>.out.<output>, <part>.in.<input>)
  .clock("none")            // or "display", which a workbench Program with no .clock call has
  .show(<layout>);
```

| `clock` | The run | The parts |
|---|---|---|
| `"display"` | a display's frames move T (kit/run's driver logs each one); headless, `runUntil` moves it | any clock: tick, frame or demand |
| `"none"` | nothing moves T but an input: the run makes its one instant at 0 (kit/run, issue `EVZck1`) and then one per input, at the input's stamp. No frame is ever logged | every part steps on demand; a tick or frame part is S123 here, and N016 in kit/run for a record built without the runtimes |

- **The default is `"display"`**, so every workbench Program written before the verb composes to the record it would have run as: nothing changes for a workbench Program that does not call `.clock`. A workbench of demand parts alone still defaults to display (it ran that way), and says `.clock("none")` to stop its time between inputs.
- **`"audio"` is refused, not offered.** The draft designs a third source, an audio device's clock, and nothing drives a run by it yet. An agent that has read the draft may write it, so S122 names it and says it is designed and not built; `CLOCKS` does not hold it, so no code can pass it on as if it worked.
- **The contradiction is caught where the workbench Program is written.** S123 needs the parts' runtimes (their `clock(record)`), as S116 does; a host passes them. Without them the record still builds and kit/run refuses the run (N016), so the contradiction never runs silently.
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
  fix: write .edge(level.frame.cell, fx.frame.px, "fit"), or give the edge: .edge(level.frame.cell, fx.frame.px, { scale: …, offset: … })
```

A diagnostic whose two sides name the same thing of one package (S253, when one Dialect's own edges disagree: both sides are the part) prints neither side line: the message already names it, and a `from` and a `to` that are the same reads as a mistake.

## Codes

| Code | When |
|---|---|
| S101 | two parts with one name |
| S102 | a call given the wrong thing: `.part` of a non-builder or twice, a handle of a part not added, `.wire` of anything but an output then an input or a param, wire options other than `{ rename, set, delay, overflow }` (or an overflow that is not `"keepLast"` or `"keepFirst"`, or one on a value wire, or a `set` that is not an object of literals), any option on a param wire, `.edge` of anything but two frames, `.show` of a non-part, of an output, of no argument or of more than one (the fix says to stack views: `.show(stack(<part>.view.<view>, <part>.view.<view>))`), or twice, a bad composition name; `.wire` of a picture ("No picture on a wire", above) |
| S111 | an output, input, frame or param the part does not have (its names, with a did-you-mean) |
| S112 | an input or a param wired twice |
| S113 | a required input the workbench Program does not wire (an input the workbench Program wires is never S113, even when its wire is refused for another reason) |
| S114 | a part wired to itself |
| S115 | a loop of wires with no delayed wire in it (names the loop) |
| S116 | a reliable Event wire whose queue can hold more records at one consumer step than the consumer takes (needs the runtimes; names both sides and the fixes: raise the max, `{ keepLast: n }` on the input, or an overflow policy on the wire); a warning naming the policy on a wire with `overflow`, and a warning naming the fold on a page wire with none |
| S117 | a param wire from the part's own output, or a loop of param wires alone (names the loop) |
| S118 | a warning: a param wire whose producer steps at a rate (a tick or frame clock; needs the runtimes), so each change of the value rebuilds the param's part |
| S122 | a clock that is not one: `.clock` of anything but `"display"` or `"none"` (`"audio"` is designed and not built, and the message says so), or a second `.clock` call. The fix names both sources |
| S123 | `.clock("none")` beside a part that must tick (its runtime's clock is a tick or a frame clock; needs the runtimes, as S116 does): a run with no clock steps only when an input arrives, so the part would never step on its own. One per such part, at the `.clock` line, naming the part and its clock; the fix is `.clock("display")`, or a demand clock in that package's runtime |
| S201 | seam kinds differ: an Event into a value input or a param, a record into a scalar, a rate into a non-rate |
| S202 | a record field the consumer takes and the producer lacks (after any rename) and the consumer gives no default for, or one of another kind |
| S203 | an enum the consumer does not accept |
| S204 | a list longer than the consumer's max |
| S205 | a rename naming a field either side lacks (with a did-you-mean), two fields into one, into a field the producer has, or on a wire with no record (an Event, a record, or a list of records) |
| S206 | a warning (`severity: "warning"`), not an error: a wire that builds drops a producer field the consumer does not take and gives a consumer field its default, and the two fields' seams are compatible and any frames they are measured in are joined by a frame path (so a rename would plan). The message says what the wire will do; the fix offers `set: { <filled>: <value> }` and `rename: { <dropped>: "<filled>" }` alike; an intended default is stated as `set: { <filled>: <its default> }`, which silences the warning (leaf `twGnKT`: it said to ignore the warning, which then stayed on every check): a field of the same kind may not mean the same, as a running total is not a per-event amount. **Changed 2026-11-27** (leaf `r2GURg`): it opened "cannot feed" and offered the rename alone, which three M4 composers declined, since renaming the pickup's running total into the score's per-event points would score 1, 2, 3… |
| S207 | a wire constant (`set`) naming a field the consumer's record does not take (with a did-you-mean), with a value that does not fit the field's seam, or on a wire with no record into its input or into a list's items |
| S208 | a wire constant on a field the producer's record also sends (a set never overrides) |
| S251 | tagged on both sides, no frame path (the fix suggests `.edge`, `"fit"` when both frames declare an extent and, for a view stacked over another, an anchor first; says frames of different dims cannot join, or, when one side is the kit's `s`, that `s` relates to no package frame) |
| S252 | tagged on one side only |
| S253 | two frame paths disagree (both, with their edges) |
| S254 | a quantity across a non-uniform scale |
| S255 | a point into a vector, or a vector into a point |
| S256 | `"fit"` or an anchored edge with a frame that has no extent (naming it; the fix offers an ordinary edge), or `"fit"` with dims that differ |
| S257 | a malformed edge (a key other than `scale`, `offset` and `anchor`, a bad scale or offset, a malformed `anchor`), or `.edge` of two frames of one part or of different dims |
| S301 | a handle read as a value at build time (a read as a number or string, caught as the workbench Program runs), or tested or compared (found by the loader's scan) |

## Layout

**The composed record's `layout`** is the tree as data: `{ kind: "tabs", items }`, `{ kind: "split", direction, fractions, items }`, `{ kind: "stack", items }`, and the leaves `{ kind: "view", part, view, element, module, label, frame }` (`label` the view's name when its UI gives none, `frame` null when it declares none; in a stack every view but the bottom one also has `from` and `to`, the frame ids its placement runs between) and `{ kind: "generated", name }`.

**A stack is layout, not a part.** It has no output and cannot be wired: what crosses a seam between packages is data, never a picture. Two views stack because each lands its frame's points on its own element's box (kit/API.md's frame rule), and the frame graph says where one frame sits in the other.

**Checks.** A view the part's UI lacks is S111 (what it has, a did-you-mean; without `options.packages` the fix says to pass them). A handle of a part not in the composition is S102, as for a wire. A stacked view's frame with no extent is S256. A stacked view whose frame has no frame path to the bottom view's is **S251**: the message names both views and both frames, and the fix is the `.edge` call that would join them (none when a refused `.edge` meant to). Everything else is **S405** (`LAYOUT_CODES`, a table of its own): a leaf that is neither a view handle nor a generated view's name; empty `tabs`; a `split` with fewer than two items, a wrong direction or fractions that are not one positive number per item; a `stack` of fewer than two views, or one holding a layout, a generated view, a view with no frame or a frame that is not 2-D; a view placed twice. A view handle given to `.wire` or `.edge` is S102, which says a layout places it.

## An anchored edge

An anchored edge is an ordinary `.edge` edge whose offset the kit computes from the two frames' extents. It adds one key, `anchor`, to the edge the workbench Program already writes:

```js
.edge(<part>.frame.<frame>, <part>.frame.<frame>, { scale: <n>, anchor: [<x anchor>, <y anchor>] })
.edge(<part>.frame.<frame>, <part>.frame.<frame>, { scale: <n>, anchor: [<x anchor>, <y anchor>], offset: [<x>, <y>] })
.edge(<part>.frame.<frame>, <part>.frame.<frame>, { scale: <n>, anchor: <anchor> })   // one anchor for every axis
// each <anchor> is "min", "center" or "max": where on that axis the first frame's box meets the second's
.edge(<part>.frame.<frame>, <part>.frame.<frame>, { scale: <n>, anchor: { from: <anchor>, to: <anchor> } })
// the pair form (added after the dogfood, leaf `wCDTzk`): the first frame's `from` point on the second's `to` point, each an <anchor> or an array of one per axis
```

### The form

| Key | Takes | Means |
|---|---|---|
| `scale` | a number for every axis, or one per axis (required, nonzero, as today) | as today: a point `p` in the first frame is `p × scale + offset` in the second |
| `anchor` | `"min"`, `"center"` or `"max"` for every axis, or an array of one per axis; or a pair `{ from, to }` of those (**changed 2026-11-27**) | on each axis, the first frame's extent, scaled, is aligned with the second frame's extent at that point: its low edge on the low edge (`min`), its middle on the middle (`center`), its high edge on the high edge (`max`). A single anchor is the pair `{ from: a, to: a }`; a pair puts the first frame's `from` point on the second's `to` point, so a caption's top on a figure's bottom is `{ from: ["center", "min"], to: ["center", "max"] }` |
| `offset` | a number for every axis, or one per axis (default 0) | with `anchor`, added after the alignment: a nudge from the anchored place, in the second frame's units. Positive moves toward `max` on that axis, so an inset from a `max` side is negative and from a `min` side positive (**changed 2026-11-27**: a leg had to derive the second) |

The kit's offset, per axis `i`: scale the first extent (`[min × s, max × s]`, its ends swapped when `s` is negative, so a flipped picture still lands inside), then take the second extent's point (its `to`, or the one anchor) minus the scaled box's point (its `from`, or the one anchor) (the low ends for `min`, the middles for `center`, the high ends for `max`), and add the workbench Program's `offset`. The result is a plain `{ scale, offset }`: every check, path, conversion and printout downstream is the one an ordinary edge gets. In a frame whose y grows downward, as a view's pixels do, `"min"` on y is the top and `"max"` the bottom: a view in the bottom-right corner is `anchor: ["max", "max"]`.

```js
.edge(<label part>.frame.<frame>, <chart part>.frame.<frame>, { scale: 1, anchor: ["center", "min"], offset: [0, 4] })
.show(stack(<chart part>.view.<view>, <label part>.view.<view>))
```

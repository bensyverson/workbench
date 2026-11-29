# A holder's outputs, and what a held Program publishes: a draft

*2026-11-29, session 17, leaf `ExXYO7` (criterion `zV1`, the draft; the paper dogfood is criterion `4X3`). A design draft, not built and not ruled. It answers questions 8 and 10 of [the stage 2 draft](2026-11-29-programs-and-handles-as-values-draft.md), inside Ben's ruling of today that holding is not composing (that draft's Rulings, session 17). The part headed "The draft API" is written to be handed to blind agents before anything is built. Ben's rulings go in the last section.*

*Rulings relied on, each read as standing on this date. [The spike's](2026-11-29-workbench-as-a-dialect-spike.md) 4 (one file per workbench), 5 (a part's name is an identifier), 6 (nesting parked), 7 (`compose()` retires), 8 (the Definition API hosts a language whose values are Programs) and 10 (the page is a tree); its 3 is superseded by its 8. The stage 2 draft's rulings of session 17: holding is not composing; the call form is parked; `$` answers the returned Program's params only; the holder's record keeps a held Program's name and Dialect, not its record; `program("<ns>", { dialect })` is added.*

> **Revised from the paper dogfood, 2026-11-29 (session 17).** Six blind legs wrote against "The draft API" below ([the findings](2026-11-29-holder-dogfood-findings.md)). All six wrote members, `.wireEach` or `declared` as drafted; none fell back to fixed ports, names in text or a record. What changes, by the reviewer, each open to Ben's overruling. Every changed line of "The draft API" carries *(revised)*; the recommendations and the clients are as first written, except the notes on recommendations 2 and 4.
>
> - **The kit fills a default in a record pushed to a `to` member; the holder's runtime does not.** The draft said the runtime must "fill a field they left out from its `default`". A runtime gets no `ctx.programs`, so it could not: one leg made its author write every default, the other left the fill to the wire against the draft. This changes recommendation 2's consequence, not its design: a member's seam is still the input's.
> - **`.leave(<member>)` is added beside `.wireEach`** (recommendation 4). The draft's way to deliver nothing from one member was "write every other wire and no `.wireEach`". Both workbench legs rejected it, separately, and added this call with this name: the short form was lost exactly when one thing is dropped, and "the omission looks the same as forgetting". It is a stated line, so it is on the side of Ben's ruling.
> - **(Overturned by Ben's ruling 5, below: it stays a warning.)** **A `to` member that no `.wire`, no `.wireEach` and no `.leave` covers is an error, where it was a warning.** With `.leave` there is a way to say "on purpose", so silence can be refused. Four legs wanted the error; the tasks asked them to refuse it, so this is the change Ben should look at first.
> - **A `to` family is for Event inputs.** The handle places of its namespace take `kind: "event"`. One leg sent a value input through a `to` family and nothing in the draft refused it; another wanted to and correctly could not. A value output per named value input stays unbuilt: two legs asked.
> - **A field in `ctx.programs` has `options` when its type is an enum.** Three legs guessed how `type` is spelled and two split an enum on `|` by hand.
> - **What a check may list is said**: `Object.keys` of `ctx.programs`, of a side and of `members`; and a key a port may lack (`fields`, `default`, `options`, `family`) is tested with `in`. Three legs guessed.
> - **Said, where the draft was silent**: the order of `.wire`, `.wireEach` and `.leave` does not matter; a family handle's record form; a `to` member that names a member of an input family; a Program with a required input, built alone, builds and checks and does not run.
> - **Not changed, for Ben**: option (g), one call that wires an input family, met its own bar thinly (one leg called three face wires a gap; the other called them acceptable). And nothing says how a language's own slots become the kit's wires: both workbench legs wrote a Grammar that cannot run. That is stage 3's.

**The ruling this draft works inside**, Ben's words: "B sounds like it's trying to do something magic/automatic, but the pitfall is that unless we give the user control, you're stuck with the automatic behavior. A sounds like the right call for now." So nothing here wires or runs because of what a holder holds. The one thing that saves writing is a call the author states, and each use of it can be replaced by the wires it stands for.

## The recommendation

1. **A port may have members: one port per name the Program declares.** A Dialect still declares its ports once. What varies with the Program is declared as a function of the Program, as a frame's `extent(record)`, a Dialect's `edges(record)` and a Draw output's `max: (record) => <n>` already are. `<port>: { each: "<ns>", seam, note }` is one port per name in a namespace of the Grammar. It serves inputs and outputs alike. A member's handle is `<part>.out.<port>.<member>`.
2. **An output per input the Program names: `<port>: { to: "<ns>", note }`.** One Event output for each input of a held Program that the holder's Program names with a handle. The member is named `<part>.<input>`, and its seam is that input's seam. This is how the routing a holder already states (`.trigger("<shape>", <part>.in.<port>, { … })`) becomes an output, with nothing written twice in the holder. *(Revised from the dogfood: the family is for Event inputs, and the kit fills a field's default; see the block at the top.)*
3. **The holder still composes nothing.** Its runtime pushes records into its own output. No wire exists until a workbench Program writes one. A workbench Program writes each wire, `.wire(<holder>.out.<port>.<part>.<input>, <part>.in.<input>)`, and may send a member somewhere other than the input it is named for.
4. **One stated call wires a `to` family: `.wireEach(<holder>.out.<port>)`.** It is the workbench language's own slot. It stands for exactly one `.wire` per member the Program does not wire by hand, each from the member to the input it names. It is never implied: without it, or the wires, nothing is delivered, and the kit warns. *(Revised from the dogfood: `.leave(<member>)` is added, and a member that no line covers is an error, not a warning; see the block at the top.)*
5. **A held Program publishes what a check may read as an output known when it is built: `<port>: { seam, declared: (record) => <value>, note }`.** A check reads it as `ctx.programs.<part>.out.<port>.value`. It is a port, so it has a seam, a note, a handle, a did-you-mean and a line in the generated reference, and a workbench may wire it like any value output.
6. **`record` leaves `ctx.programs`.** A holder reads what the held language offers and never its record. A name the held Program does not offer throws, with the names it has. A wrong guess can no longer pass silently.
7. **Page Layout reads a font two ways, and never holds its record.** What the layout's check needs when the file is built (does this face declare weight 700?) is a declared output. What the layout's runtime needs to set a line (advance widths, ascent, x-height) is a value output of the font, wired by the workbench Program into the layout's input for that face: `<layout>.in.<port>.<face>`, a family by recommendation 1.
8. **Nothing built retires.** From the stage 2 draft's unbuilt API, `ctx.programs.<part>.record` goes (recommendation 6).

Recommendations 1 to 4 answer question 8. Recommendations 5 and 6 answer question 10. Recommendation 7 is where question 10 meets the stage 2 draft's question 3.

## What the kit does today

`node local/ExXYO7-outputs.probe.js` prints every row (the kit at commit `347d33e`). The probe is throwaway and `local/` is not tracked (the brief ruled out a folder under `scripts/`), so its whole text is in the appendix at the end.

| Case | What the kit answered |
|---|---|
| 8a. A port with a key `each` | `D024 output 'plays' has no key 'each'.` |
| 8b. `ports.out` as a function of the record | `D024 ports.out is an object of ports by name, not a function` |
| 8c. A handle of a member, `<part>.out.<port>.<member>` | throws `S301 s.out.a.lead is read at build time; a handle is not a value` (so the spelling is free to take) |
| 8d. One Event output wired to two parts' inputs | no diagnostics; two wires, each `dropped ["to"]`, each `fill {"level":1}`. Every consumer gets every record |
| 8e. A wire option that filters, `{ where: { to: "lead" } }` | `S102 … a wire takes only rename, set, delay and overflow, not 'where'.` |
| 8f. Two wires into one input | `S112 lead.in.note is already wired (line 43); an input takes one wire` |
| 8g. A holder with fixed outputs `a` and `b`, an instrument of a different language on each, each wire written | no diagnostics; the plan is `s.out.a → lead.in.note: unchanged; fills level = 1` and `s.out.b → kit.in.hit: unchanged` |
| 8h. A handle side that follows what the Program declared so far | `.param.<param>` is `known: false` before the `.param(…)` call and `known: true` after |
| 10a. A package's generated reference | its inputs, outputs and frames. Nothing of the record |
| 10b. A value output with a key `declared` | `D024 output 'sizes' has no key 'declared'.` and `D024 output 'sizes' has no from` |
| 10c. A value output's `from` as a function of the record, no state | `D026 output 'size' reads the run's state, and the Dialect declares none` |
| 10d. A function of the record the kit evaluates today | a frame's `extent(record)`: `lower(record).seams.extents` is `{"px":{"min":[0,0],"max":[40,10]}}` |

What the rows say, with the pages that agree:

- **A Dialect's ports are a fixed object** (8a, 8b; `kit/define/codes.js`, D024). Nothing of a port's existence can depend on the Program. Three things of a port or frame already do depend on it, each a declared function of the record: `extent(record)`, `edges(record)` (`kit/API.md` ▸ Seams) and a Draw output's `max` (`kit/define/README.md`, "Draw ports").
- **The kit has no wire that filters, and its invariant is against one.** A wire's options are `rename`, `set`, `delay` and `overflow` (8e; `kit/compose/README.md`, the S102 row), and "a wire never computes" (the same page, Invariants). An output wired twice sends every record to both (8d).
- **An input takes one wire** (8f, S112). So two triggers that play one input must leave the holder through one output.
- **The kit has two built-in parts whose ports follow the composition.** The page's outputs are the parts' declared Controls, a scoped one named `<part>.<control>` (`kit/compose/README.md`, "The page"). A layer's inputs are `<layer>.in.<i>`, one per argument, and "each argument is still a wire" (the same page, "Layers" ▸ Decisions). Both are kit code, not something a Dialect can declare.
- **A handle side can follow the Program** (8h): `.param` does. So a member handle that exists once the Program has declared its name is not a new idea.
- **The generated reference prints seams only** (10a; `kit/package/README.md`: "Constructs and slots are not printed yet").
- **`ctx.programs` is not built.** `program` and `handle` are not exported by `kit/define/index.js`. The stage 2 draft's table (`node scripts/stage2-probes/today.js`) still stands at this commit: I reran it and read cases 1d, 2b and 2c.

## Question 8: a language whose outputs depend on what it holds

The options, with (a) to (d) as the leaf names them.

| Option | Verdict |
|---|---|
| **(a) with (c): a port with members, declared as a function of the Program, and one stated call that wires a family** | **Recommended.** Recommendations 1 to 4. The holder says each route once. The workbench Program says "deliver them" once, or wire by wire. Each member is an ordinary output: the wire checks, the queue bound (S116) and the plan apply to it unchanged |
| (a) alone, per held Program: `<port>: { each: "<ns>" }` over a `program()` namespace, one seam for every member | Kept, as recommendation 1: it is the general half and serves Page Layout's inputs. Not enough for the Sequencer alone. Two instruments of two languages take different records, so one seam cannot fit both, and a holder that names an input (`<part>.in.<port>`) says more than "this Program" |
| (b) One output whose records name their target, and a wire that filters | Passed over. The kit has no filter and its invariant is against one (8e). Seam types have no optional field and no union of records (`kit/seam/README.md`, "Seam types"), so one record cannot carry a note for one language and a hit for another. The queue bound would count every record against every consumer. And the filter's text (`"lead"`) is a name in a string, which stage 2 exists to remove |
| (c) alone: the holder publishes its routes as data, and one call wires them | Not an option by itself. A wire needs an output to start from, so (c) needs (a) or (b) beneath it. Taken as recommendation 4, on top of (a) |
| (d) Nothing new: fixed outputs, and the author writes each wire | The strongest alternative, written out below. It runs today (8g). It caps the instruments at the number of outputs the Dialect author chose. The holder cannot hold, so a trigger's record is checked only at the workbench's wire. An instrument whose input takes an enum can be played one value only (below) |
| (e) The holder's handle arguments become wires | Ruled out by Ben today (version B) |
| (f) The triggers move into the workbench Program: one wire per trigger, its record a wire constant | Passed over. An input takes one wire (8f), so two triggers cannot play one input, and the Sequencer's language would be written in the workbench's |
| (g) An input-side twin of `to`: an input per output of a held Program, wired by `.wireEach` too | Passed over until asked. Page Layout's author writes one wire per face. The Dialect would have to name a stranger's output. What would bring it back: a leg that writes many such wires and calls it a gap |

**Why a member is per input, not per trigger or per held Program.** Per trigger fails S112 (8f): two shapes that play `lead.in.note` would be two outputs into one input. Per held Program fails the seam: a voice may have a note input and a bend input with different records. Per named input is the one grain at which each output has one seam and each input gets one wire.

**Why the member's seam is the input's.** The kit's rule is that a consumer declares what it takes and a producer is adapted to it (`kit/API.md` ▸ Seams: "You never name another package"). A holder is the one producer that does name its consumer, in a handle. So it sends what that input takes, and the wire between them has nothing to rename or convert. The author may still wire the member to another input, and then the usual checks and options apply.

**Does the holder become a composer?** No. It declares an output and pushes into it. It never reads the held Program's state, never steps it, and no record crosses unless a workbench Program wrote a wire or `.wireEach`. Remove the workbench Program's line and the Sequencer still builds, checks and steps, and nothing sounds: that is the ruling.

**Is `.wireEach` the automatic behavior Ben warned about?** It is the one place this draft adds convenience, so it is held to his test. The author states it. It reads only data the holder published. Its meaning is a list of `.wire` calls the plan prints, and a `.wire` the author writes for one member takes that member out of it. So the author is never stuck: one route can be delayed, sent elsewhere or left out without rewriting the rest.

**When Ben would pick another.** (d) if no new surface should land before the workbench Dialect does: the Sequencer then has fixed channels and holds nothing, and questions 8 and 10 wait. Recommendations 1 to 3 without 4 if any call that stands for several wires is too much: every wire is then written, and the routing is said twice. (b) only if a consumer-side filter is wanted for its own sake, which no client has asked for.

## Question 10: what a held Program publishes to another language's check

| Option | Verdict |
|---|---|
| **An output known when the Program is built: `declared: (record) => <value>` on a value output** | **Recommended.** Recommendations 5 and 6. It extends ports, which the stage 2 draft already hands a check as data (`{ seam, kind, fields, note }`). The value is checked against its seam when a Program lowers, as an output lambda's result is today (D027). A misspelled name is refused, not `undefined` |
| A declared, named, checked set of `reads` on the Grammar: `reads: { <read>: { shape, from: (record) => <value>, note } }` | The strongest alternative. It keeps "a port is what crosses at run time" pure, and a Grammar shape can say a tree or an optional key, which a seam cannot. It costs a second type vocabulary beside seams for the same job, a sixth side on every part, a new section in the reference, and a second meaning for "reads": a view's `reads` are run-time lambdas over the state (`kit/API.md` ▸ Views) |
| The generated reference describes the record | Passed over as the contract; worth doing as documentation. It makes a language's every slot and key public, so renaming a slot breaks a stranger. And nothing checks the reader: `record.<wrong key> ?? []` passes everything, which is the finding |
| Ports as data only: a check reads declarations, never a value | Not enough. Both sheet legs needed a value of the Program (the sizes a face declares), not the shape of a port |

**Why a port.** What a font declares (its styles, its units per em) is something the font offers to strangers. The kit has one place a language says what it offers, with a required note and a shared type vocabulary: `ports.out`. A `declared` output differs from a `from` output in one way: its value is a function of the record, so it is known with no run. The kit already evaluates Dialect functions of the record when a Program lowers (10d).

**It can be wired too.** A workbench Program may wire a `declared` output into a value input. The run reads the value from the record in force, with no step of the producer. So a font's units per em can reach a layout's runtime without the font's runtime computing anything.

**When Ben would pick another.** The `reads` option if a port should only ever mean a run-time crossing, or once a client must publish something seams cannot say (a tree, an optional field, a list with no bound). The reference option never as the contract.

## Where question 10 meets the stage 2 draft's question 3

The stage 2 draft's question 3 kept a held Program's record out of its holder's, and said Ben would nest it "if a holder's runtime should read a held Program's declarations with no wire (Page Layout reading a font's x-height)". The Page Layout client needs three things of a font, and each has a different answer:

| What the layout needs | When | How it gets it |
|---|---|---|
| That a box's face is a font, and is held | build | `program("<ns>", { dialect })`, and `ref("<ns>")` in the box (the stage 2 draft) |
| What the face declares: its weights, its sizes | build, in a check | a **read**: a `declared` output, `ctx.programs.<face>.out.<port>.value` |
| The numbers that set a line: advances, ascent, x-height | run, in the runtime | a **wire**: the font's value output into the layout's input for that face, written in the workbench Program |
| The font's record | never | not handed over. The ruling stands, and nothing here needs it reversed |

The metrics are a wire and not a read because the font computes them (outlines, then advances) and because they move when a person drags the font's weight: the layout must reflow in the same run. [The feasibility findings](2026-11-27-sketch-feasibility-findings.md) say the same in their words: a font crosses "as a data seam", and pagination is "a pure function of the record, the text and the font".

The cost, which is the ruling's own: **a Page Layout file alone builds and checks against its fonts, and cannot set a line with them.** Only a workbench Program that holds both and wires the metrics shows real pages. See question 4 for Ben.

## The two clients, written out

*For Ben, not for the blind legs: these use real names.* The sketches name the FM synth, the Sequencer, Grotesk and Page Layout. Everything else is invented here: the `drums` language, every slot, every port and seam, every view name, and the names `orbits`, `lead`, `kit`, `book`, `body` and `display`. The audio path is left out: nothing drives an audio clock yet (`kit/compose/README.md`, "The clock source").

### Client 1: a Sequencer that holds two instruments, under the recommendation

```js
// fm.dialect.js, in part
ports: { in: { note: { seam: "Event<{ pitch: f64, level: f64 = 1 }>", note: "one note on" } } },
// drums.dialect.js, in part
ports: { in: { hit: { seam: "Event<{ drum: 'kick' | 'snare' }>", note: "one drum hit" } } },

// sequencer.dialect.js, in part
ports: { out: { plays: { to: "voice", note: "what the triggers send: one output per input the Program's triggers name" } } },

// sequencer.grammar.js, in part
constructs: { sequencer: { opens: [name()], slots: {
  voice:   { kind: "decl", args: [program("voice")] },
  shape:   { kind: "decl", args: [name("shape"), data({ kind: enumOf(["circle", "path"]), r: "number" })] },
  trigger: { kind: "decl", args: [ref("shape"), handle("in", { of: "voice", kind: "event" }), data(recordOf(oneOf("number", "string")))],
    check(call, ctx) {
      const [, to, sent] = call.args;                          // to: { part, side, name }
      const fields = ctx.programs[to.part].in[to.name].fields; // { pitch: { type: "f64" }, level: { type: "f64", default: 1 } }
      /* each key of `sent` is a field; each field with no default is sent: else the author's own code, with { arg: 2 } */
    } },
} } },

// sequencer.runtime.js, in part
step(state, { record, events }) {
  for (const [shape, to, sent] of record.trigger)
    if (fired(state, shape)) events.plays[`${to.part}.${to.name}`].push(sent);
  return next(state);
},
events: { out: { plays: 8 } },                                 // per member, per step
```

```js
// studio.js: the one file
import { workbench } from "workbench";
import { sequencer } from "sequencer";
import { fm } from "fm";
import { drums } from "drums";

export default ($) => {
  const lead = fm("lead").operator("carrier", { ratio: 1 });
  const kit = drums("kit").pad("snare", { decay: 0.2 });
  const orbits = sequencer("orbits")
    .voice(lead).voice(kit)
    .shape("ring", { kind: "circle", r: 80 })
    .shape("bar", { kind: "path", r: 40 })
    .trigger("ring", lead.in.note, { pitch: 60 })
    .trigger("bar", lead.in.note, { pitch: 67 })
    .trigger("bar", kit.in.hit, { drum: "snare" });
  return workbench("studio")
    .part(lead).part(kit).part(orbits)
    .wireEach(orbits.out.plays)
    .show({ dir: "row", items: [
      { share: 2, cell: orbits.view.stage },
      { share: 1, cell: { tabs: [lead.view.face, kit.view.pads] } },
    ] });
};
```

`.wireEach(orbits.out.plays)` stands for these two lines, which the author may write in its place:

```js
    .wire(orbits.out.plays.lead.note, lead.in.note)
    .wire(orbits.out.plays.kit.hit, kit.in.hit)
```

Three triggers, two members: both triggers of `lead.in.note` leave through one output, so S112 never arises. To delay only the drum route, the author adds `.wire(orbits.out.plays.kit.hit, kit.in.hit, { delay: true })` and keeps `.wireEach`, which then wires the other member. A misspelled `orbits.out.plays.lead.nte` is B003 with a did-you-mean. Without `.wireEach` and without the wires, the build warns that `orbits.out.plays.lead.note` is sent nowhere.

### Client 1 under the strongest alternative: fixed outputs, every wire written

This is option (d). It runs today: probe case 8g is its shape.

```js
// sequencer.dialect.js, in part: four channels, chosen by the Dialect's author
ports: { out: {
  a: { seam: "Event<{ note: f64, level: f64 }>", note: "channel a" },
  b: { seam: "Event<{ note: f64, level: f64 }>", note: "channel b" },
  c: { seam: "Event<{ note: f64, level: f64 }>", note: "channel c" },
  d: { seam: "Event<{ note: f64, level: f64 }>", note: "channel d" },
} },
// sequencer.grammar.js, in part: it holds nothing
trigger: { kind: "decl", args: [ref("shape"), data(enumOf(["a", "b", "c", "d"])), data({ note: "number", "level?": "number" })] },
```

```js
export default ($) => {
  const lead = fm("lead").operator("carrier", { ratio: 1 });
  const kit = drums("kit").pad("snare", { decay: 0.2 });
  const orbits = sequencer("orbits")
    .shape("ring", { kind: "circle", r: 80 })
    .shape("bar", { kind: "path", r: 40 })
    .trigger("ring", "a", { note: 60 })
    .trigger("bar", "a", { note: 67 })
    .trigger("bar", "b", { note: 0 });
  return compose("studio")
    .part(lead).part(kit).part(orbits)
    .wire(orbits.out.a, lead.in.note, { rename: { note: "pitch" } })
    .wire(orbits.out.b, kit.in.hit, { set: { drum: "snare" } })
    .show(/* … */);
};
```

What it costs, each visible above. The channel is text (`"a"`), and which instrument it plays is said only in the wire. The Sequencer's record is its own (`note`), so every wire renames. `kit.in.hit` takes an enum the Sequencer's record cannot hold, so the wire sets it with a constant, and a constant is one literal (`kit/compose/README.md`, "A wire constant"): this workbench can play the snare and never the kick, since a second wire into `kit.in.hit` is S112. A fifth instrument needs a new version of the Sequencer's Dialect. And the Sequencer does not "import the FM synth": nothing in its file names one.

### Client 2: Page Layout that holds a font, under the recommendation

```js
// grotesk.dialect.js, in part
ports: { out: {
  styles:  { seam: "list<{ weight: f64, italic: bool }, 16>", declared: (record) => record.style, note: "the styles this face declares" },
  metrics: { seam: "{ unitsPerEm: f64, ascent: f64, descent: f64, xHeight: f64, advances: list<{ code: f64, advance: f64 }, 512> }",
             from: "metrics", note: "the numbers that set a line of this face, computed from its outlines" },
} },

// pagelayout.dialect.js, in part
ports: { in: {
  metrics: { each: "face", required: true, note: "the metrics of one face the Program holds",
             seam: "{ unitsPerEm: f64, ascent: f64, descent: f64, xHeight: f64, advances: list<{ code: f64, advance: f64 }, 512> }" },
} },

// pagelayout.grammar.js, in part
shapes: { box: { "text?": "string", "face?": ref("face"), "size?": data("number", { above: 0 }), "weight?": "number", "inside?": listOf("box") } },
constructs: { layout: { opens: [name()], slots: {
  face: { kind: "decl", args: [program("face", { dialect: "grotesk" })] },
  page: { kind: "decl", args: [data("box")], once: true, required: true },
},
  check(record, ctx) {
    for (const node of ctx.nodes("page")) {
      const { face, weight } = node.value;
      if (face === undefined || weight === undefined) continue;
      const styles = ctx.programs[face].out.styles.value;      // [{ weight: 400, italic: false }, …]
      if (!styles.some((s) => s.weight === weight))
        ctx.error("G001", `face '${face}' declares no weight ${weight}`, { at: node.at, tip: `its weights: ${styles.map((s) => s.weight).join(", ")}` });
    }
  } } },

// pagelayout.runtime.js, in part
step(state, { record, inputs }) {
  /* for a box whose face is <face>: inputs.metrics[<face>].advances, .ascent, … */
},
```

```js
// press.js: the one file
import { workbench } from "workbench";
import { layout } from "pagelayout";
import { grotesk } from "grotesk";

export default ($) => {
  const body = grotesk("body").xHeight(500).style({ weight: 400, italic: false }).style({ weight: 700, italic: false });
  const display = grotesk("display").xHeight(480).style({ weight: 900, italic: false });
  const book = layout("book")
    .face(body).face(display)
    .page({ inside: [
      { text: "Chapter One", face: display, size: 28, weight: 900 },
      { text: "It was a dark and stormy night.", face: body, size: 11, weight: 400 },
    ] });
  return workbench("press")
    .part(body).part(display).part(book)
    .wire(body.out.metrics, book.in.metrics.body)
    .wire(display.out.metrics, book.in.metrics.display)
    .clock("none")
    .show({ dir: "row", items: [
      { share: 3, cell: book.view.pages },
      { share: 1, cell: { tabs: [body.view.glyphs, display.view.glyphs] } },
    ] });
};
```

A box that asks `body` for weight 800 is the layout's own `G001`, at that box, when the file is checked: no run, and no key of the font's record guessed. `ctx.programs[face].out.stlyes` throws, naming `styles`. A face with no metrics wire is S113 (a required input nobody wires), per member. No `.wireEach` applies: the layout's Program names no output of the font, so the author writes one wire per face (option (g) is what would change that). The glyph outlines the layout's view needs to draw text cross the same way, as a second input family; they are left out to keep this short.

### Client 2 under the strongest alternatives: fixed inputs, and the record by its reference

Question 8's alternative (d) and question 10's reference option together.

```js
// pagelayout.dialect.js, in part: two faces, chosen by the Dialect's author
ports: { in: {
  faceA: { seam: "{ unitsPerEm: f64, … }", required: true, note: "the metrics of the first face" },
  faceB: { seam: "{ unitsPerEm: f64, … }", required: true, note: "the metrics of the second face" },
} },
// pagelayout.grammar.js, in part
shapes: { box: { "text?": "string", "face?": enumOf(["faceA", "faceB"]), /* … */ } },
check(record, ctx) {
  /* the same loop, with: */
  const styles = ctx.programs[held[face]].record.style ?? [];   // the key `style`, read from grotesk's reference
}
```

```js
  const book = layout("book")
    .face(body).face(display)                                    // held, for the check only
    .page({ inside: [
      { text: "Chapter One", face: "faceB", size: 28, weight: 900 },
      { text: "It was a dark and stormy night.", face: "faceA", size: 11, weight: 400 },
    ] });
  return workbench("press")
    .part(body).part(display).part(book)
    .wire(body.out.metrics, book.in.faceA)
    .wire(display.out.metrics, book.in.faceB)
```

What it costs. A box names a slot of the layout (`"faceB"`), and which font that is lives two calls away in a wire, so the check must be told the pairing a second time (`held`) or cannot know which font a box means. A book with one face still has a required `faceB`. And the check reads `record.style`: when grotesk renames the slot to `styles`, `?? []` makes every weight an error, and without the `?? []` it throws in a place no author can act on.

## Seams for the build leaf

- `kit/define/ports.js`, `validate-dialect.js`: the keys `each`, `to` and `declared` on a port, and their refusals.
- `kit/define/validate-grammar.js`: `each` and `to` name a namespace of the Grammar; a `to` family needs a `handle("in", { of })` place for that namespace.
- `kit/define/handles.js`: a family's handle and its members' (`.param` already follows the Program: case 8h); the S301 trap must let a member through.
- `kit/define/grammar.js`, `port-lower.js`: `ctx.programs` without `record`, strict on unknown names; a `declared` output evaluated and checked against its seam when a Program lowers, beside `extents`.
- `kit/define/runtime.js`, `kit/run`: `events.<port>.<member>`, `inputs.<port>.<member>`, the max per member, a push to a name that is no member; a `declared` output read from the record in force; what a rebuild does when it changes a family's members.
- `kit/compose` until stage 3, then the workbench Grammar's root check: a member as a wire's end; `.wireEach` and its expansion in the composed record and the plan; the warning for a `to` member nothing wires.
- `kit/package/reference.js`: a family, and "known when built" on a `declared` output.
- `kit/API.md` ▸ Seams, `kit/glossary.md` (Port, Handle).

## The draft API

*This section is what a blind agent is given, with `kit/START.md`, `kit/API.md` and the stage 2 draft's section of the same name. Words in angle brackets are yours to choose, as in those pages. It adds to them. Where it differs from the stage 2 section, this one wins: `ctx.programs.<part>` has no `record`.*

> **Corrected in place, 2026-11-29 (session 18), by the integrator, to Ben's ruling 5 below**: a `to` member that no line covers is a warning. The three lines that said "refused" or "error" for that case now say warning and carry *(ruled: a warning)*. The stage 2 section was revised the same day and no longer has `record` or a port as text, so the two sections agree.

### A port per declared name

A port may have **members**: one port for each name your Program declares in a namespace of your Grammar.

```js
ports: {
  out: { <port1>: { each: "<ns>", seam: "Event<{ <…> }>", note: "<what one record means>" } },
  in:  { <port2>: { each: "<ns>", seam: "<seam>", required: true, note: "<what it controls>" } },   // or default: <v>
},
```

- **`each: "<ns>"`** names a namespace a `name("<ns>")` or a `program("<ns>")` of your Grammar declares. A Program that declares `<name1>` and `<name2>` there has the ports `<port1>.<name1>` and `<port1>.<name2>`. A Program that declares none has none.
- **Every member has the port's `seam`, `note`, and `default` or `required`.** Write them once.
- **A member's handle** is `<part>.out.<port1>.<name1>` (or `.in.`). It exists once the Program has declared the name. Its record form is `{ part: "<part>", side: "<side>", name: "<port1>", member: "<name1>" }`.
- **A family is not a port.** `<part>.out.<port1>` with no member is refused where a port is taken (B004, naming the members). A `handle(<side>, { of: "<ns>" })` argument takes a member. `handle(<side>, { of: "<ns>", family: true })` takes the family and nothing else.
- In v0 a family is an Event output, an Event input or a value input. A value output with members is not built: report a need for one.

### An output per input your Program names

A language that holds Programs and names their inputs with handles (the stage 2 section, "A handle as an argument") may send to each input it names:

```js
ports: { out: { <port3>: { to: "<ns>", note: "<what is sent>" } } },
```

- **`to: "<ns>"`** names a `program("<ns>")` namespace of your Grammar. Your Program gets one Event output for each distinct input, of a Program held in `<ns>`, that it names with a handle anywhere in its arguments. The member's name is `<part>.<input>`.
- **It is for Event inputs.** *(revised)* Every `handle("in", { of: "<ns>" })` place of a `to` namespace takes `kind: "event"` (D031 if one does not). To set a value input of a held Program from yours is not built: report a need for it.
- **A member's seam is the seam of the input it names.** You write no `seam`. *(revised)* Check what your Program's author wrote against `ctx.programs.<part>.in.<input>.fields` (below): every key is a field, and every field with no `default` is given. Your runtime pushes what they wrote. The kit fills a field they left out from that input's `default`, as a wire does for any producer that lacks a field (API.md ▸ Seams); your runtime cannot read another Program's defaults and need not.
- **Its handle** is `<part2>.out.<port3>.<part>.<input>`, where `<part2>` is your Program. Its record form has `member: "<part>.<input>"`.
- **Naming an input sends nothing.** Your language declares an output and your runtime pushes into it. A record reaches the input only when a workbench Program wires the member (next).
- Two calls that name one input share one member. A Program that names no input has no member.

### What a workbench Program writes

A member is wired like any port:

```js
return <workbench>("<name>")
  .part(<part>).part(<part2>).part(<part3>)
  .wire(<part2>.out.<port3>.<part>.<input>, <part>.in.<input>)                 // a member of a `to` family, to the input it names
  .wire(<part2>.out.<port3>.<part>.<input>, <part3>.in.<input2>, { <…> })      // or to any other input: yours to choose
  .wire(<part3>.out.<port>, <part2>.in.<port2>.<name1>);                       // into a member of an input family
```

One call stands for the wires of a whole `to` family:

```js
  .wireEach(<part2>.out.<port3>)                // or .wireEach(<part2>.out.<port3>, { <wire options> })
```

- **`.wireEach(<family>)` is exactly these wires**: for each member of the family that no `.wire` of this Program starts from *(revised)* and no `.leave` names, `.wire(<member>, <the input it names>, { <wire options> })`. The plan prints each. Nothing else is implied by it, and nothing is wired without it.
- **To treat one member differently, write its `.wire`.** `.wireEach` then leaves that member alone. Its options are its own: it takes none from `.wireEach`.
- **To deliver nothing from one member, say so** *(revised; the first draft had "write every other wire and no `.wireEach`")*:

```js
  .leave(<part2>.out.<port3>.<part>.<input>)    // this member goes nowhere, on purpose
```

- **Every member of a `to` family should be covered by a line**: its own `.wire`, a `.wireEach` of its family, or a `.leave`. A member no line covers is a warning that names it, with the three lines that would cover it; the Program still builds and runs, and nothing is delivered from that member. A member both wired and left is refused. *(ruled: a warning)*
- **The order of `.wire`, `.wireEach` and `.leave` does not matter.** *(revised: it was not said)*
- It takes a `to` family only. An `each` family names no inputs, so each of its wires is written.
- **Every Program a member names must be a part of this workbench Program** (the same value, handed to `.part`). A Program may be held by several Programs of one file; it is built once.

### An output known when the Program is built

A value output may take its value from the Program's record, not from the run's state:

```js
ports: { out: {
  <port4>: { seam: "<seam>", declared: (record) => <value>, note: "<what it is>" },
} },
```

- **`declared`** is a plain function of the built record (as a frame's `extent(record)` is), in place of `from`. It needs no `state` and no runtime. Its result must fit the seam: a list no longer than its max, a record with every field.
- It is a value output in every other way: a seam every package shares, a required note, the handle `<part>.out.<port4>`, and a workbench Program may wire it to a value input.
- **This is how your language says what another language's check may read of a Program.** Publish each fact a holder would need: the names it declares, their sizes, their kinds. A holder cannot read your record.

### Reading a held Program in a check

Every check of your Grammar has `ctx.programs` (the stage 2 section). `ctx.programs.<part>` is `{ name, dialect, out, in, frame, param, view }`:

```js
check(record, ctx) {
  const <p> = ctx.programs.<part>;
  <p>.out.<port4>.value                      // a `declared` output: the value for the Program as built
  <p>.in.<input>.fields                      // a port: { seam, kind: "event" | "value", fields: { <field>: { type, default? } }, note }
  <p>.out.<port1>.members                    // a family: { family: "each" | "to", of: "<ns>", note, members: { "<member>": <port> } }
  <p>.out.<port3>.members["<part>.<input>"].to   // a `to` member also has to: { part, side: "in", name }
}
```

- **There is no `record`.** A check reads what the held Program's language offers: its ports as data, and the values of its `declared` outputs.
- **A name the Program does not have is refused, never `undefined`.** `ctx.programs.<part>.out.<wrong name>`, a member the family lacks, or `.value` of an output that is not `declared`, stops the check with a diagnostic at your Grammar that lists the names there are. Do not guard a read with `?.` or `??`.
- **What you may list** *(revised: it was not said)*: `Object.keys(ctx.programs)`, `Object.keys` of a side (`<p>.out`) and of a family's `members`. A key that only some ports have (`fields`, `members`, `value`, a field's `default` or `options`) is tested with `in`: `"fields" in <port>`. Only a read by a name that is not there is refused.
- **A field** *(revised)* is `{ type: "<the seam type as text>", default?, options? }`. `options` is the list of values when the type is an enum (`'<a>' | '<b>'`): check against it and do not split `type`.
- **A family handle's record form** *(revised: it was not said)* is `{ part, side, name, family: true }`. A `to` member's `to` is `{ part, side: "in", name }`, with `member` too when the input it names is a member of an input family.
- A language that wires (a workbench language) reads a family's `members` to do what `.wireEach` means. How such a language's own slots become the kit's wires is not in this draft: until it is designed, the calls of "What a workbench Program writes" are the kit's.
- **A Program with a `required` input, built alone** *(revised: it was not said)*, builds and is checked, and does not run: a required input is refused (S113) only in a workbench Program that holds the Program and does not feed it.

### In a runtime

```js
step(state, { record, events, inputs }) {
  events.<port1>.<name1>.push(<rec>);                          // an `each` family: by the declared name
  events.<port3>[`${<h>.part}.${<h>.name}`].push(<rec>);       // a `to` family: <h> is a handle's record form, from your record
  inputs.<port2>.<name1>                                       // an input family: the value (or an Event input's records) per member
  …
},
events: { out: { <port1>: <max>, <port3>: <max> }, in: { <port5>: <max> } },   // each max is per member, per step
```

- `events.<port>` and `inputs.<port>` of a family hold one entry per member of the Program in force, and no other key.
- A lambda cannot read a family's input: hand a Kernel what it needs as an argument.

### What the kit checks

| Mistake | Code |
|---|---|
| `each` or `to` that is not a namespace name; both on one port; `to` on an input or with a `seam`; `each` on a value output; `declared` with a `from`, on an input, or on an Event or Draw output | D024, the malformed-port code |
| `each` or `to` naming a namespace your Grammar does not declare (with a did-you-mean); `to` naming one that is not a `program()` namespace, or that no `handle("in", { of })` argument of your Grammar uses | D031, the code for a Grammar that does not fit its Dialect's ports |
| A `declared` function that throws, or whose result does not fit the seam | D027, when a Program lowers, at your `defineDialect` line |
| A member the family lacks, as an argument | B003, with a did-you-mean and the members it has |
| A family where a port is taken, or a member where a family is taken | B004, naming what the place takes |
| A read in a check of a name `ctx.programs` does not have | a D code of its own, at your Grammar |
| A wire's two ends that do not fit; an input wired twice; a required member no wire feeds; a queue that can overflow | the wire's usual S codes (S2xx, S112, S113, S116), per member |
| A `to` member that no `.wire`, no `.wireEach` and no `.leave` covers *(ruled: a warning)* | a warning with an S code of its own: what the holder's Program says is sent is neither delivered nor left, with the lines that would cover it |
| A member both wired and left; `.leave` of something that is not a member of a `to` family *(revised)* | S codes of their own, and B004 |
| A `handle("in", { of })` place of a `to` namespace without `kind: "event"` *(revised)* | D031 |
| `.wireEach` of a family with no member | a warning with an S code of its own: it wires nothing |
| `.wireEach` of an `each` family, or naming a Program that is not a part | B004 and B003, as a wire's end is |
| A push to `events.<port>.<name>` where `<name>` is no member | an N code, as a push past the max is |

### What to report

Where your language needed a port per declared thing, and whether `each` or `to` said it. Whether you wrote `.wireEach` or each wire, and why. Each fact of another language's Program your check needed: whether a `declared` output could carry it, and what seam you gave it. Each rule above that made you guess. What you wanted to write and could not.

## What I did not verify

- **Nothing in "The draft API" has been built.** It was given to six blind agents on paper ([the findings](2026-11-29-holder-dogfood-findings.md)); the lines marked *(revised)* were written after and have been given to none.
- **That the kit can fill a default into a record pushed to a `to` member** (the revision). Today a wire fills a consumer's default for a producer whose seam lacks the field (`kit/API.md` ▸ Seams); a `to` member's seam has the field, so this is a new rule for kit/run or the wire, not read in either.
- **`ctx.programs`, `program()` and `handle()` are themselves unbuilt.** This draft stands on the stage 2 draft's API as written, including the port-as-data form from its revision block.
- **That a Program may be handed to two holders in one file** (the Sequencer's `.voice(lead)` and the workbench's `.part(lead)`). The stage 2 draft's client (b) says so in prose; its API section does not, and no probe can run it. Both clients here depend on it.
- **What a check that throws does today.** Recommendation 6 has a strict `ctx.programs` stop the check with a diagnostic; I did not read how `kit/define/grammar.js` treats a throw inside `check`.
- **A member's seam taken whole from the input it names.** A field tagged with one of the consumer's frames then appears on the producer's side of a wire. I reasoned that the wire converts nothing (one frame, both ends) and did not read `kit/compose/analyze.js` to see that the frame graph allows it. A holder sending a point in a stranger's frame is also a design question I leave open: the Sequencer's client sends only numbers and enums.
- **kit/compose's analysis without `record`.** `analyze.js` reads `part.record` for the extents, the Draw maxes and a runtime's rate (`grep -n "\.record" kit/compose/analyze.js`: nine lines). I assume each is one of the Dialect's own functions of the record and can be handed evaluated. The workbench language is the kit's own and may need more than a stranger is offered; I did not list what.
- **kit/run.** Per-member queues, `inputs.<port>.<member>`, a `declared` output read with no producer step, and a rebuild that changes a family's members: none was read in `kit/run` beyond its README. My proposal for the last (the rebuild fails, as a failed re-plan does) is by analogy with "Re-planning on a rebuild".
- **Whether a run checks a pushed record against its output's seam.** `kit/run/README.md` says counts are checked (N002); I did not find or probe a field check. The `to` family leans on the holder's own check for that.
- **A `required` input of a Program played alone** (the layout file with no workbench). Not probed.
- **The D, B, S and N codes named are families.** The numbers D024, D027, D031, B003 and B004 are today's codes with today's meanings widened; each "code of its own" is for the build leaf to number.
- **Seam limits for `declared`.** That seams have no optional field and no record union is read from `kit/seam/README.md`'s table, not probed. Whether real published facts fit (a list needs a max) is for the dogfood.
- **The clients' packages.** `drums`, and every slot, port, seam and view above, are invented; no such package exists, and the fm and grotesk sketches are not built. The alternative for client 1 is probe case 8g in shape only: its `set` and `rename` lines were not run with these names.
- **The probe's file is not tracked.** Its text is the appendix; rerunning it needs it saved under `local/` in a checkout.

## Questions for Ben

1. **A port with members, or fixed ports for now?** I recommend members (`each`, and `to` for a holder's routes). You would pick fixed ports (option (d)) if nothing new should land in the Definition API before the workbench Dialect does: the Sequencer then has a set number of channels, holds nothing, and plays an enum input one value only.
2. **`.wireEach`: in now, or every wire written?** I recommend it now, in the paper dogfood, because it is stated, prints as wires, and yields to any wire the author writes. You would leave it out if one call standing for several wires is the automatic behavior you meant, however explicit: the routing is then said twice, once in the holder and once per wire, and the unwired-member warning carries the weight.
3. **What a held Program publishes: a `declared` output, or a separate set of `reads`?** I recommend the output, and that `record` leaves `ctx.programs`. You would pick `reads` if a port should only mean a run-time crossing, or if you expect languages to publish trees.
4. **Page Layout alone cannot set a line with its fonts.** Under the ruling, the metrics cross a wire that only a workbench Program writes, so a layout file by itself builds and checks and shows no real page. I recommend accepting that: the workbench file is one file and is the product. You would reopen question 1 of the stage 2 draft, for value inputs only, if "import a font" must show pages from the layout's file alone.

## Rulings

**Ben, 2026-11-29, session 17.** The integrator put the four questions to him with [the dogfood's](2026-11-29-holder-dogfood-findings.md) evidence and this recommendation: take all four as the draft recommends, with `.leave` added, and keep an undelivered member a warning. Ben: "I agree—thanks".

1. **A port may have members** (`each`, and `to` for the inputs a holder names with handles). Fixed ports are passed over.
2. **`.wireEach` is built, with `.leave(<member>)`.** It is a call the author states, the plan prints each wire it stands for, and any member can be taken back by writing its wire or leaving it.
3. **A held Program publishes what a check may read as a `declared` output**, and `record` leaves `ctx.programs`. A separate set of reads is passed over until a language needs to publish a tree.
4. **A Page Layout file alone sets no line with its fonts**: the metrics cross a wire a workbench Program writes. Naming each face three times in the workbench file is left to stage 3.
5. **A `to` member that no `.wire`, `.wireEach` or `.leave` covers is a warning, not an error.** This overturns the revision block's third change. Why: the legs' agreement on an error is weak (the tasks told them to refuse it), and an error stops a half-built workbench from running, which is its usual state while it is being composed. The warning names the member and offers `.wireEach` or `.leave`. It may be promoted if warnings prove to be ignored. Where "The draft API" below says error for this case, read warning; the build leaf follows this ruling.

The revision block's other changes stand (the kit fills a default pushed to a `to` member; a `to` family is for Event inputs; a field's `options`; what a check may list).

## Appendix: the probe

Save as `local/ExXYO7-outputs.probe.js` (a name ending `.probe.js`, so `npm test` does not take it for a test) and run `node local/ExXYO7-outputs.probe.js`.

```js
import { defineDialect, defineGrammar, DefinitionError, exact, name, data } from "../kit/define/index.js";
import { compose } from "../kit/compose/index.js";
import { packageReference } from "../kit/package/index.js";

const show = (label, fn) => {
  try {
    const r = fn();
    console.log(`\n[${label}]\n  ${typeof r === "string" ? r : JSON.stringify(r)}`);
  } catch (e) {
    const ds = e instanceof DefinitionError ? e.problems ?? e.diagnostics : e?.diagnostics;
    const lines = Array.isArray(ds) ? ds.map((d) => `${d.code} ${d.message}`) : [`${e?.name}: ${e?.code ?? ""} ${String(e?.message).split("\n")[0]}`];
    console.log(`\n[${label}] refused\n  ${lines.join("\n  ")}`);
  }
};
const diags = (c) => { const ds = c.check(); return ds.length ? ds.map((d) => `${d.severity === "warning" ? "warning " : ""}${d.code} ${d.message}`) : "no diagnostics"; };

const leaf = { numberType: "f64", spaces: {}, targets: { js: { accepts: "*", compare: exact() } }, slots: {}, text: () => "" };
const root = (n, slots = {}) => ({ root: n, constructs: { [n]: { opens: [name()], slots } } });

const toneDialect = defineDialect({ ...leaf, name: "tone", state: { n: "f64" },
  ports: { in: { note: { seam: "Event<{ pitch: f64, level: f64 = 1 }>", note: "one note" } } } });
const tone = defineGrammar(toneDialect, root("tone"));
const drumDialect = defineDialect({ ...leaf, name: "drum", state: { n: "f64" },
  ports: { in: { hit: { seam: "Event<{ drum: 'kick' | 'snare' }>", note: "one hit" } } } });
const drum = defineGrammar(drumDialect, root("drum"));
const seqDialect = defineDialect({ ...leaf, name: "seq", state: { n: "f64" },
  ports: { out: {
    all: { seam: "Event<{ to: str, pitch: f64 }>", note: "every trigger, naming its target" },
    a: { seam: "Event<{ note: f64 }>", note: "channel a" },
    b: { seam: "Event<{ drum: 'kick' | 'snare' }>", note: "channel b" },
  } } });
const seq = defineGrammar(seqDialect, { ...root("seq", { param: { kind: "decl", args: [name("param"), data({ value: "number" })], as: "params" } }), params: { slot: "param" } });

show("8a", () => { defineDialect({ ...leaf, name: "x", state: { n: "f64" }, ports: { out: { plays: { each: "voice", seam: "Event<{ pitch: f64 }>", note: "n" } } } }); return "accepted"; });
show("8b", () => { defineDialect({ ...leaf, name: "x", state: { n: "f64" }, ports: { out: (record) => ({}) } }); return "accepted"; });
show("8c", () => String(seq("s").out.a.lead?.known));
show("8d", () => {
  const s = seq("s"), t1 = tone("lead"), t2 = tone("bass");
  const c = compose("w").part(s).part(t1).part(t2).wire(s.out.all, t1.in.note).wire(s.out.all, t2.in.note);
  return { diagnostics: diags(c), wires: c.build().wires.map((w) => `${w.from} -> ${w.to}, dropped ${JSON.stringify(w.dropped)}, fill ${JSON.stringify(w.fill ?? null)}`) };
});
show("8e", () => { const s = seq("s"), t1 = tone("lead"); return diags(compose("w").part(s).part(t1).wire(s.out.all, t1.in.note, { where: { to: "lead" } })); });
show("8f", () => { const s = seq("s"), t1 = tone("lead"); return diags(compose("w").part(s).part(t1).wire(s.out.a, t1.in.note, { rename: { note: "pitch" } }).wire(s.out.all, t1.in.note)); });
show("8g", () => {
  const s = seq("s"), t1 = tone("lead"), d = drum("kit");
  const c = compose("w").part(s).part(t1).part(d).wire(s.out.a, t1.in.note, { rename: { note: "pitch" } }).wire(s.out.b, d.in.hit);
  return { diagnostics: diags(c), plan: c.plan() };
});
show("8h", () => ({ before: seq("s").param.depth.known, after: seq("s2").param("depth", { value: 1 }).param.depth.known }));
show("10a", () => packageReference({ name: "tone", version: "0.1.0", dialect: toneDialect }));
show("10b", () => { defineDialect({ ...leaf, name: "x", ports: { out: { sizes: { seam: "list<f64, 8>", declared: (record) => record.sizes, note: "n" } } } }); return "accepted"; });
show("10c", () => { defineDialect({ ...leaf, name: "x", ports: { out: { size: { seam: "f64", from: (record) => record.size, note: "n" } } } }); return "accepted"; });
show("10d", () => {
  const d = defineDialect({ ...leaf, name: "x", frames: { px: { dims: 2, note: "pixels", extent: (record) => ({ min: [0, 0], max: [record.size ?? 0, 10] }) } } });
  const g = defineGrammar(d, root("x", { size: { kind: "decl", args: [data("number")], once: true } }));
  return g.lower(g("p").size(40).build()).seams?.extents;
});
```

# Report

## Difficulty

2: all four things have a declaration in the pages, but I had to guess how a stranger's data would arrive, and the kit's tests cannot reach my family ports.

## What I declared

In short, "API.md ▸ X" means `docs/kit/API.md`, section X.

### 1. Wire it

| Line | Told by |
|---|---|
| dialect: `reading: { each: "dial", seam: "Event<{ value: f64 }>", note }` | API.md ▸ Seams, "Port families": "A port may have members, one port for each name the Program declares" |
| dialect: `level: { each: "dial", seam: "f64", default: 0, note }` | same: "A family is an Event output, an Event input or a value input" |
| dialect: `passed: { each: "dial", seam: "Event<{ value: f64, limit: f64 }>", note }` | same: "`each: "<ns>"` names a namespace a `name("<ns>")`… declares" |
| grammar: `args: [name("dial"), data({…})]` | same, plus `name(ns)` under "Arguments" |
| runtime: `inputs.reading[name]`, `events.passed[name].push(…)` | API.md ▸ "Wiring and running a port family's members" |
| runtime: `inputs.$rev.level[name] != null` | run/README.md ▸ "What a step is handed": "`$rev` the revision of the producer snapshot each input read (null unwired…)" |
| runtime: `events: { in: { reading: 16, limit: 16 }, out: { passed: 16 } }` | API.md ▸ `defineRuntime`: "Every Event port needs its max". No page says how to choose a number for a part that takes from strangers |

There are two inputs per dial because a producer I don't know may push Events or offer a value, and an Event output cannot feed a value input or the reverse (as I read it). A workbench wires `.wire(<src>.out.<x>, <panel>.in.reading.rpm, { rename: … })` or into `level.rpm`.

### 2. Draw a label over it

| Line | Told by |
|---|---|
| dialect: `frames: { panel: { dims: 2, note, extent } }` | API.md ▸ Seams: `frames: {…}`; the note spells out where each dial is, so a composer can write `.edge` |
| ui: `views: { panel: { render: "./panel.js", frame: "panel", hits: "marked" } }` | API.md ▸ Views: "`frame`… needed to stack it", and "`hits`" ("marked" is the default; written to be explicit) |
| panel.js: one `<svg>` with no `viewBox`, text with `wb-at` | API.md ▸ "With a frame, write geometry once in frame units" |
| manifest: `"modules": ["panel.js"]` | package/README.md ▸ the manifest |

My view has no marked elements. The pointer behaviour of a label stacked on top is set by the label's own `hits` or the workbench's; I have nothing to declare for it.

### 3. Let a person play it

| Line | Told by |
|---|---|
| dialect: `limit: { seam: "Event<{ key: str, value: f64 }>" }` | define/README.md ▸ Declared Controls: "A keyed Control (`each`) adds `key: str` first in its record" |
| ui: `controls: { limit: { kind: "number", …, each: (record) => […] } }` | same: "`each: (record) => [{ key, label?, value?, to?, … }]`", "each entry's keys over the declaration's" |
| ui: `layout: split("column", [3, 1], "panel", "controls")` | API.md ▸ `layout` |
| runtime: `chosen` kept in state | API.md ▸ `defineRuntime`: "keep the last record in your state" |

The workbench must write `.wire(page.out.limit, <panel>.in.limit)` and show the generated `"controls"` view (or the part itself).

### 4. Run it with no clock

| Line | Told by |
|---|---|
| runtime: `clock: () => ({ demand: true })` | API.md ▸ `defineRuntime`; workbench/README.md ▸ "The clock": a part that must tick beside `.clock("none")` is S123 |

## What I could not find out how to declare

- **A reading in whatever unit the producer uses.** `f64` is untagged, and seam/README.md says a tagged leaf into an untagged one is S252. So a producer with `f64@<frame>` or a point cannot be wired to a dial. I found no "any unit" seam and no per-dial frame.
- **"Wire one of these two inputs, not both."** I could only write it in the port's note.
- **A test of a family port.** `wb show` lists `reading.<dial>` and `passed.<dial>`, but a manifest test naming them is refused: `K020 test passes-once: inputs[0].in is 'reading.rpm', which is not an Event input of the Dialect (its Event inputs: limit)` and `expect[3].events is 'passed.rpm', which is not an Event output of the Dialect (its Event outputs: none)`. run/README.md says an `in` input takes `name: "<port>.<member>"`, and package/README.md does not say that manifest tests cannot. "Event outputs: none" is misleading for a package that has an Event output family.

**So these are unverified:** receiving a reading on `reading` or `level`, pushing `passed`, the red "over" drawing, any wiring, stacking, the page Control and the no-clock run. The one shipped test (limit held to range, unknown key ignored) passes; the package checks clean. I did not see the picture. G001 to G003 were each refused with their code in a temporary `refusals` list, which I then removed.

## Where the pages made me guess

- START.md: "To play it, once it runs… Put a workbench file beside the package folders". The task forbids composing, and `wb check` sends nothing, so for family ports I had no way to play my own runtime.
- define/README.md, the kinds: `number` takes `min`, `max`, `value`. With `each`, I did not know whether the base declaration still needs them; I wrote placeholders `0, 1, 0` that each entry replaces.
- define/README.md: "A keyed Control… is its part's own", against workbench/README.md: "`page.out.<control>` into a part that declares `<control>` plays that part's Control." I assumed the keyed Control still needs that wire.
- define/README.md: "A state Control's records fold to the latest past its `perFrame`". I don't know if keyed instances fold separately or together (two dials' limits changed in one frame). I kept the default and did not test it.
- run/README.md: "`$rev` the revision of the producer snapshot each input read". I assumed `inputs.$rev.level.<dial>` is null while unwired, and used it to tell "not sent" from the default 0.
- Choices of mine where the task is silent: "passes" means going from at or under to over, including when the limit is lowered; a person's limit outlives a rebuild and overrides the Program's; at one instant a limit applies before a reading; at most 8 dials; each dial is a 100 by 100 cell.
- `check.sh` prints `G004 (check.sh): there is no REPORT.md`. G is also a letter a Dialect may take, and I had taken it.

## What I wanted to write and could not

- Tests such as `"in": "reading.rpm"` and `"events": "passed.rpm"`.
- One input that accepts either a pushed record or a value.
- A limit handle on the dial itself that changes the running state. As I read the pages, a Grip writes a param or a Program argument (a rebuild), not a runtime Event input, so I used the generated controls.

# Report

## Difficulty

**2.** Frames, views, ports and a demand clock are each told plainly, but "one thing per dial" is a port family for wires and a keyed Control for the person, and the pages do not join the two.

None of this has been run or built (R6): `./check.sh` only reads the files, and I checked them against the pages by reading.

## What I declared

### 1. Wire it

| Line of mine | The sentence that told me |
|---|---|
| `gauge.dialect.js`: `reading: { each: "dial", ... }` | API.md, Seams: "**`each: "<ns>"`** names a namespace a `name("<ns>")` or `program("<ns>")` of your Grammar declares" |
| `seam: "Event<{ value: f64 }>"` | API.md, Seams: "A package that others may compose with declares what it **offers** and **accepts**, in seam types every package shares" |
| `delivery: { keepLast: 1 }` | draft-api: "on an Event input, its `delivery`". That keepLast means "latest number" is my reading |
| `passed: { each: "dial", seam: "Event<{ value: f64, limit: f64 }>", ... }` | API.md: "A family is an Event output, an Event input or a value input; a value output with members is not built." |
| each port's `note` | draft-api: "each port's `seam` and `note`"; API.md: "**A note is required** on a tagged, Event, family or declared port" |
| `gauge.grammar.js`: `args: [name("dial"), ...]` | API.md: "`name(ns)` declares a name." |
| `gauge.runtime.js`: `inputs.reading[name]`, `events.passed[name].push(...)` | API.md: "`events.<port>` and `inputs.<port>` of a family hold one entry per member of the Program in force" |
| `events: { in: { reading: 1, ... }, out: { passed: 1 } }` | API.md: "**Every Event port needs its max** in `events`"; "each max is per member, per step" |

### 2. Draw a label over it

| Line of mine | The sentence that told me |
|---|---|
| `frames: { panel: { dims: 2, note, extent } }` | draft-api: "each frame's `dims` and `extent(record)`" |
| `views: { panel: { render: "./gauge.view.js", frame: "panel" } }` | draft-api: "each view's `frame`"; API.md: "needed to stack it" |
| `gauge.view.js`: one `<svg>`, no `viewBox`, text with `wb-at` | API.md: "Return one `<svg>` with no `viewBox` and no size." |
| the frame `note` giving each dial's place | API.md's snippet: `note: "<what the axes are and where the origin is>"`. Adding each dial's coordinates was my choice |
| no `hits`, no `edges` | draft-api: "reach what is under your view in a stack \| nothing, or `hits` on the view". My view has no marked element, and there is only one frame |

### 3. Let a person play it

| Line of mine | The sentence that told me |
|---|---|
| `limit: { seam: "Event<{ key: str, value: f64 }>", delivery }` | define/README: "A keyed Control (`each`) adds `key: str` first in its record" |
| `controls: { limit: { kind: "number", ... } }` | draft-api: "each Control, named by the Event input it plays, in `defineUI`" |
| `each: (record) => [{ key, label, value, min, max }]` | define/README: "`each: (record) => [{ key, label?, value?, to?, … }]` makes a keyed Control" and "each entry's keys over the declaration's" |
| `layout: split("column", [3, 1], "panel", "controls")` | API.md: "`layout`. ... over your views' names and the generated views' names" |
| `for (const change of inputs.limit) if (change.key === name) ...` | API.md: "A Control is an Event input. ... keep the last record in your state" |
| state field `limit` beside `declared` | none for `declared`; it lets a rewritten literal replace a played value |
| `events.in.limit: 8`, `keepLast: 8` | draft-api: "your runtime's `clock(record)` and its per-step `events` maxes". The number 8 is mine (one per dial) |

### 4. Run it where nothing moves on its own

| Line of mine | The sentence that told me |
|---|---|
| `clock: () => ({ demand: true })` | API.md snippet: "or { frame: true }, or { demand: true }"; compose paragraph: "every part's runtime steps on demand" |
| all changes happen in `step` from records; the view reads no time | draft-api: "the run steps only when an input arrives"; API.md: "no clock, no counter, nothing kept" |

### Choices about meaning

- "Passes" means strictly above the limit. One record is sent on the way up, whether a number or a new limit caused it, and none on the way down.
- A number outside the range is shown as sent; only the needle is clamped.
- A Program holds at most 8 dials (G001 checks the count, G002 the range, G003 the limit). The task gives no bound.

## What I could not find out how to declare

- **A dial's unit.** A port's seam is fixed in the Dialect, so every dial takes a plain `f64`. As I read seam/README ("a tagged leaf into an untagged one, or the reverse, is S252"), another package whose number is tagged `f64@<frame>` cannot be wired to a dial. I found no way to say "any unit", or to give a family member its own. This limits requirement 1.
- **A source that has only a value output.** "Send each dial its numbers" could come from a value or an Event. I chose Event. No page says whether a value output may feed an Event input, or whether a changed value input steps a demand-clock run. Declaring both per dial would give two ways to set one number, so I did not.
- **A Control on a family.** Families are "never in `seams.in`", so a Control cannot play `limit` per member. The dial is therefore named by text (`key`) on the `limit` input. A package wiring into it must write the dial's name as text (`set: { key: "..." }`), against the spirit of R4.
- **Where a dial is, as something a workbench can check or name.** Frames do not follow the Program the way ports do, so a label's author places it over a dial by arithmetic from my frame note.
- **The manifest.** The pages say a view's module is listed in `"modules"`, the runtime in `entry.runtime`, and tests in `tests`, but the format is in package/README, which I was not given, and the task does not list a manifest. I wrote none, so I wrote no tests, and I do not know how `import ... from "gauge"` finds my Grammar, UI and runtime.

## Where the pages made me guess

- "a Control is named by the Event input it plays" with "A keyed Control (`each`) adds `key: str`": I guessed the input must declare `key: str` itself, so that the dial can be told apart.
- "`number` | `min`, `max`, `value`" with "each entry's keys over the declaration's": I guessed the declaration still needs `min`, `max` and `value` (placeholders 0, 1, 0), and that an entry's `min` and `max` replace them.
- "`perFrame` defaults to 2 for buttons, 32 for triggers, 1 otherwise": I could not tell whether this is per instance or per keyed Control. I allowed 8 records a step.
- "A state Control's records fold to the latest past its `perFrame`": if folding ignores `key`, two dials changed in one frame would lose one change. I assumed it does not.
- "`inputs.<port4>.<name1>   // an input family: the value, or an Event input's records`": I assumed an unwired member, and the unwired plain input `limit`, read as an empty list.
- "Read a Program's declarations from `record` ... to carry its fields from step to step": I do not know whether a rebuild keeps state or runs `init` again, so `step` rebuilds the list from `record.dial` and carries values by name.
- "Import only from `"kit/define"` (anything else is D011): `defineDialect defineGrammar ... didYouMean DefinitionError BuildError`": the list omits `defineUI` and `split`. I followed the `defineUI` section's snippet, `import { defineUI, tabs, split, stack } from "kit/define"`.
- "`examples/*.js` ... `import { <builder> } from "../<lang>.grammar.js";`": the task puts `example.js` at top level, so it imports `./gauge.grammar.js`.
- "`extent: (record) => ...`": the width grows with the number of dials. I assumed a workbench's `.edge` offsets are written against that, so adding a dial does not move earlier dials.
- API.md's Seams section still describes `kit/compose`, `.frame(...)` and `stack(...)`; I took draft-api's `.edge` and page tree instead (R2). None of it touches package files.

## What I wanted to write and could not

- `controls: { <family input>: { kind: "number" } }`, one control per member of a family, with no `key` field.
- A seam that accepts a number in whatever unit the producer has, for example `f64@any`.
- A frame per dial (`frames: { dial: { each: "dial" } }`), so a label could be put on `panel.frame.dial.temperature` by handle.
- A value output per dial, "is over its limit", so a workbench that arrives late can read the present state and not only the crossing. Value output families are not built.

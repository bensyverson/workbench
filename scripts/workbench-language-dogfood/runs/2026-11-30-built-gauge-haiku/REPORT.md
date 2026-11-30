# REPORT: gauge (instrument panel)

## Difficulty

3 of 5. Every part of the task could be declared, and `./check.sh` passes for the package, but three things were either unavailable or only partly provable: an event bound that follows the number of dials (the dial count is data and `events` maxes are static), a test that exercises a value input (the reading), and the wiring, stacking and clock behaviour, which I could only read off the declarations, not play in a workbench (the task said I compose nothing).

## What I declared

Check status at hand-in: `./check.sh` reports the package and example clean and 1 of 1 test passing. Its last line is `G004 (check.sh): there is no REPORT.md` until this file exists. The package was not played in a workbench: I wrote none, as the task says.

### 1. Wire it (a dial's numbers in, the limit-passed signal out)

- `gauge.dialect.js` `ports.in.reading`: `{ each: "dial", seam: "f64", default: 0, note }`. A value-input family, one input per dial. Pages: API.md ▸ "Port families: ports that follow the Program" (`in: { <port4>: { each: "<ns>", seam, default: <v>, note } }`), and the run page's "a default when unwired".
- `gauge.grammar.js` `dial` slot: `args: [name("dial"), data({ min, max, limit })]`. This declares the namespace the family's `each` names. Pages: API.md ▸ `name(ns)` ("declares a name… unique across the whole Program"), and the `each: "<ns>"` rule ("names a namespace a `name("<ns>")` … declares").
- `gauge.dialect.js` `ports.out.passed`: `Event<{ dial: str, value: f64 }>`, no `from`. Pages: API.md ▸ Seams ("no from: a runtime pushes it") and Pitfall 10.
- `gauge.dialect.js` `ports.in.limit`: `Event<{ key: str, value: f64 }>`. Pages: API.md ▸ Seams, `in: { <event-in>: { seam, note, delivery } }`.
- `gauge.runtime.js` `events: { in: { limit: 8 }, out: { passed: 16 } }`. Pages: API.md ▸ "A runtime: `defineRuntime`" and D033 (every Event port needs its max).
- `gauge.runtime.js` `step`: reads `inputs.reading[d.name]` and `inputs.limit`, pushes `events.passed.push({ dial, value })`. Pages: API.md ▸ "Wiring and running a port family's members" (`inputs.<port4>.<name1>`), run page ▸ "What a step is handed", and API.md's `events.<event-port>.push(...)`.

### 2. Draw a label over it (stacking, in the panel's own units)

- `gauge.dialect.js` `frames.panel`: `{ dims: 2, note, extent: (record) => ({ min, max }) }`. Pages: API.md ▸ Seams (`frames: { <frame1>: { dims, note, extent } }`), and the "extent … one number per dim" rule.
- `gauge.ui.js` `views.panel`: `{ render: "./gauge.view.js", label: "dials", frame: "panel", hits: "marked" }`. Pages: API.md ▸ Views (`views: { <view>: { render, label, frame, hits, … } }`) and "`hits`: what a stacked view takes of the pointer".
- `gauge.view.js` `render(snapshot)`: labels use `wb-at="0 <y>"` with pixel `dy`, geometry in frame units, and `wb-control` segments. Pages: API.md ▸ Views, "With a frame, write geometry once in frame units", and view/README.md ▸ "The frame rule, done by the shell".
- `gauge.ui.js` `hits: "marked"` is stated explicitly, so only the marked segments take the pointer in a stack. Pages: API.md ▸ `hits`, and workbench/README.md ▸ "A stacked view and the pointer" (a label over a chart is the example given there).
- `gauge.view.js` is listed under `modules` in `wb-package.json`. Pages: API.md ▸ "`modules` must be exactly the trusted modules the UI names" and K015.

### 3. Let a person at the page play it (change a dial's limit while it runs)

- `gauge.ui.js` `controls.limit`: `{ kind: "number", label, min: 0, max: 100, value: 0, each: (record) => [ { key, label, value, min, max } … ] }`, one keyed instance per dial. Pages: define/README.md ▸ "Declared Controls" (`each` makes a keyed Control whose record gains `key: str`), and the kinds table (`number` keys `min`, `max`, `value`, record `Event<{ value: f64 }>`).
- `gauge.view.js` segments: `wb-control="limit"` with `wb-value='{"key":…,"value":…}'`, one per eighth of a dial's range, each value computed from the snapshot's `min` and `max`. Pages: API.md ▸ "Gestures are attributes" (`<element> wb-control=… wb-value=…`: a click sends the record), and "draw one element for each thing a person may point at".
- `wb-package.json` `tests[0]`: an `in: "limit"` record, expecting `dials[0].limit` and `dials[1].limit` at two instants. Pages: package/README.md ▸ "Tests", and API.md ▸ "A runtime" ▸ "Testing it".

### 4. Run where nothing moves on its own

- `gauge.runtime.js` `clock: () => ({ demand: true })`. Pages: API.md ▸ "A runtime" (`clock: (record) => ({ tick } | { frame: true } | { demand: true })`), and run/README.md ▸ "A demand part" (it steps only when an Event or a changed value arrives).
- The panel makes no clock of its own; its `step` reads only `state`, `inputs` and `events` and keeps nothing outside them. Pages: API.md ▸ "A runtime" ("`step` returns the next state and keeps no other memory"). Whether a workbench gives `.clock("none")` is the composer's: workbench/README.md ▸ "The clock" says a demand part is compatible with it.

### Package structure

- `wb-package.json`: `name`, `version`, `kit: "0.5"`, `entry` (four paths), `modules`, `examples`, `tests`, `files` (written by `./hash.sh gauge`). Pages: package/README.md ▸ the manifest table (`kit` is `"0.5"` in that page).
- `example.js`: one Program `gauge("boiler")` with three dials `temp`, `pressure`, `flow`. Pages: API.md ▸ "A Program" (`export default ($) => <builder>("<name>")…`).
- `gauge.dialect.js` uses `defineDialect`, `list`, `opt`, `struct` from `kit/define`. The state's list has no `max`, which the page allows only in a Dialect's `state` (API.md ▸ "Types").
- `gauge.grammar.js`: one decl slot `dial`, marked `required: true` (API.md ▸ "Slot options"), with a per-call check (G001) and a root check (G002, at most 16 dials, so the `passed` max of 16 is true).

## What I could not find out how to declare

1. **A per-step bound that depends on the number of dials.** `events.out.passed` must be a static whole number (D033). Each step could cross up to one record per dial, and the dial count is data. I bounded the dials at 16 with a root check (G002) and set the max to 16 to match. Nothing on the pages says a max can follow the Program.
2. **A value input's "no sender yet" state.** `reading` must be a number (the default), so a dial before any sender shows 0, not "no reading". The state field `reading` is `opt("f64")`, and it is null only before the first step. I could not write a value input whose default is null.
3. **Testing the reading.** The package's tests can send only Event inputs. package/README.md ▸ Expectations says "`in` names an Event input of the Dialect (a value input is refused for now)". So the core behaviour, a reading passing its limit and the `passed` record, has no test the kit can run. I could only test the limit change. This is the main gap in what I can show.
4. **A native number input in a framed view.** The view uses clickable segments. The pages say the shell puts HTML "again inside a `<foreignObject>`" (view/README.md ▸ "The markup"), but no page shows how to write one with `wb-at` in a framed view, so I did not try.
5. **Anything that needs a workbench.** I was told to compose nothing, so the wiring (`.wire`), the stack (`.show({ stack })`) and `.clock("none")` are declared here but not played in a workbench. `wb show gauge` confirms the ports, view and control, and `wb show gauge/example.js` shows `page.out.boiler.limit` wired to `boiler.in.limit`.
6. **The render check.** `check.sh` printed no view findings. Its last line does not say whether the render check (W-codes) ran in this harness, and I could not confirm that it did. I rendered the view once by hand in Node and read the markup; it is well formed and its segment values fall within each Control's range.

## Where the pages made me guess

1. **Value-input default.** API.md ▸ Seams: `<value-in>: { seam, default: <v>, note }`, and the run page says "a default when unwired". The pages don't say what a family member should default to for a panel. I picked `default: 0` and wrote the note to say so.
   - Why this and not `required: true`: `required` made the example fail to build alone. The kit said:
     > `H008 test limit-change-moves-one-dial: could not run: its example example.js does not build alone: S113 the required input boiler.in.reading.temp (f64) has no wire; S113 the required input boiler.in.reading.pressure (f64) has no wire; S113 the required input boiler.in.reading.flow (f64) has no wire`
     > `  fix: undefined`
   - From `wb check`, the same H008 said: `fix: make the package do what test "limit-change-moves-one-dial" expects, or correct the expectation in gauge/wb-package.json`. That fix would have been the wrong one: the cause was `required`, not the expectation. I changed `reading` from null to 0 in the test because the default changed the behaviour, not because of this message.
   - The `package` check's `fix: undefined` is a tool message with no remedy in it.
2. **"Passes its limit".** The pages don't say whether `passed` fires on each reading above the limit or only on the crossing. I fired on the crossing (`over && !d.over`), so a reading that stays above is not repeated, and a lowered limit that a reading is already above does fire.
3. **Keyed Control entries.** define/README.md ▸ Declared Controls: `each: (record) => [{ key, label?, value?, to?, … }]`. The `…` is not explained, so I assumed a keyed entry may set `min` and `max` to each dial's range. The check accepted it; I could not confirm the page enforces it.
4. **`required: true` on a decl slot.** API.md shows `required: true` on a decl slot without saying what it asserts beyond "a program with none is B005" (given for child constructs). I assumed the same for the root's decl slot.
5. **Out-of-range limit records.** The pages say the host refuses an out-of-range Control value, but say nothing about an Event record from another package carrying a limit outside the dial's range. I apply it unclamped and let the view clamp for drawing only.
6. **Where the `passed` max of 16 comes from.** I tied it to the root check's 16-dial limit (G002). The pages don't say that is the right way to bound a per-dial event.

## What I wanted to write and could not

- A bound on `passed` that follows the dial count (gap 1 above).
- A value input whose default is "none yet" (gap 2).
- A test that sends a reading and expects a `passed` record (gap 3). It needs value inputs in `tests`, which the package page says are not built.
- A native number box for the limit inside the framed view (gap 4).
- A Grip on the limit mark, dragged to change it. I did not try it: the Control already lets a person set a limit, and I did not find a page that shows a Grip targeting a field of a `dial(...)` call's record. The Control is the one way I declared it.

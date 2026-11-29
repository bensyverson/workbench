# REPORT: the orbits language

## 1. Difficulty

3 of 5. The language's own shape (a Program that holds instruments, and markers that name a held input by handle) fits the draft, but the draft and pages leave several things open (listed in 5 and 6), and file 2 cannot be an orbits Program as `task.md` describes it.

## 2. What my language sends and takes

**Sends: `plays`, an Event output, a `to` family** (`lang.dialect.js`, `ports.out.plays`). It follows the Program: one member per distinct instrument input that some marker names with a handle, named `<instrument>.<input>` (for example `lead.note`, `kit.hit`). Its seam is the input's own seam, so I wrote no seam. Each time a marker passes the top, the runtime pushes that marker's values into `events.plays["<part>.<name>"]`.

**Takes: nothing through a port.** The instruments are not inputs of the orbits Program. They come in through `.instrument(<program>)`, a `program("instrument")` argument, and markers name their inputs through `handle("in", { of: "instrument" })`.

What I tried first and why I moved off it:
- *Fixed Event outputs in the Dialect* (one `notes` port, one `hits` port). Rejected: the set of instruments and their seams is per Program. `notes` would not carry `drum`, and `hits` would not carry `pitch`, and a Program may name any instrument.
- *An `each` family* (`ports.out.plays: { each: "instrument" }`). Rejected: `each` gives one member per declared name with one seam for all members, and `each` takes a `name()` namespace, not a `program()` one. The instruments' inputs have different seams.
- *A `to` family over `program("instrument")`* (chosen). It gives one member per input a marker actually names, with that input's seam, and the desk wires them with `.wireEach`.

I used the draft's `ctx.programs` (Part 3) for the checks and no runtime port for facts about the instruments.

## 3. Deliveries

File 1 is an orbits Program alone and has no deliveries. Files 2 and 3 are desk Programs (see 5.14).

File 2 (`examples/2.js`):
- `.part(song).part(lead).part(kit)`: each Program a member names must be a part of the desk, and the same value is passed each time so it is built once.
- `.wireEach(song.out.plays)`: one line for both members, `song.out.plays.lead.note` to `lead.in.note` and `song.out.plays.kit.hit` to `kit.in.hit`. I chose `.wireEach` because nothing needs treating differently, so the three files are shortest that way.

File 3 (`examples/3.js`):
- `.part(song).part(lead).part(pad).part(kit)`: as in file 2, with the second tone.
- `.wire(song.out.plays.kit.hit, kit.in.hit, { delay: true })`: the drums' member gets its own `.wire` because only it is to arrive one step late. A `.wire` on one member leaves `.wireEach` alone for the others.
- `.wireEach(song.out.plays)`: wires `song.out.plays.lead.note` and `song.out.plays.pad.note` to their inputs, and skips the drums member because it has its own `.wire`.

Why not `.wire` for every member: it is the same result with more lines, and the draft says `.wireEach` is exactly these wires.

## 4. Facts about another Program

- **A check (`lang.grammar.js`, root `check`) reads `ctx.programs[h.part].in[h.name]`**, where `h` is the marker's handle record. From it the check reads `kind` (`"event"` or `"value"`), and for an event input `fields`, each field's `type` and `default`. Where: the draft's Part 3, "Reading a held Program in a check", and its `fields` port data. It could: all the facts above are data the draft lists.
- **The runtime (`lang.runtime.js`) reads nothing about another Program.** It needs the marker's handle record form `{ part, side, name }` to name the member, and that comes from the orbits record, not from the instrument.

## 5. Where the draft or the pages made me guess

1. Draft Part 3: `in.<input>.fields` "`{ seam, kind: "event" | "value", fields: { <field>: { type, default? } }, note }`". The pages say nothing about a **value** input's `fields`. I assumed `kind: "value"` and no `fields`, and checked `bend` as one number under the key `value`.
2. Draft Part 3: `fields: { <field>: { type } }`. It does not say what `type` is as text. I assumed the seam text (`"f64"`, `"str"`, `"bool"`, or an enum such as `'kick' | 'snare' | 'hat'`) and parse the enum by splitting on `|`. For a type I do not recognise, the check passes it (`fitsType` returns `true`); the instrument's own checks then stand.
3. Draft Part 2 and 3: "What your runtime pushes must be a whole record of that input: ... fill a field they left out from its `default`." API.md says "A wire from a producer whose record lacks it fills your default into every record". I chose the wire (the API's way), so the runtime pushes the marker's values as written. For `{ pitch: 60 }` the wire fills `velocity`.
4. API.md, `.wire(... { delay: true })`: "delay" is listed with no meaning. It points to `compose/README.md`, which is not in this folder, and I did not look elsewhere. I read `delay: true` as "arrives one step late", as `task.md` says.
5. API.md, `defineRuntime`: `clock: (record) => ({ tick: <seconds> })`, and `.clock("display")` is the desk's default. The pages do not say whether a desk's display clock overrides my `tick`. I wrote `tick: 0.01`.
6. API.md, `events: { out: { <event-port>: <max> } }`: "each Event port's most records per step". The max is a constant in `defineRuntime`, so it cannot depend on how many markers a Program has. I wrote `64`.
7. API.md, `defineRuntime`: "a state that fits your Dialect's state". My Dialect has no `state`. I assumed an empty state (`init: () => ({})`) is allowed.
8. API.md, `defineDialect`: `ports` belongs in the Dialect, and a `to` port names a Grammar namespace. I put `ports.out.plays` in the Dialect and named `"instrument"`.
9. Draft: the `to` handle is `<part2>.out.<port3>.<part>.<input>`. I used `song.out.plays.kit.hit` as written.
10. API.md, `data("number", { min, below })`: the pages give `min`/`max` and `above`/`below` as separate examples. I assumed `min: 0, below: 360` may be combined.
11. `required: true` is shown for a child construct (B005). I put it on the `instrument` decl slot and assumed it also requires one `.instrument(...)` call.
12. `record.marker` with no markers: I assumed `{}` and guarded it with `?? {}`. The same for `record.orbit`.
13. Task, not the kit: `task.md` gives no tempo. I decided one beat is one second, and an angle is in degrees with 0 at the top, clockwise. The radius is kept because the task asks for it, but nothing in my runtime uses it.
14. **`task.md` file 2 and 3**: it calls the file "an orbits Program". The draft says only a desk Program makes Programs run together, and a held Program is not run. So the file a person opens is a desk Program that holds the orbits Program and the instruments. I wrote it that way and did not make the orbits file itself run.
15. The `events` `to` handle form, `ctx.error` with `at: { slot, name }` from a root check, and `ctx.programs[h.part]` inside a root check: I assumed each works as the draft says, that the root check sees every held Program (draft: "the root's sees them all").

## 6. What I wanted to write and could not

- **A refusal of a marker that plays something that reaches no instrument, in files 2 and 3.** My language cannot see the desk's wires. The kit's answer is a warning, not a refusal, for a `to` member no wire carries ("a warning with an S code of its own", draft table). If the desk wires with `.wireEach` but names a Program that is not a part, that is B004/B003. Nothing I write can make it an error, because the desk Program has no checks of mine.
- **A per-Program `events` max.** I wanted the max to be the number of markers that play one instrument at one moment. The pages make it a constant in `defineRuntime`.
- **A tempo key.** Not in the pages, and `task.md` does not give one. I did not invent one.
- **An orbits Program that is itself opened and heard.** That would need the orbits Program to be a desk, or the pages to let a held Program run. Neither is in the pages.
- **Checking the drum seam's values from the Program's text, instead of parsing `type`.** I wanted a typed field, not text I split.

## 7. Who is in control

- **The desk's wiring decides who hears what.** Nothing in the orbits files sends a note anywhere. A member a desk does not wire is silent, with only a warning.
- **The author of files 2 and 3 controls the `delay` on the drums.** Removing `{ delay: true }` moves the drums back to on time, and that is one line.
- **The runtime's tick is 0.01 s.** It decides how finely passes are found, and it is the author's to change in `lang.runtime.js`, which the desk may override (see 5.5).
- **The 64-record bound.** More than 64 records of one member in one step is overflow in the desk's queue, which the composition should refuse (S116, if the reliable queue overflows). I could not verify this on paper.
- **Time is in beats, one beat per second.** Changing one line of `lang.runtime.js` changes the tempo for every orbit at once.
- **Angles are in degrees, 0 at the top, clockwise.** A marker's `angle` is read the same way for every orbit.
- **Who can change what by editing one line:** the author of a Program can add or remove a marker, move an angle, or change a value. The author cannot make a marker play without a desk wire, and cannot make a Program with an unknown field or a missing required value build (the orbits checks refuse it).
- **Defaults are filled by the wire, not the runtime.** A marker that leaves out `velocity` gets the instrument's default (1) only because the wire fills it. If a desk wires the member some other way that does not fill defaults, the instrument receives the record without `velocity`, and that is not refused by anything I wrote.

## 8. Mistakes refused

| Mistake (`task.md`) | What refuses it |
|---|---|
| A marker on an orbit the Program does not declare | The kit: `ref("orbit")`, B003 with a did-you-mean |
| A marker that plays an instrument the Program does not name | The kit: `handle("in", { of: "instrument" })` names no held Program, B003, resolved forward |
| A thing the instrument cannot be told to do (e.g. `lead.in.foo`) | The kit: the handle's member is not declared by the instrument's Dialect, B003 with the members it has |
| A value the instrument does not take for it (e.g. `{ volume: 1 }`) | My check, O001 (the field), with the fields it takes in the tip |
| A value of the wrong type (e.g. `{ drum: "clap" }`, `{ pitch: "high" }`) | My check, O003, with the type in the tip (enum and `f64` / `str` / `bool` parsed from `type`) |
| A needed value left out (e.g. `{ velocity: 1 }` with no `pitch`) | My check, O002 (a field with no `default` and not given) |
| A value input given something other than `{ value: <number> }` | My check, O005 |
| An orbit with no marker | My check, O004, at the orbit |
| A period of zero | The kit: `data("number", { above: 0 })`, B004 (the kit's own message; I could not write a custom one with a fix) |
| In files 2 and 3, something a marker plays that reaches no instrument | Not refused by my files. The kit warns (S code) for a `to` member no wire carries; a `.wireEach` naming a Program that is not a part is B004/B003. See 6 |

The orbits checks read the held instruments' data (`ctx.programs`) and so run only when every held Program builds.

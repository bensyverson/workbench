# REPORT

## 1. Difficulty

**3 of 5.** The package itself was short (a Dialect with one state and one output family, a Grammar with three slots and one check, a runtime of about 20 lines), and every refusal the task lists could be written with the kit. The friction was in the pages (several import names and a family rule had to be inferred) and in verification: the headless run shows that the composition builds and steps, but not what was played, so I could not confirm the timing or the sound (see 6).

## 2. What the languages send and take

- **orbit → instrument (Event).** Declared in `orbit/orbit.dialect.js` as `ports.out.plays: { to: "inst", note }`, a family with one Event output per instrument input that a marker names (`plays.<part>.<input>`). The instrument is held by `program("inst")` in `orbit/orbit.grammar.js` (`instrument` slot, `required: true`). Each marker takes `handle("in", { of: "inst", kind: "event" })`, so it names an input of a held instrument, and the record of that handle is `{ part, side, name }`. The values are `data(recordOf(oneOf("number", "string", "boolean")))`, and the marker's `check` runs `seamProblem(ctx.programs[h.part].in[h.name], values)` to judge them against that input's seam.
  - *What I tried first:* I did not try a single Event output with a `target` field; I went straight to the `to` family, since the kit's family gives one output per input and `.wireEach` wires them. Why I settled there: the kit checks the handle at the call (kind, part, name), so a value input or a misspelled name is refused at the marker, and the glue does not have to repeat the wiring per instrument.
  - *Value shape:* I took the values as a free record and let `seamProblem` judge them. This means the Grammar does not say which fields an instrument takes; the instrument's own seam does, and it is checked at build.
- **instrument → orbit.** Nothing. Tone and drums each take Events and send only a value `audio` output, which the orbit does not read.
- **orbit's own state** (`at`, `plays`) is for `text(state)` only. Ring radius and period are data in the record and are read by the runtime (period only).
- **Glue → parts.** The glue wires each member of `rings.out.plays` to its instrument's input (see 3).
- **Audio.** `tone.audio` and `drums.audio` are value outputs. Nothing in the three files reads them, because I found no kit channel to a sound device (see 6).

## 3. Deliveries

All lines are in the three play files (`play1.js`, `play2.js`, `play3.js`).

- **play1.js:** `.wireEach(rings.out.plays)`. One line delivers every member of the `to` family, here `plays.synth.note`, to `synth.in.note`. I used the family's own expansion so that a marker's instrument need not be written again in the glue.
- **play2.js:** `.wireEach(rings.out.plays)`. It covers `plays.synth.note` (notes, to tone) and `plays.kit.hit` (kicks and snares, to drums), so the same line does both. Both instruments are `.part`s.
- **play3.js:** two lines.
  - `.wireEach(rings.out.plays)` covers `plays.bass.note` and `plays.lead.note`.
  - `.wire(rings.out.plays.kit.hit, kit.in.hit, { delay: true })` makes the drums arrive one step late. A `.wire` naming a member makes `.wireEach` skip it, so there is no double wire. I took `delay: true` to mean one step late; the compose page says only that it "makes the consumer read the previous instant's snapshot, which breaks a cycle". I did not check that it delays Event records by one step, since I could not observe the run (see 6).

The glue's `.part(...)` lines are not deliveries, but each instrument must be a part, or the wire is refused (see 8).

## 4. Facts about another Program

- **The instrument's input kind, name and seam** (the Event inputs `note` and `hit`, and their fields): read by the marker check through `ctx.programs[h.part].in[h.name]` (API.md, "A check that reads a held Program"), and by the handle's `kind: "event"` check at the call. **Could**: yes, both were refused correctly when wrong (see 8).
- **The names `note` and `hit`, and the drum names `kick`, `snare`, `hat`**: from `tone/README.md`, `drums/README.md` and the `tone.dialect.js` / `drums.dialect.js` sources, which I read. **Could**: by reading, not by code. Nothing in the kit lets the orbit Program ask an instrument what it takes except the seam.
- **Each instrument's per-step maximum on its Event input (8)**: my `events: { out: { plays: 8 } }` in `orbit.runtime.js` was copied by hand from `tone.runtime.js` and `drums.runtime.js` (both `events.in` 8). **Could not** read it from the kit: `ctx.programs` does not carry the runtime, and the orbit's runtime has no call that returns another Program's max. The kit's S116 check then confirmed the match.
- **The instrument's tick** (1/8 s): from the same runtime files. Not otherwise readable.

## 5. Where the pages made me guess

- **`docs/kit/START.md` and `docs/kit/API.md`, line 7**: "Import only from `"kit/define"` … `defineDialect defineGrammar vector scalar exact tolerance list opt struct union enumOf object name ref data lambda rest oneOf recordOf listOf didYouMean DefinitionError BuildError`." This list leaves out `program`, `handle`, `seamProblem` and `defineRuntime`, which the same pages use. I imported all four from `"kit/define"`, which worked. The list is wrong or incomplete.
- **`program("<ns>")`** (API.md, `defineGrammar` arguments): the page gives no import line. I used `kit/define`; it worked.
- **`data({ radius: "number", period: data("number", { above: 0 }) })`**: the page says a number takes bounds "also inside a shape", but shows only the top-level form. I guessed the nested form. It worked (`period: 0` was refused: "0 is not above 0").
- **Message without a fix**: for a missing or wrong `seamProblem` value (`O002`), the kit prints no `fix:` line, so the message does not say what to write. The task asks for a message that says what to write. I could not supply a fix from the Grammar, because `ctx.error` takes `tip` and I did not pass one. This is partly my omission; I should have passed a `tip` in the marker check. I did not go back to add it, and I note it as a gap in my package rather than the kit.
- **`to:` family rule** (Dialect, "`to: "<ns2>"` names a `program("<ns2>")` namespace with a `handle("in", …)` place; every such place takes `kind: "event"` and one input (D031)"): ambiguous between "the place takes kind event" and "the input must be one". I used `kind: "event"` on the handle and one input per marker. No D031 fired.
- **Beat length**: "You choose how long a beat is." I chose 0.5 s and put it as a constant in `orbit.runtime.js`. The pages give no place for a package-wide constant that is not a param. I did not look for one.
- **`clock`**: the runtime page says `{ tick: <seconds> }` with "the step length your spec wants". I picked 1/8 s to match the instruments, which the S116 check then required (see 6).
- **`.show(...)`**: the compose page says `.show` is "one thing, once" but does not say whether it is required. I wrote `.show(rings)` in all three files. I did not test without it.
- **`wireEach` and `delay` on an Event**: see 3.

## 6. What I wanted to write and could not

- **A record stamped with its crossing time.** A marker passes the top at a time between two steps, but a record pushed in a step is stamped with that step's time, so markers play on the 1/8 s grid. A finer tick is refused: with `tick: 1 / 64`, `play1.js` fails with **S116**, "rings.out.plays.synth.note → synth.in.note can hold 64 records when synth steps (8 rings steps of at most 8 each between two synth steps …)". I tested this and restored the 1/8 s tick. There is no way to push a record at an earlier instant, so the quantisation is a fact of the kit, not a choice of mine.
- **Seeing what was played.** `wb run … --json` reports `parts` with `state: "running"` and `at: null`, `played`, and `diagnostics`. It does not report state, outputs or events. So I could confirm that the three files build and step without stopping, but I could not confirm that any note or hit was pushed, at what time, or that the instrument counted it. The timing arithmetic I checked by hand (for example, the 0° marker on a 4-beat orbit at 0, 2, 4 s; the 180° marker at 1, 3 s; the 90° marker on a 2-beat orbit at 0.75, 1.75, 2.75, 3.75 s).
- **Hearing it.** "Both are heard doing what the markers say" needs the instruments' `audio` outputs to reach something that makes sound. I found no kit output for that, and the headless run has no sink. I did not write one.
- **A test of the orbit's timing inside the package.** A test runs one example alone, and an example may import only `kit/define` and its own files (K007). So an orbit example cannot hold an instrument, and no `tests` entry could check its markers. I did not add tests.
- **Marker counts per step.** I wanted to say how many markers may cross one instrument input in one step. The runtime's per-member maximum is 8; more than 8 crossings in one step would stop the orbit part with N002 at run time. I reasoned this from the API but did not trigger it.
- **A warning as a refusal.** The task says a marker that plays something that reaches no instrument must be refused or reported. The glue's `.wireEach` leaves an unwired member as a warning (S126), not an error (see 8). A Grammar cannot see wiring, so the orbit cannot refuse it itself.

## 7. Who is in control

- **The glue decides where each marker's output goes.** `.wireEach(rings.out.plays)` wires every member; a `.leave` or a missing wire silently drops that member's output (a warning only). The orbit Program cannot prevent it.
- **The glue sets the drums' delay**, not the orbit Program. A marker plays `kit.hit` late only because `play3.js` says so.
- **The tick and the queue size come from the instruments' rates.** The orbit author cannot raise the tick, because S116 refuses a finer one unless the instrument's `events.in` max changes, and that is in another package (R2 forbids me to change it).
- **The beat length is a constant in the runtime file**, not a parameter of the Program. A person who wants a different tempo must edit `orbit.runtime.js`, and nothing in the `.orbit(...)` lines shows it.
- **Overflow**: the orbit's `events.out.plays` max is 8 per member per step. A step with more crossings on one instrument input is an N002 on my side (untested; see 6).
- **Timing**: the kit runs steps at the 1/8 s tick and orders records within a step. The step at which a crossing is noticed (and so the record's time) is chosen by the kit's clock, not by the marker.

## 8. Mistakes refused

Each message is copied from `./check.sh <file>.js`. All scratch files (`bad-*.js`) were deleted after the check.

1. **A marker on an orbit the Program does not declare** (`.marker("loww", …)` with `orbit("low")`):
   `error B003 … orbit 'rings', .marker: argument 1: there is no ring 'loww'. Did you mean 'low'?` · `fix: name one of: low`.
   It also printed a second error, `O003 orbit "low" has no marker, so it plays nothing`. That is a cascade: the misnamed marker is dropped, so the real orbit looks unused. The message is misleading.
2. **A marker that plays an instrument the Program does not name** (`other.in.note` where only `synth` was handed over with `.instrument`):
   `error B003 … .marker: argument 3: this Program holds no inst 'other'.` · `fix: hand the Program over, before or after this call: .instrument(other)`.
3. **A thing the instrument cannot be told to do**:
   - a value input (`synth.in.bend`): `error B003 … 'bend' is a value input of synth; this takes an Event input: 'note'.` · `fix: name one of synth's: synth.in.note`;
   - a misspelled input (`synth.in.nope`): `error B003 … synth has no input 'nope'. Did you mean 'note'?` · `fix: name one of synth's inputs: note, bend`.
   (The `bend` line also gave `error B004 … .marker: argument 4: expected an object, got 1` because my test file passed a number; the check was right.)
4. **A value the instrument does not take**: `{ pitch: "high" }` on tone:
   `error O002 … 'pitch' is "high", not a f64`. **No `fix:` line was printed.**
5. **A needed value left out**: `{ velocity: 1 }` on tone (no `pitch`):
   `error O002 … 'pitch' is missing and has no default`. **No `fix:` line was printed.**
6. **An orbit with no marker**: `error O003 … orbit "empty" has no marker, so it plays nothing` · `fix: add a .marker("empty", <angle>, <part>.in.<input>, { … }), or remove the orbit`.
7. **A period of zero**: `error B004 … .orbit: for 'low', argument 2, key 'period': 0 is not above 0` · `fix: give a value above 0`.
8. **Something a marker plays that reaches no instrument, in a file a person opens**:
   - the instrument is held but not added as a part (`.part(synth)` left out): `error B003 … .wireEach: rings.out.plays.synth.note names synth.in.note, and 'synth' is not a part of this composition: every Program a member names is a part` · `fix: add the Program 'rings' holds: .part(synth)`. The fix names the wrong Program: it should say `synth`.
   - the instrument is a part but nothing wires its member (`.wireEach` left out): **warning S126**, `rings.out.plays.synth.note is sent by 'rings' and neither delivered nor left … nothing is delivered from it` · `fix: write .wire(rings.out.plays.synth.note, synth.in.note), or .wireEach(rings.out.plays) …`. The composition still builds and runs, and exit status is 0 (`0 violations, 1 warning`). This is a report, not a refusal.

# Report: orbits

## 1. Difficulty

**3.** The sending design fell straight out of the draft's `to` family, but the draft asks a runtime to fill another Program's field defaults and gives it no way to read them.

## 2. What my language sends and takes

**Takes:** no ports.

**Sends:** one declared output, `ports.out.play: { to: "instrument", note }`. It **follows the Program**: one Event output for each distinct instrument input that a marker names (`play.lead.note`, `play.beat.hit`). Each member's seam is the seam of that input. There are no audio ports; instruments make their own sound.

A marker is written `.marker("<orbit>", <degrees>, <instrument>.in.<input>, { <values> })`. The thing to be done is a handle.

- **What I weighed first:** fixed ports (`note`, `hit`). They only work for `tone` and `drums`, and the task allows any language that takes events. They also cannot tell two `tone`s apart without a field no instrument has.
- **Then:** an `each: "instrument"` family. It has one seam for every member, so it fails for the same reason.
- **Settled:** `to`. A handle gets the kit's own B003 and did-you-mean for a wrong instrument or input, and the sent seam is right by construction. Text such as `"lead.note"` would have needed my own resolving check.

**Other choices**
- Angle: degrees, such that a marker first reaches the top after `degrees / 360` of the period. So 0 plays on beat 0 and 90 a quarter of the way through.
- `.tempo(<bpm>)` is required, since periods are in beats.
- Limits (mine, not the task's): tempo 20 to 300, `beats` at least 0.25, at most 16 markers on one input. They exist so that a fixed per-step max (16) is true.
- `radius` is checked and recorded but unused: I wrote no picture (no `defineUI`, no view), so nothing draws the turning circles. The task listed only the Dialect, Grammar, playing runtime and files.

## 3. Deliveries

**File 1:** none. The Program holds a `tone` and names its input. Holding is not running, and naming sends nothing, so this file is silent by itself.

**File 2**
- `.wireEach(score.out.play)`: both members (`lead.note`, `beat.hit`) go to the inputs the markers name. The markers already say where everything goes, so writing `.wire` lines would repeat them, and a repeat can disagree with the marker.

**File 3**
- `.wire(score.out.play.beat.hit, beat.in.hit, { delay: true })`: the one delivery that differs. It is written out so that the lateness is visible on its own line.
- `.wireEach(score.out.play)`: `lead.note` and `bass.note`. By the draft it leaves `beat.hit` alone, because a `.wire` already starts there.
- I did not use `.wireEach(score.out.play, { delay: true })`, which would delay the tones too.

The `audio` outputs are wired nowhere, because `desk` has no call or part for a speaker that I was told of (section 7).

## 4. Facts about another Program

| Fact | Who needed it | Where it read it | Could it? |
|---|---|---|---|
| The instrument is held, and has the named input | kit | the handle | yes |
| The input is an Event input | kit (`kind: "event"`), and my guard | `ctx.programs.<part>.in.<input>.kind` | yes |
| Its fields | root check | `.fields` | yes |
| Each field's type, and an enum's options | root check | `.fields.<f>.type` | **guessed**: the draft does not say how a type is spelled; I assumed seam spelling and parse `'kick' \| 'snare' \| 'hat'` |
| Which fields have a default, and its value | root check | `"default" in fields.<f>` | yes |
| The default value, **at run time** | runtime | nowhere | **no** (section 6) |
| How many records an instrument takes per step | composition (S116) | its runtime | not readable by me. I declare 16 per member per step; if an instrument takes fewer, files 2 and 3 may be refused |
| Which pads a `drums` declares (is there a `hat`?) | would be a check | only a `declared` output, and `drums`' page names none | **no**: a hit on an undeclared pad is accepted |
| Ranges of `pitch`, `velocity`, `decay` | would be a check | not in `fields` | no |

## 5. Where the draft or the pages made me guess

1. "A port in `ctx.programs` is data, `{ seam, kind: "event" | "value", fields: { <field>: { type, default? } }, note }`". The form of `type` is not given. I assumed `"f64"`, `"str"`, `"bool"`, `"vec2…"`, `"'a' | 'b'"`. A record or list field is refused by my `takes`.
2. "What your runtime pushes must be a whole record of that input: check what your Program's author wrote against `ctx.programs.<part>.in.<input>.fields` (below), and fill a field they left out from its `default`." A check can read the default, but "`environment`, a convention and a runtime do not get it". I found no way to carry it across.
3. "`handle(<side>, { of: "<ns>" })` … `kind: "event"` or `"value"` narrows". The code and message for a value input where `kind: "event"` is asked are not stated. I assumed it is refused and lists the Event inputs, as `ref("in", { kind })` does.
4. "A wire's options … `delay: true`". Nothing on my pages says how late that is (`compose/README.md` is linked but not among them). I assumed exactly one step. I also do not know whose step if the clocks differ.
5. "`.wireEach(<family>)` is exactly these wires: for each member of the family that no `.wire` of this Program starts from". I assumed the order of `.wire` and `.wireEach` does not matter.
6. "`events.<port3>[`${<h>.part}.${<h>.name}`]`". I assumed the handle's record form sits in my record at the argument's position, so `record.marker` is `[[orbit, angle, { part, side, name }, values?], …]`.
7. "A check runs only when every one of them built." I do not know whether my root check runs after a handle was refused (B003), so it skips targets that are not there, using `Object.keys(ctx.programs)`. I assumed listing keys is allowed.
8. `desk`'s `.part` is presumably a `program()` argument, so one instrument may be handed both to `.instrument` and to `.part` ("it is built once").
9. A tick of 0.01 s is my choice. I count beats from a step number and assume each `step` is one tick.

## 6. What I wanted to write and could not

- **Leave out a defaulted value**, e.g. `{ pitch: 60 }` and let `velocity` be 1. The runtime cannot know the 1, and the wire will not fill it, since a `to` member's seam is the input's own. So my check (O005) makes the author write it. This is worse than `tone`'s own rule. Smallest fix: the kit fills a field's default into a record pushed to a `to` member (or puts the defaults where a runtime can read them).
- **A marker that sets `tone`'s `bend`.** It is a value input, a `to` family is Event outputs only, and "A value output with members is not built". So `bend` is not something a marker can do here: `lead.in.bend` is refused. Needed: a value-output member per named value input, holding the last value sent.
- **A refusal, not a warning, when a member is carried nowhere** (section 8).

## 7. Who is in control

**Happens with no line stating it**
- Sound reaching a speaker. No line in files 2 or 3 takes `audio` anywhere. I assumed a workbench makes a part's `audio` heard; if it does not, they are silent. How two or three audio outputs mix is also unstated.
- The run starts at beat 0, and a marker at 0 degrees plays in the first step.
- The 0.01 s tick is in my runtime, so a passage is heard at the first step covering it, up to 10 ms off.
- `.wireEach` makes wires that are not each written; the plan prints them.
- Markers passing in the same step on one input are sent in the order written.

**What an author cannot change with one line**
- The tick, the direction of turning and where the top is.
- Delaying one marker, or one drum: a delay is per wire, and all markers on `beat.hit` share one.
- Renaming an instrument takes edits at its declaration's variable and, in file 3, in the `.wire` path.
- Sound for file 1: it needs a `desk`.

## 8. Mistakes refused

| Mistake | Refused by | Message says what to write |
|---|---|---|
| Marker on an undeclared orbit | kit, `ref("orbit")`: B003 | did-you-mean |
| Marker plays an instrument the Program does not name | draft: B003 on the handle (and B016 if that Program is then handed to nothing) | B003; its exact tip is not specified |
| A thing the instrument cannot be told to do | draft: B003 for an input it lacks; `kind: "event"` for `bend` | did-you-mean and the members |
| A value the instrument does not take (unknown field) | my O003 | `fix` with the whole values object |
| A value of the wrong kind, e.g. `drum: "tom"` | my O004 | `fix` |
| A needed value left out | my O005 (also refuses a left-out defaulted value, section 6) | tip |
| Orbit with no marker | my O001 | tip |
| Period of zero | kit: B004 from `beats: { min: 0.25 }` | the kit names the bound |
| Files 2 and 3: an instrument a marker plays is not a `.part` | draft: `.wireEach` or `.wire` naming a Program that is not a part (B003) | the kit's |
| Files 2 and 3: `score` itself left off the desk | kit: B016, opened and never handed over | the kit's |
| Files 2 and 3: **`.wireEach` deleted, or a member given no wire** | **only a warning**: "A `to` member that no wire and no `.wireEach` carries anywhere" | **not refused** |

The last row is the one `task.md` mistake I cannot refuse. My language cannot see the desk's wires, and the draft makes this a warning. A member wired by hand to a different but compatible input (`bass.note` into `lead.in.note`) is also accepted, since the draft leaves the destination to the workbench Program.

Nothing was run. All of the above is checked by reading only.

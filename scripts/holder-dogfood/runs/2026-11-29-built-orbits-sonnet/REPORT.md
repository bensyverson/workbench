# Report

## Difficulty
2: the pages name almost exactly this shape (`program()`, `handle("in")`, a `to` port family, `ctx.programs`, `seamProblem`), and the only error I hit in my own code was one unguarded read, `options`.

## What the languages send and take
- **orbits sends** `ports.out.play: { to: "instrument", note }`: one Event output per instrument input that a marker names, with that input's seam. The Grammar names it with `play: handle("in", { of: "instrument", kind: "event" })` inside the marker's `data`.
- **orbits takes** nothing. It holds instruments with `.instrument: program("instrument")`, with no `dialect`, so any language fits.
- **tone takes** `note` (`Event<{ pitch: f64, velocity: f64 = 1 }>`) and **drums takes** `hit` (`Event<{ drum: … }>`), as declared in their packages, unchanged. orbits imports neither.
- **Tried first:** the `to` family, and I kept it. An `each: "instrument"` family would give one output per instrument with one fixed seam, which cannot carry two languages' records.
- **Values** are `"values?": recordOf(oneOf("number", "string", "boolean", "number[]"))`, judged in the marker's check with `seamProblem(ctx.programs[…].in[…], values)`. Fields left out are filled from the input's defaults by the kit.

## Deliveries
- `play1.js`: `.wireEach(loop.out.play);` sends every member (only `lead.note`) to the input it names.
- `play2.js`: `.wireEach(loop.out.play);` covers `lead.note` and `kit.hit`. One line, so adding an instrument or a marker needs no new wire.
- `play3.js`: `.wire(loop.out.play.kit.hit, kit.in.hit, { delay: true })` is the late drums. `.wireEach(loop.out.play);` covers the rest (`lead.note`, `bass.note`) and skips the member already wired.
- In all three, `.part(…)` for each instrument and `loop` is what makes them run. Holding alone sends nothing.

**How I checked arrival:** `wb run` shows no records and no states. I made temporary copies of `tone` and `drums` that logged what they received, played the three files against them, then deleted the copies. Over 4 s every record arrived at its marker's time with its values. Only the drums in `play3.js` were late, by 0.125 s (one step).

## Facts about another Program
| Fact | Where read | Could it |
|---|---|---|
| The instrument has that input, and it takes events | the kit's `handle()` check | yes |
| The input's fields, types, enum values and defaults | `ctx.programs.<part>.in.<input>.fields` | yes |
| The values fit | `seamProblem` | yes |
| How many records a step the instrument takes | only its README ("up to 8") and S116 at composition | no check of mine can read it. I declared 8 |
| Its step length | only its README ("eight steps a second") | no code reads it. I chose a 1/8 s tick to match |
| Whether the composing file delivers each member | not visible to the package | the kit reports it (S126) |

## Where the pages made me guess
- "`step(state, { T, dt, … })`": the pages I read do not say whether the first step is at T = 0 or what `dt` is there. I keep `until` in the state, starting at -1, and count passes in `(until, T]`.
- "`delay: true` makes the consumer read the previous instant's snapshot": this is worded for values. For Events I relied on "a delayed wire holds one step's records to the next instant". "Instant" belongs to the whole run, so "one step late" means 1/8 s only because every part here ticks at 1/8 s. A faster part in the same run would shorten the delay. I did not test that.
- "`fields`, only when its seam is a record … `options` (the values) only when the type is an enum": clear, but I still wrote `f.options ?` and got D037. The message named the fix well. It pointed at my Grammar, and only appeared when a Program's values were wrong, so the three good files never showed it.
- "`wb run` … prints every diagnostic with its fix, each part `running` or `stopped`, and what was played" (START step 7) and R4 suggest you can see what was played. The output has only the duration, seed and parts.
- N002 for nine markers at once says "raise events.out.play in the runtime". Someone writing a Program cannot do that.
- The angle's meaning and the beat's length were mine to choose. `at: 90` passes the top a quarter turn after the start, and a beat is 0.5 s.

## What I wanted to write and could not
- **A package test of what is sent.** An example may import only its own package's files, and orbits cannot hold itself as an instrument (it takes no events), so no manifest test can name a `play` member. The package has no examples and no tests. `check.sh` therefore only loads it, and the play files are what exercise it. A test-only instrument file in my package would be a second Dialect, which the layout does not offer.
- **"At most as many at once as the instrument takes."** A Grammar check cannot read the consumer's per-step max. Nine markers passing together on one input build clean and then stop `loop` with N002 at run time.
- **A refusal for `.leave` or for a wire to the wrong instrument** (see Mistakes refused).
- **A Program-chosen tempo** was possible, but I left it out because the task did not need it.

## Who is in control
- Each runtime's tick (1/8 s) and orbits' beat length (0.5 s) are fixed in package code, so a composing file's author cannot change them by editing a line. `beats` changes a period, not the tempo.
- A pass that falls between steps plays at the next step, up to 1/8 s late. No line of a play file says so.
- Markers that pass in the same step on the same input are sent in the order written. `tone` sounds only the last of them (its runtime's choice).
- The kit fills `velocity: 1` where a marker leaves it out.
- `radius` is checked and recorded but affects nothing without a screen.
- The development run steps every part twice per instant.

## Mistakes refused
| Mistake | What reported it |
|---|---|
| Undeclared orbit | kit, B003: "there is no orbit 'b'. Did you mean 'a'?" / "name one of: a" |
| Instrument not named | kit, B003: "this Program holds no instrument 'other'." / "hand the Program over, before or after this call: .instrument(other)" |
| Thing it cannot be told | kit, B003: "lead has no input 'strike'." / "name one of lead's inputs: note, bend". For `bend`: "'bend' is a value input of lead; this takes an Event input: 'note'." / "name one of lead's: lead.in.note" |
| Value not taken | O004: "kit.in.hit does not take these values: 'drum' is \"tom\", not a 'kick' \| 'snare' \| 'hat'." / "write values: { … } with drum: \"kick\" \| \"snare\" \| \"hat\"". Also "'loud' is not a field of the record (its fields: pitch, velocity)." and "'pitch' is \"C4\", not a f64." |
| Needed value left out | O004: "lead.in.note does not take these values: 'pitch' is missing and has no default." / "write values: { … } with pitch: <f64>, velocity: <f64> (may be left out)" |
| Orbit with no marker | O005: "orbit 'b' has no marker." / "write .marker(\"b\", { at: 0, play: <instrument>.in.<input>, values: { … } }), or remove the orbit" |
| Period of zero | O001: "orbit 'a' has a period of 0 beats." / "write beats: 0.25 or more, such as beats: 4" |
| Reaches no instrument | kit, **warning** S126: "loop.out.play.kit.hit is sent by 'loop' and neither delivered nor left: …" / "write .wire(loop.out.play.kit.hit, kit.in.hit), or .wireEach(loop.out.play) for every member, or .leave(loop.out.play.kit.hit)". The file still plays. If the instrument is not a part: B003 "'kit' is not a part of this composition" / "add the Program 'loop' holds: .part(kit)" |

Two ways something can still reach no instrument, or the wrong one, with nothing said:
- `.leave(loop.out.play.lead.note)` gives no error and no warning (tried). This is deliberate in the kit, and a package cannot forbid it.
- A `.wire` from a member to a different instrument's matching input is allowed by the pages ("or any other that fits"). I did not try it.

The wrong files are deleted.

## Difficulty

**2**: a data-only Dialect, one named tree shape and one root check covered the five described clients and mine; the real friction is that the Grammar cannot learn what packages declare.

## The design in ten lines

1. `client("<title>")`: data only, no lambdas, no runtime; one flat chain on the root.
2. `.program("<name>", "<package>", { text?, fixed? })`: one running program; `text` is its starting text, `fixed` means no person may change it.
3. `.wire("<program>.<output>", "<program>.<input>")`: value to value, event to event; one wire per input, no loops; an output may feed many.
4. `.start("running" | "paused")` is required; `.broken("<line>")`: a broken run replaces the whole page with that line (without it, the page stays as it is).
5. `.screen(<node>)`: the whole page as one nested literal. What is not on it is not shown.
6. Layout nodes: `{ columns: [..], sizes? }`, `{ rows: [..], sizes? }`, `{ tabs: [..] }` (one shown at a time); `{ heading: "<text>" }`.
7. Text nodes: `{ editor: p | [p..] }` (a list switches among them; a fixed program is read-only), `{ problems: p | [p..] }`, `{ log: true }`.
8. Live nodes: `{ view: "p.v" }`, `{ readout: "p.out", label? }`, `{ knob: "p.k" | ["p.k", "q.k"], label?, large? }` (a list is one knob driving all).
9. Actions: `{ transport: ["pause" | "back" | "slider" | "restart"] }` act on the whole run; `{ reset: p, label? }` restores p's starting text.
10. Problems, log and text are shown only where placed, so a player simply places none.

## Per client

1. The usual: fits (the plot text is left to the person; no starting text).
2. The usual, altered: fits.
3. A synth: fits.
4. A classroom page: fits (the two texts are guessed placeholders, since the plot language is unknown).
5. A player: fits (texts are placeholders).
6. A sound lab (fixed and own voice, fan-out from one sequencer, mixer into mixer, a curve's area feeding a mix, nested tabs, a linked knob, every transport control): fits.

## Decisions

- **The package declarations are a table in `client.grammar.js`.** The task gives them and the kit has no way to load them (Gaps). Passed over: each client restating a package's interface (long, and it can lie), and unchecked names (breaks R4). A new package needs a new row, so this language knows these four packages only.
- **The screen is one nested literal** (`shapes`). Passed over: child constructs per panel (a root check cannot point into them, and they nest badly).
- **Addresses are `"lead.note"` strings**, checked by my code with a did-you-mean. Passed over: `{ program: ref("program"), port: "note" }`, which is longer and still needs the port checked by hand. Editors, problems and reset name programs with `ref("program")`, so the kit checks those.
- **A linked knob is a list of targets**, with no declared page knob. It must be the same knob of one package, because the task gives no ranges to compare.
- **Wires are on the root, separate from the screen**: they are behavior, not layout.
- **`.start` is required.** A default would be a guess a reader cannot see.
- **No `back` step size, time format or styling.** `sizes` and `large` are the only looks.
- **No button that sends an event.** The task gives no record fields for any event, so it could not be checked.
- **My own "placed twice" check** instead of `ref(..., { use: "atMostOnce" })`, so that views, knobs and readouts (strings, not refs) get the same message as editors.

### Mistakes and refusals (R4)

Each was tried alone in a temporary Program and refused, except where marked "not tried".

| Mistake | Code |
|---|---|
| unknown package | E001 |
| unknown program (editor, problems, reset) | B003 |
| unknown program in a dotted address | E010 / E021 (not tried) |
| member the package does not declare | E021 |
| wrong kind of member (knob on a value output) | E021 |
| wire ends the wrong way round or output to output | E010 |
| event wired to value | E011 |
| input fed twice | E012 |
| loop of wires | E013 |
| editor, problems, view, readout, knob, log, reset or transport control placed twice | E020 (knob tried) |
| wrong number of sizes | E022 |
| `log: false` | E023 (not tried) |
| one knob driving different knobs | E024 |
| reset of a fixed program | E030 |
| reset with no editor, or no starting text | E031, E032 (not tried) |
| fixed without text | E002 (not tried) |
| program neither shown nor wired | E040 |
| program with no text and no editor | E041 |
| opens paused with no resume control | E050 |
| empty broken line | E051 (not tried) |
| `.knob()`, `.editor()`, `.view()` as methods | B009 (`.knob` tried) |
| no `.start` or `.screen` | B005 (`.start` tried) |
| unknown node kind, or two kinds in one object | B004, **weak message** |

Weak or not refused:

- **A bad screen node** gets only `fits none of its 12 forms: columns | rows | tabs | editor | …` and `fix: pass a value of the shape the slot declares`. It does not say what to write, and I cannot change it.
- **Follow-on noise:** an unknown program name in an editor also reports E041 for the program that was meant.
- **Program text is not checked**: it is in the package's language, and no package exists.
- **Wire value types are not checked**: the task gives none.
- **Not refused, on purpose:** an editable program with no problems list (client 3 asks for none), and an unfed input.

## Where the documentation misled me

- API.md: "a value of no branch's kind gets the list of the forms." With 12 forms the list is cut after four (`columns | rows | tabs | editor | …`), so a writer cannot see `view`, `knob` or the rest.

Nothing else; the six examples built clean on the first run.

## What I guessed

- The texts in clients 4, 5 and 6 (`y = x`, `(the program)` and so on) are placeholders, not valid package programs.
- A program with no `text` starts empty, or with whatever the page keeps for it.
- The log is one per page, not one per program.
- Client 3 asks for no problems list, so it has none. A writer would likely want `{ problems: [...] }` under the editor.
- "A way to pause and step back" is `["pause", "back"]`; the pause control also resumes.
- "One time slider" is `slider`; it moves every program because the run has one clock.
- "The same as 1" keeps the problems under the text, now sharing that place with the log.
- Loops of wires and two wires into one input are refused, since the task does not say what the core would do.
- `"Something went wrong"` replaces the whole page.

## Gaps

Smallest first.

1. **A complete or authored message for a misfit shape** (all clients). The B004 for an unknown node truncates the forms and gives a generic fix. Smallest change: list every form, or let a `shapes` entry carry its own `tip`.
2. **A reference to a member of a declared thing** (all clients). `"lead.note"` is split and checked by hand, because `ref()` cannot resolve "a port of the package of this program". Smallest change: a `ref` whose names are computed from the record by a root-level `names` function.
3. **Declarations from outside the language** (all clients; this is the important one). A Grammar has no way to receive what a package declares (members, kinds, knob ranges, event fields, value types). I wrote a table into the Grammar. Smallest change: `defineGrammar` (or the host that builds a Program) takes a catalog of package manifests that checks can read as `ctx.packages`.

## What the core must offer

Beyond what the task lists:

- Make a program as a named instance of a named package, and connect outputs to inputs (value and event, with fan-out), without a glue program. The task does not say who wires.
- Give each program a starting text at load, and an empty or default state when there is none.
- Keep the starting text so it can be restored; or the client keeps it and replaces the text. Whether a reset is a recorded input that rewinding replays needs deciding.
- The range of time that can be moved to (for the slider), and what one step back is.
- Start paused or running.
- The log as a single page-wide list.
- Set several knobs at once (or in one instant), so a linked knob is one input in the record. From each package: every knob's default and range.
- Problems per program, so a list can show some programs' problems only.
- A signal that the run has become broken, for `.broken`.
- A view element per program instance, so two programs of one package each have their own.

## What it cannot say

A classroom where students join while it runs: one column per student, and a student's column highlighted and moved to the top when their `area` differs from the teacher's by more than 5. The programs, wires and screen are all fixed when the client is written, and nothing on the screen can depend on a value.

It also cannot say a button that sends an event, such as an on-screen key for `voice.note`.

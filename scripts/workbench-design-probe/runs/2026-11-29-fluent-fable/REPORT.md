# Report

## 1. The design in ten lines

1. A client file is one import line and `export default client("Title")…;`. It is read, never run.
2. The client chain has five calls: `.program(name, package, file)`, `.wire(from(…), to(…))`,
   `.starts(…)`, `.page(piece)`, `.whenBroken(piece)`. Each is a whole statement; order is free.
3. Everything on the page is a **piece**: a nested chain such as `knob("zoom")`.
4. Three pieces arrange others: `row`, `column`, `tabs`. Ten show or do something: `editor`,
   `problems`, `log`, `view`, `knob`, `readout`, `transport`, `timeline`, `text`, `button`.
5. `.of(program, …)` says which programs a piece is about. It may be left out when the answer
   is unambiguous: all programs for `editor`/`problems`/`log`, the one program that has the
   name for `view`/`knob`/`readout`.
6. One piece over several programs is how sharing is said: `knob("depth").of("lead","pad","bass")`
   is one knob driving three; `editor().of(a, b)` is one editor switching between two texts.
7. A string is always one name, one file path, or words for the person. Never `"keys.played"`.
8. No pixel sizes: small pieces take what they need, roomy ones split the rest, `.grow(n)` weighs.
9. The page's shape is fixed; the one thing that can swap it is the run breaking (`.whenBroken`).
10. A checker with the package declarations in hand can verify every name before the page exists.

## 2. Decisions

**The file is read, not run.** Passed over: executing the module and inspecting the builder
object. Reading it lets the checker give line numbers, forbids variables and helper functions
(which small models use to produce files that look right and mean something else), and makes
"what is implied" a property of the text. The cost is no reuse inside a file: examples 3 and 5
repeat nine lines of programs and wires.

**Client-chain calls are self-contained.** Passed over: `.program("lead").in("voice").text(…)`,
where a call modifies the one before. In a flat chain that makes meaning depend on position,
and a moved line silently attaches to the wrong program. Here any line of the client chain can
be moved, deleted or copied alone.

**Pieces are nested chains from imported words.** Passed over: (a) methods on the client that
open and close groups (`.row().editor().end()`), which lose their nesting the moment an `.end()`
is miscounted; (b) option objects (`knob({name, of})`), which are plain values but give the
checker and the reader nothing to hang a per-kind vocabulary on. Nested calls show the page's
structure by indentation, and a parser already balances the brackets.

**Name first, program in `.of`.** Passed over: `view("lead", "face")` and `"lead.face"`. With
the program in a trailing `.of`, the one-program client (the commonest) never names its program
at all, and the same call widens to several programs without a new construct.

**`.of` left out never means "all" for knob, view, readout.** Passed over: `knob("depth")`
silently driving every program that has a `depth`. Linking knobs changes what the page does;
it should be written. The checker's message for the ambiguous case gives both spellings.

**Sharing is said on the piece, not declared at the top.** Passed over: `.link("depth", …)` or
named groups of programs. A shared knob only matters where a person can turn it, so the link
lives there. Rule P6 stops two pieces from disagreeing about the same knob.

**Shared knobs need equal ranges.** Passed over: mapping each knob to the same fraction of its
own range. Proportional mapping is more general but makes the number on the control true for
at most one of the programs.

**Wires use `from(program, output)` and `to(program, input)`.** Passed over: `"keys.played"`
(a second language in a string, however small) and four bare strings (unreadable, easy to
transpose). `from`/`to` label the ends and allow fan-out by adding `to`s.

**Starting text is a file path.** Passed over: the text inline in a string. That is exactly a
second language held in a string, and it would bury the client under program text.

**The run starts running unless told otherwise.** Passed over: opening paused. A workbench is
defined as live, and a paused default leaves a page with no transport dead. Example 5 still
writes `.starts("running")` so the reader of that file sees the requirement met.

**One `tabs` piece for "share a place".** Passed over: a special "problems and log" panel. Tabs
also give example 6 its two faces of the page for free.

**Buttons carry one action as a verb call.** Passed over: a separate piece per action
(`resetButton`, `sendButton`) and action objects passed as arguments. Six verbs on one piece is
a list short enough to hold in the head; "exactly one" is easy to check.

**`transport()` is a bundle; `timeline()` is separate.** Passed over: separate pause, back,
forward, restart pieces. "A way to pause and step back" is asked for as one thing four times
out of six. Clients wanting only one control use a `button`.

**Only `.whenBroken` swaps the page.** Passed over: a general `.when(state, piece)` or
`.showWhen(…)` on any piece. A general conditional needs conditions, conditions need an
expression language, and the notation forbids one. One named case covers the brief.

**No sizes, no styling.** Passed over: widths, fractions, themes. Three size rules and `.grow`
place every example; anything finer is the reader's house style.

**No comments-as-meaning, no ids.** Pieces are not named and cannot refer to one another;
nothing in the language needs them to.

## 3. What I guessed

- Packages are found by name through the host page's configuration; the client file does not
  say where a package comes from.
- A package has a starter text, used when `.program` is given no file.
- Programs can be joined output-to-input, and the core does the joining (the brief lists
  inputs and outputs but no action that connects them).
- An unwired value input reads a resting value chosen by its package.
- Sound, if any, is made by the package itself; the language has no notion of speakers, so
  `mixer`'s `mix` going nowhere is not an error.
- When a text has problems, the core keeps running the last text that had none.
- Moving to an earlier moment keeps the later recording until something new goes in; then the
  later part is dropped. Resuming replays the recording and carries on live.
- "Step back" means one clock step; where a step is too fine (audio), the client says
  `.step(n)`.
- A view is one web element per program and can be placed on a page once.
- Log entries say which program they came from (needed for `log().of(…)`); if they do not,
  `.of` on `log` is dropped from the language.
- An event's value is not described by the package, so `.sends(input, value)` is unchecked.
- "The problems share their place with the log" means tabs, problems first.
- "A readout beside the graph" means to its right, small.
- In example 3, where the transport and the shared depth knob sit was not said; I put them
  under the meter.
- In example 5, a broken player stays broken until the page is reloaded ("nothing more").
- Edits in the page are not saved anywhere; reloading gives the starting texts again.
- Example files name text files (`./curve.plot`) that are not handed in, since their languages
  are not specified.

## 4. What the core must offer

Not listed in the brief, and needed:

From the core:
- **Connect** an output of one program to an input of another (value to value, events to
  events), fixed before the run starts, and a rule for loops of wires (I assume a value read
  round a loop is one step old).
- **Step forward** a given number of steps while paused.
- **The extent of the recording**: the latest recorded moment, so a timeline has a right end;
  and moments addressable by step count, so "back n steps" can be asked for.
- **Keeping or dropping the later recording** after a move back, as guessed above.
- **Why the run broke**: one line of reason, and which program, for the default strip.
- **Log entries tagged with their program.**
- **Opening state**: a way to create the run paused at moment zero or running.
- **Sending one event to several programs at the same step** (or sends within one step being
  deterministic in order).
- **Changes while paused at an earlier moment** (knob, event, text) being recorded at that
  moment.

From a package:
- **Its declaration readable without running anything**: names and kinds of inputs, outputs,
  knobs (with range and step) and views, so the checker can work on the file alone.
- **A starter text.**
- **A resting value for each value input.**
- **Checking a text offline**, for warning P16.
- **A view that can be created per program** and that accepts whatever size its place gives it
  (or declares the shape it wants).
- Optional but useful: a knob's unit and a display form for output values, for readouts.

The reader itself (not the core) keeps each program's starting text for `.restoresText()`.

## 5. What it cannot say

- **A page that depends on what the programs compute.** No "show this when `score` > 100",
  no readout of the difference of two outputs, no knob driven by an output. There are no
  conditions and no arithmetic; only the broken state swaps the page.
- **A page that changes its own make-up.** The set of programs and wires is fixed: no "add a
  voice" button, no choosing a package from a menu, no rewiring while it runs.
- **Different pages for paused and running**, or for any state but broken.
- **A value input fed by the person** (a slider straight into `mixer a`); the core has no such
  action, so only wires feed value inputs.
- **Knobs linked with a rule** (one knob driving two at different ranges, or inversely).
- **Exact layout and looks**: pixel sizes, colours, fonts, a floating panel, a split bar the
  author positions, a dial rather than a slider.
- **Pieces that talk to each other** beyond what the core carries: no "this button switches
  that tab", no editor that jumps when a view is clicked (unless the reader does it unasked).
- **Reuse.** Example 5 cannot say "the synth of example 3"; it repeats it.
- **Saving, loading and sharing** the person's texts.
- **Starting knob values** other than the package's: there is no call for it. (A deliberate
  gap; `.sets` on a button exists, an opening `.sets` does not. It would be the first addition.)

## 6. The hardest part

Saying which program a piece is about. The brief's clients pull in four directions: a
one-program page should never name its program; a five-program page must name it nearly
everywhere; some pieces are about several programs at once in ways that mean different things
(one editor *switching* among five texts, one knob *driving* three, one problems list *merging*
two); and none of it may use a dotted path in a string. A single trailing `.of(…)` with a
left-out rule covers all of it, but the left-out rule had to differ by kind ("all" for editor,
problems and log; "the only one that has it" for view, knob and readout), and that asymmetry is
the place a small model is most likely to go wrong. I kept it because the alternative that is
uniform ("left out always means all") turns a forgotten `.of` on a knob into silently linked
knobs, and the alternative that is explicit ("always write `.of`") makes the commonest client
noisier. The checker message for rule P2 carries the weight: it prints both corrected lines.

The second hardest was conditional display. "If the run breaks, show one line and nothing
more" wants a conditional, and a general conditional wants expressions, which the notation
rules out. I stopped at one named state and wrote down what that costs.

## 7. Difficulty

3

# Report

The language is called Bench. `DESIGN.md` is the reference page; `examples/1.xml` to `examples/6.xml` are the six clients. No reader or checker was built, so the examples have been checked by hand against the rules and by `xmllint` for well-formedness only.

## 1. The design in ten lines

1. A client is one well-formed XML file with root `<workbench>`: declarations first, then parts.
2. Declarations say what runs: `<program>` (id, language, starting text file, locked or not), `<wire>` (an output to an input), `<gang>` (several knobs tied into one), `<set>` (a knob's starting value).
3. Parts say what is seen and touched: `editor`, `view`, `problems`, `log`, `knob`, `readout`, `timeline`, `transport`, `button`, `text`.
4. Three containers arrange parts: `row`, `column`, `tabs` (one child shown at a time).
5. Every part says what it is about with one attribute, `of`, holding names: `lead`, `lead.cutoff`, a gang id, or `run.time` / `run.step` / `run.state`.
6. Three attributes work on every part: `size` (a share of the room, or `fit`), `label`, and `when` (the run states in which the part is shown).
7. There is one run and one clock per page, so pause, step and the time slider always move every program together.
8. `button` is the one way to act: `do` is one of nine verbs (pause, resume, toggle, back, forward, restart, revert, send, set), with optional `of`, `value` and `key`.
9. Anything left out has one stated default; the only behaviour that depends on the whole file is that the reader shows its own "broken" strip unless some part names `broken` in a `when`.
10. The checker reads the packages' declarations and reports every wrong name, kind, range, wire and layout with a fixed message, before any page is built.

## 2. Decisions

**XML with a small fixed vocabulary.** A page is a tree, and models of every size write nested tags correctly: the closing tag names what it closes, so a slip is caught by any XML parser with a line number. Passed over:
- YAML: nesting lives in indentation, where small models and people editing by hand slip silently, and bare values change type (`no`, `1.0`).
- JSON: no comments, and a layout tree becomes arrays of objects with a `type` key, harder to read than tags.
- A syntax of my own: shorter, but no writer has seen it before and every tool would need building.
- Calls in a programming language: invites loops, variables and helpers, so a client stops being a description a checker can fully read.

**Declarations apart from parts, in that order.** What runs (programs, wires, gangs, starting values) is the same whatever is on screen; the player and the IDE in examples 3 and 5 share it line for line. Passed over: wrapping the two groups in `<setup>` and `<page>` elements (one more level of nesting for a rule the checker can state in one message), and letting them mix freely (harder to read).

**One attribute, `of`, with dotted names.** Every part points at its subject the same way. Passed over: a separate attribute per kind (`program=`, `knob=`, `output=`), which gives a writer more attribute names to get wrong and no extra checking, since the checker knows each name's kind anyway.

**A gang is a declaration, not a wide control.** "One depth knob drives all three" is a fact about the run: the three sets happen in one step, and the members can no longer drift apart. Passed over: `<knob of="lead.depth pad.depth bass.depth"/>`, which ties the knobs only where that control happens to be, and lets a second control untie them. Also passed over: gangs across different ranges by scaling or by taking the overlap; "same range" is one rule a writer can hold in their head.

**`locked` belongs to the program, not the editor.** "The person cannot edit it" should hold however many editors and reset buttons the page has. Passed over: `readonly` on `<editor>`.

**Starting text lives in its own file (`src`).** Program text is full of `<`, `&` and quotes, and escaping it inside XML is where a small model will fail. It also keeps the client short and lets one page be reused with other texts. Passed over: text inline in the element, and CDATA blocks. Cost: a client is no longer a single file; I have not handed in the text files, because their languages are not mine to invent.

**`when` on any part, over run states only.** This is the whole of conditional display. It says example 5's "one line and nothing more" with two attributes. Passed over: a special `<broken>` section (a one-use construct), and general conditions over outputs and knobs (see section 5).

**A default for breaking.** If no part mentions `broken`, the reader overlays its own strip with the message and two ways out. A writer who never thinks about breaking still gets a usable page; a writer who does think about it takes over completely. Passed over: requiring every file to say it (boilerplate in every client), and always showing the strip (example 5 forbids it).

**`button` with nine verbs; `transport` as exact shorthand.** One construct covers pause, stepping, reset, sending events and setting knobs. `transport` is defined by the five parts it stands for, so there is no second mechanism. Passed over: one element per action (`<pause/>`, `<reset/>`), and a scripting hook (`onclick`).

**`size` as shares or `fit`; nothing else about looks.** Enough to say "left and right", "across the bottom", "fills the page", "large". Passed over: pixels, percentages, CSS classes, grid templates, themes. Writers would spend their effort there and readers could not stay consistent.

**Loops of value wires are refused.** The brief gives no order of evaluation within a step. Passed over: a `delay` attribute on wires, which I would add once the core says how it orders a step.

**No includes.** Example 5 repeats example 3's declarations. Passed over: `<use file="3.xml"/>`. One file a person can read top to bottom is worth eleven repeated lines.

**`start` defaults to `running`.** A workbench is "live" by definition, and the forgotten attribute then gives a working page. The opposite default is guarded by rule E47.

**Views may be placed once.** A view is a finished element belonging to one program; I do not know that a package can give two. Passed over: allowing copies.

## 3. What I guessed

- Wiring between programs is something the core does. The brief names inputs and outputs but never says who connects them.
- A program with problems in a new text keeps running its last good text; "broken" means a failure while running, not a bad text.
- After moving back, the later record is kept and can be moved forward into, until the person changes something; then it is dropped.
- "Start over" keeps the current texts and knob values and empties the record. `revert` is a separate thing: it replaces a text with its starting text at the current moment and does not move time.
- Edits reach the core a short moment after typing stops. There is no apply button.
- Packages declare a starting value for each knob and a resting value for an unwired value input.
- Knob ranges are numeric, and values and events can be written as short text (`0.6`, `left`) that the package can read.
- Outputs carry no declared type beyond value or events, so wires are checked for kind only. `keys.played` into `voice.note` is assumed to fit because the brief wires them.
- Several event wires into one input merge in a fixed order.
- The log is one log for the run, not one per program.
- The clock's rate can be chosen by the client, and time can be shown in seconds.
- Whatever leaves the page (sound, for the synth) is the business of the package's views. The brief gives the page no speaker.
- A browser may refuse sound before the first click; a page with `start="running"` is then running but silent. That is left to the reader.
- The checker has the packages' declarations at hand without running anything.
- In example 3, "a way to pause and step back" and the depth and level knobs sit in a strip under the meter; the brief did not place them.
- In example 5 I left the depth gang out, since nothing on the page can turn it.
- In example 4, "one time slider" is the only time control; I added no pause button because none was asked for.
- For example 6 I invented a `tiles` package (declared in the file's comment).

## 4. What the core must offer

Beyond what the brief lists.

From a package:
- its declarations readable before any program runs: every name, its kind, each knob's range;
- each knob's starting value;
- each value input's resting value when nothing feeds it;
- a way to turn short text into a knob value and into an event for a given event input;
- a view element made for one named program, which follows the run when it moves in time, and survives being hidden and shown again.

From the core:
- several programs of one package at once, each under an id the client chooses;
- wires: connect an output to an input before the run starts; one output to many inputs; several event outputs merged into one event input in a fixed order; a defined order of programs within a step (or a refusal of loops);
- start a run paused or running;
- set the clock's rate, and report time in seconds as well as steps;
- step forward one or more steps while paused;
- move *forward* to a later recorded moment, and say what the latest recorded moment is;
- drop the record after the current moment when something is changed there;
- set several knobs in the same step (for gangs);
- when a new text has problems, keep running the last good one, and say so;
- when the run breaks: a message, and which program broke;
- notice of change (a subscription) for every fact the brief says the core can report, so parts update without polling;
- each problem tagged with its program (implied by "the problems in each text", stated here because `problems of=` depends on it).

The reader, not the core, keeps each program's starting text for `revert` and enforces `locked`.

## 5. What it cannot say

- **Computed values.** No arithmetic: no crossfader (x and 1 − x), no knob scaled into another's range, no readout of `area × 2`, no output wired to a knob.
- **Conditions on anything but the run's state.** No "show this when score is above 10", "hide the problems list when it is empty", or "show a banner while the text has problems".
- **A page that grows.** Programs, wires and parts are fixed by the file: no "add a voice" button, no list with one row per item of an output.
- **Feedback.** Loops of value wires are refused.
- **Page-level inputs other than buttons.** No slider feeding a value input, no on-screen piano, no text field whose content becomes an event, no microphone or file.
- **Sequences and timers.** No "at ten seconds, send this", no button that does two things, no saved marks on the timeline.
- **Looks.** No colours, fonts, pixel sizes, overlapping or floating parts, scrolling regions, or mobile-specific layouts. `size` shares are all there is.
- **Editing policy.** No apply-on-button editor, no partly locked text (a teacher's frame with a student's blank), no comparing the student's text with the teacher's.
- **More than one run.** Two programs cannot be on different clocks or be rewound separately.
- **Reuse.** No includes, no named groups of parts, no parameters. A player and an IDE over the same synth repeat the declarations.
- **Labels per text in a switching editor.** The switcher shows the program ids.

## 6. The hardest part

Deciding which facts belong to the run and which to the page, and then keeping the page side from growing a programming language. The brief's awkward cases all sit on that line: a knob that drives three knobs, a text that cannot be edited, a reset that restores a text, a page that becomes one line when the run breaks. Each could be said as a property of a widget, and each is safer said once as a property of the thing it is about (`gang`, `locked`, `revert`, `when`), because then two widgets cannot disagree. The pull the other way was constant: every further client I imagined wanted a condition, a formula or a handler. I stopped at `when` over three run states and nine fixed button verbs, which covers the six clients and keeps every file fully checkable, at the price of the list in section 5. The single rule I am least sure of is the implied "broken" strip: it is the only place where one part's attribute changes what the rest of the page does.

## 7. Difficulty

3

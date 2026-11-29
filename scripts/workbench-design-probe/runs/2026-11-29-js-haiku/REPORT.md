# REPORT — Deck, a client language for workbenches

Files: `DESIGN.md` (the reference), `examples/1.js` to `examples/6.js` (the six clients).
All six parse as ES modules (`node --input-type=module --check`, Node 26; a broken
file fails the same check). Nothing was run against a real core or package.

## 1. The design in ten lines

1. A client is one ES module of `const x = program(id, package, {text, editable})`, then `wire(...)`, `link(...)`, then one `page(tree, options)` as its last statement.
2. Only those calls are allowed at top level. No imports, functions, loops, conditionals or operators.
3. Handles give names: `x.knob("n")`, `x.view("v")`, `x.out("o")`, `x.in("i")`. Names are checked against the package.
4. Nothing is shown unless placed. Placing is writing the element in the tree.
5. Elements: `editor`, `problems`, `log`, `transport`, `readout`, `button`, `tabs`; knobs and views are placed directly.
6. Layout is `row` and `column`, equal shares unless wrapped in `weight(n, ...)`. `big(...)` doubles a control.
7. `tabs({ Label: element })` is the only way to show one of several things at a time.
8. `link(label, knobs...)` makes one slider drive several knobs of the same range.
9. `page` takes `title`, `autoStart` and `onBreak` (a string that replaces the whole page).
10. Every error names the line and the rule, in the form `deck: line N: <message>`.

## 2. Decisions

- **Ambient names, no `import`.** Passed over: `import { program } from "deck"`. An import is one more line a small model can get wrong, and nothing is gained since the core supplies the names anyway.
- **A restricted subset of JavaScript.** Only `const`, `wire`, `page`. Passed over: full JS with helper functions and loops. A checker can verify a flat file in one pass, and a model can copy the shape. The cost is repetition: the synth writes each voice out in full. I accepted that.
- **Explicit placement, nothing shown by default.** Passed over: a default layout the package or core fills in. The six pages differ mainly in what they leave out (the player hides text, faces and problems), so hiding has to be a choice the file states.
- **Hidden is never a warning.** The checker prints one info line listing what is shown and what is not. Passed over: warnings for unplaced knobs and views. They would fire on the player, where the hiding is the point.
- **Nested `row` and `column` with `weight`.** Passed over: named regions (`left`, `right`, `bottom`) and pixel or grid coordinates. Nested calls match how the layout is described in words, and there are no sizes to invent.
- **`tabs` is the one-at-a-time mechanism.** It covers several editors (the five texts), problems-or-log, and the nested Sound/Pattern page. Passed over: a separate `switch` element per use. One concept is easier to learn.
- **`editor` with many programs makes tabs, labelled by id.** This is the editor in example 3. Labels are the ids, so no label is needed.
- **Program text is a template literal and is never parsed by Deck.** It is the package's own language. Passed over: separate text files per program. The brief asks for one file per client, and text inline keeps a page readable in one place.
- **`editable: false` gives a read-only editor.** The text is still shown; only typing is off. Passed over: hiding the text. The classroom teacher's text is meant to be read.
- **Options are a closed set.** `program` takes `text` and `editable`; `page` takes `title`, `autoStart` and `onBreak`. Unknown keys are errors. Passed over: open options. A model that invents `autostart` should get an error, not silence.
- **`link` lives in the client, not the core.** It is a shared slider written as a fan-out of knob sets. Passed over: asking packages for shared knobs. The packages are fixed and the brief gives no such feature.
- **Actions are fixed names inside `button`.** `reset(p)`, `pause()`, `resume()`, `restart()`. Passed over: handler code, because handlers would bring back a second language.
- **`readout` takes value outputs only.** An event output is an error with a pointer to `log()` or a view. A readout of an event has no obvious meaning.
- **`transport` is global and at most once.** The run has one clock, so one time slider moves every program. This matches the classroom's shared slider without a special case.
- **`problems()` with no arguments means every program.** Problems are not automatically placed by `editor`: the page author decides which editor's problems appear where. That is what example 4 needs (student only).
- **`onBreak` replaces the whole page with one string.** Passed over: a sub-tree for the broken state. The brief asks for one line and nothing else, and a string keeps that impossible to get wrong.
- **`autoStart` defaults to false.** A page opens paused at the first moment, which is the safe state for an editor.
- **`page` is exactly one call, last.** Passed over: several pages or a page list. The brief describes one page per file.
- **`big` is a modifier, not an element.** It is limited to knobs, readouts and buttons, so it cannot make an editor huge by accident.
- **Names are the package's names.** No aliases. A knob called `zoom` is `zoom` everywhere, including in the slider label.

## 3. What I guessed

- **The checker sees the package declarations** (view names, knob names with ranges and defaults, input and output names with value or event kind) at check time. The brief lists these but does not say they are visible before the run.
- **Knob ranges can be compared.** `link` requires equal ranges. The brief gives ranges but not how they compare.
- **The package language in the examples is invented.** `plot` (`y = ...`, `integral`), `voice` (`osc`, `attack`), `keys` (`tempo`, `notes`), `mixer` (`gain a`) are placeholders. Only the names in the brief are real.
- **`played` (keys) to `note` (lead) is an event wire,** and `signal` to `a`, `b`, `c` are value wires.
- **Pause and step back are satisfied by `transport()`**: a play/pause button and a time slider that moves earlier and later. There is no separate "step" button.
- **Editing text.** I assumed a text change re-checks the program and the run restarts from the beginning for everyone; knob values survive. The brief does not say.
- **A broken run on a normal page** shows its status in `transport()` and the log, if placed. Only `onBreak` replaces the page.
- **Readout label is the output name.**
- **Unplaced knobs keep the package default.** The player leaves `cutoff` and `depth` unplaced, so they run at their defaults.
- **Teacher and student each have a graph under the text.** The reset button label is "Reset my text".
- **The player's "large" level** is `big`, double size. The grid and meter share the page 3 to 2.
- **Titles are plain strings.** The player has none.
- **Program ids equal their `const` names** by convention. Nothing enforces it.
- **`text` is the reset point.** Reset does not ask the core for the original; the client can keep it.
- **Problems are grouped by program** when more than one is listed.
- **Example 6 is "Sound check":** tabs nested in tabs, a big readout of `mix`'s output, a restart button.

## 4. What the core must offer

Facts or actions the brief does not list and this language needs:

- **Wiring between programs, every step.** The core must route each output into each wired input, values and events alike. The brief says the core runs programs together but does not say programs can be connected.
- **Package declarations with defaults.** Knob default values, and each input's and output's kind, are needed at check time. The brief gives names and ranges.
- **Package declaration lookup at check time** for a given package name, without running anything.
- **Starting state of the clock.** The page opens paused at the first moment, or runs if `autoStart`. The brief lists pause and resume but not an initial state.
- **The clock's range.** Earliest and latest moment, and the current moment, so a time slider can be drawn. The brief says the core can move to an earlier moment but gives no range.
- **Text replacement re-checks and re-runs** (see guesses). The core must say what happens to knob values and to the clock.
- **Problems with line and column** per program, not only a count.
- **Setting several knobs to one value in one step** for `link`, so the linked controls agree at every moment.
- **Views as elements per program** (the brief says views are finished elements; the client needs them addressable by program and name).

## 5. What it cannot say

- **Conditions.** "Show the readout only when `area` is positive" or "turn it red when negative." There is no `if`, and no way to read a value into layout.
- **Reactions.** No handlers. A click on the graph cannot set a knob, and a button cannot send an event.
- **Constants into inputs.** Wires join programs; there is no way to feed a fixed value into a value input, such as setting `mix.a` to 0.5 with no voice.
- **Several pages, or navigation** between pages.
- **Styling.** Colours, fonts, pixel sizes, borders. Only `weight` and `big`.
- **Renamed things.** Views, knobs, outputs and programs show with their package or id names only. No labels other than tab labels, `title`, button labels, and `link` labels.
- **Knob starting values or ranges** other than the package defaults. A classroom that wants zoom to start at 2 cannot say so.
- **Time windows.** The slider covers the whole run; a client cannot limit it.
- **Where the page starts in time**, other than the start of the run.
- **Anything outside the program's text**, such as a file upload.

## 6. The hardest part

Placement is explicit, so every omission is silent. An unplaced problems list, a hidden knob, or a missing `transport()` is invisible, and a small writer can forget one without any error. The checker cannot tell "forgot" from "meant to hide", which is why it prints the info line of shown and unshown things and does not warn. The other hard part is that every name is only checked against packages that the checker must load first, so the file's meaning depends on something outside the file.

## 7. Difficulty

**3 of 5.** The grammar is small, flat and checkable in one pass, and the six examples parse as plain JavaScript. The difficulty is in the checker's dependence on package declarations and in the core-side facts listed in section 4, especially wiring between programs, which the brief does not mention.

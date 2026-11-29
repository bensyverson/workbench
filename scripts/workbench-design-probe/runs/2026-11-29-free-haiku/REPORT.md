# Stage: design report

## 1. The design in ten lines

1. A `.stage` file describes one page: programs, their starting texts, page knobs, wires, a layout tree, and a broken-run rule.
2. Indentation is two spaces; a line ending in `:` opens a block. No other punctuation structure.
3. `program p uses pkg` plus a `text:` block (each line `| ...`) gives a program and its starting text; `text locked:` makes it read-only.
4. `knob k = p.k, q.k` is one control that writes several program knobs; shared knobs must have equal ranges.
5. `wire p.out -> q.in` connects a value output to a value input, or an event output to an event input.
6. `layout:` is a tree of `row`, `column` and `one-of` (optional weights and `as "Label"`), with one-line widgets: `editor`, `view`, `readout`, `knob`, `problems`, `log`, `transport`, `timeline`, `button ... reset`, `text`.
7. Every page knob must be placed; views and editors not placed are simply not shown.
8. `when broken show only "..."` is the one condition; it replaces the page with one line.
9. Defaults are few and written down: paused at open, editable text, equal weights, default labels, unwired inputs take package defaults.
10. The checker prints `line N:` messages with codes, errors stop loading, warnings do not. Six example clients sit in `examples/`.

## 2. Decisions

- **Notation: an indented line-based format, not JSON/YAML and not a programming language.** A small model copies line shapes well (`widget args`), and JSON would make the person's edits noisy. YAML was passed over because indentation-with-values and quoting are its most common failure for small models; Stage has no values after colons, only blocks.
- **Text as `| `-prefixed lines.** The program text lives inside the stage file, so the reader does not need a second file format and the writer never escapes code. The one-space `| ` prefix keeps leading spaces of the program intact. Passed over: a triple-quoted string (needs escaping rules) and a separate file per text (more files for a small model to keep in step).
- **Pages start paused unless the header says `running`.** The synth and classroom and usual examples say `running` because they are described as live; the default is `paused` because "starts running when the page opens" in the player brief implies that is the exception.
- **Knobs are declared at page level, then placed.** This makes sharing (`depth` over three voices, `zoom` over two plots) one line, and it forces a placement check that catches forgotten controls. Passed over: naming the knob inline in every widget (duplicates the sharing) and binding in the layout (hides the wiring).
- **Shared knobs must have equal ranges.** Writing one value to targets with different ranges has no good meaning. Passed over: clamping or scaling per target; both invent behavior the brief did not ask for.
- **Wires are declared separately from the layout.** Signal routing is a fact about the program graph, not about the screen, and the same wire (`keys.played -> lead.note`) would otherwise be repeated in several clients.
- **Layout is a tree with three containers and a flat list of widgets.** `row`, `column`, `one-of` cover every layout in the brief. Passed over: a grid with coordinates (small models miscount rows) and CSS-like sizes (not needed; weights do the job).
- **`one-of` is the single answer to "share a place".** Problems and log, and the rack's three tabs, use the same construct. Tab labels come from defaults so most writers never write `as`.
- **An editor takes several programs.** The synth's "one editor that switches among five texts" is `editor lead pad bass keys mixer`. Passed over: a `tabs` container around five editors, which would also need the tab labels written twice.
- **Problems, log, transport and timeline are plain widgets.** Only `problems` takes a program list, because the classroom needs a filter.
- **`reset` is a button form, not a property of the program.** The classroom's reset is placed like any other control, so it can be moved or left out.
- **`when broken` is one line with one condition.** The brief's player is the only case; a general `when` language would invite conditions on values, which Stage refuses to hold.
- **Warnings are separate from errors.** The player legitimately has programs with no editor; failing on that would force a pointless workaround.
- **Stage has no includes, no templates and no loops.** The three voices are written out. Repetition is cheap for an AI writer and keeps every file self-contained for the reader.
- **Example 5 omits the voice cutoffs and the depth knob.** Unplaced knobs are errors by rule E302, and the brief names only the level knob. The voices then use package defaults.
- **Example 6 is a rack with `one-of` over three rows, each with an editor, face and cutoff.** It stretches containers under tabs, labels on containers, and one shared knob that sits outside the tabs.

## 3. What I guessed

- **Package texts.** The brief gives package names, ports, knobs and views, but not their languages. The text lines in the examples (`y = sin(3 * x) * zoom`, `wave saw`, `step 1 C4`) are invented placeholders in each package's own notation. Stage does not read them.
- **Package declarations.** The assumed packages are listed in `DESIGN.md` section 7 (ranges and defaults invented: `zoom` 0.5 to 4, `cutoff` 200 to 8000, `depth` 0 to 1, `level` 0 to 1). The checker must read real ones.
- **Starting text** is the text block in the stage file. The brief does not say where the texts come from; I assumed the page file is the source of them.
- **"Step back"** means one core step (one clock tick) backwards. The brief says "move to an earlier moment"; the size of a step is a guess.
- **Timeline** covers the recorded time from the first moment to the latest. Moving the slider pauses the run; I guessed that a person moving time expects it to stop.
- **Start over** returns to time zero and reruns from the current texts and knob values, keeping the log. The brief does not say whether it resets knobs.
- **Reset text** is recorded as an edit, so it can be stepped back over. The brief does not say.
- **Unwired value inputs** read the package's declared default. The brief does not say what an unwired input does.
- **Outputs nobody wires** (such as the mixer's `mix`) are not sent anywhere by the page. I guessed the package makes sound or otherwise acts itself.
- **Broken run.** I guessed that any program's failure makes the page broken, and that the page shows only the `when` text. The brief says "if the run breaks" without saying what counts.
- **Default paused.** The brief does not say whether pages open paused or running, except for the player.
- **Problems** show line and column; the brief says "positions", and I took that to mean line and column.
- **Knob ranges match** when the stage file declares a shared knob; I assumed the core reports the range to the checker.
- **Label of the one-program editor** is the program id. The brief does not name it.

## 4. What the core must offer

Things my language needs that the brief did not list:

1. **Package manifests** for the checker: the program's knobs with range and default, input and output names and kinds (value or event), view names, and the default value of each value input.
2. **Starting text** per program, kept by the core so that a reset can restore it.
3. **Reset text** as an action on one program.
4. **Problems with line and column**, per program, so that `problems` can filter by program.
5. **A step back** action with a defined step size, and a **time range** (earliest and latest recorded moment, plus current time) for `timeline`.
6. **Start over** as an action, and **start running** as an action when the page opens.
7. **Run status** as one value (`running`, `paused`, `broken`), plus which program broke and why, for the log.
8. **Knob updates to several programs at once**, as one recorded action, so that a shared knob does not make two steps in the record.
9. **Event routing** from one output to one or more event inputs, as the core's job, with unwired inputs taking no events.
10. **Read-only flag** on a program's text, so the editor can show it locked.
11. **Log entries** as a list, for the log widget.
12. **Wiring checks** (value/event kinds, one wire per input) answered before the page starts.

## 5. What it cannot say

- Conditions on values or time: "show this when the level is above 0.5" or "show the broken text after two seconds".
- Derived values or expressions: a readout of `area * 2`, or a number computed in the page.
- Anything the page draws itself: a sparkline of `area` over time, a custom meter, a legend.
- Actions beyond the listed ones: a button that sends a note, a button that sets a knob to a preset, a button that changes the layout.
- Sending events from the page to a program (a computer keyboard that plays the lead, for example).
- Styling, colour, font, or exact pixel sizes. Only `large` and weights.
- Which problems to show by kind or severity.
- Repetition or templates: the three voices are written out in full.
- Reacting to a knob or output to change the layout.
- Anything across pages, or a stage file including another file.
- A knob whose targets have different ranges (the checker refuses it).

## 6. The hardest part

The hardest part is the page knob: one name at the top of the file that must be placed exactly once in the layout tree, and that may stand for several program knobs whose ranges have to agree. Each part is simple, but the three are checked in different places: the name at the top, the target ranges (which only the core knows from the package manifests), and the placement deep in the tree. A small writer forgets the placement most often, and a shared knob with mismatched ranges is only detectable with package data the writer never sees. I chose the rule that the checker names both the declaration line and the missing placement (E302), and that it reports the two ranges side by side (E206), so that the message alone tells the writer what to fix. I expect this part to take the most testing with real packages.

## 7. Difficulty

**3 of 5.** The language is small: about twenty fixed words and one tree shape. The effort is in the checker rules, the package manifests the core must supply, and the one hard interaction (shared knobs, placement, and ranges) described above.

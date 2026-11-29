# Workbench client language: reference

A client is one JavaScript file. It says which **programs** run, how they are **wired**, and what is on the **page**. You list what is there; the workbench makes it work.

## A whole client

```js
import { client, program, row, column, editor, view, problems, knob, runControls } from "workbench";
import plotPackage from "plot";

const curve = program(plotPackage, { name: "curve", file: "curve.plot" });

export default client({
  page: row(
    column(editor(curve), problems(curve)),
    column(view(curve.view.graph), knob(curve.knob.zoom), runControls()),
  ),
});
```

## Shape of the file

Only these, in this order: `import` lines, `const` lines, one `export default client({...})`.
Values are calls to the functions below, names of consts, package members, strings, numbers, booleans, arrays and plain objects. No functions, loops, `if`, spread, template strings or arithmetic. To make three of something, write three lines.

Import the functions you use from `"workbench"`. Import each package as `<name>Package`: `import voicePackage from "voice";`. (This leaves `voice`, `keys`, `mixer` free to name programs.)

## Programs

`program(package, { name, file })`: one running program. Both options are required.
- `name`: unique; shown to the person in tab titles and problem lists.
- `file`: path, beside the client file, of the program's starting text. Program text is never written inside the client.

Every `program()` in the file runs, shown or not. All programs share one run and one clock: pausing or moving in time affects all of them.

A program has the members its package declares, grouped by kind:

| write | is |
|---|---|
| `p.input.NAME` | an input (value or event) |
| `p.output.NAME` | an output (value or event) |
| `p.knob.NAME` | a knob |
| `p.view.NAME` | a view |

## Wires

`wire(from, to)`: `from` is an output, `to` is an input of the same kind (value to value, event to event). Wires go in `client({ wires: [...] })`.
- One output may feed many inputs.
- An event input may be fed by many wires; their events merge, in the order the wires are listed.
- A value input takes at most one wire. Unwired, it reads the package's default.
- Wires may not form a loop.

## The client

`client({ page, wires, start, broken })`

| option | meaning | if left out |
|---|---|---|
| `page` | one element, filling the window | required |
| `wires` | array of `wire(...)` | no wires |
| `start` | `"running"` or `"paused"` when the page opens | `"running"` |
| `broken` | a line of text. If the run breaks, the whole page is replaced by this line and nothing else | the page stays; a bar across the top says what broke, with a "Start over" button |

## Layout

| call | shows |
|---|---|
| `row(a, b, ...)` | elements side by side, left to right |
| `column(a, b, ...)` | elements stacked, top to bottom |
| `panel("Title", a, b, ...)` | a column with a heading |
| `tabs(a, b, ...)` | one element at a time, chosen by tab; the first is open at first |

There are no sizes, colours or styles. **Editors and views stretch** to fill free space, shared equally. **Everything else takes the room it needs** (a long list scrolls). A container stretches if anything inside it does. On a narrow screen rows may become columns.

A tab's title comes from its element: `editor` → the program's name; `view` → the view's name; `problems` → "Problems"; `log` → "Log"; `panel` → its title. Wrap anything else, or two elements with the same title, in `panel`.

## Elements

| call | shows | options (default) |
|---|---|---|
| `editor(p)` | the text of program `p`, with problems marked in place | `readOnly` (`false`) |
| `view(p.view.NAME)` | that view | none |
| `problems(p)` or `problems([p, q])` | list of problems in those texts; choosing one jumps to it in an editor, if there is one. With several programs each line shows the name. Empty list says "No problems" | none |
| `log()` | the run's log | none |
| `knob(p.knob.NAME)` or `knob([k1, k2, ...])` | one control, with the knob's range. With a list, it drives all of them | `label` (knob's name), `size`: `"normal"` or `"large"` (`"normal"`) |
| `readout(p.output.NAME)` | latest value of a value output, as text | `label` (output's name) |
| `sendButton(p.input.NAME)` or `sendButton([i1, i2])` | button; each press sends one event to those event inputs | `label` (input's name), `send`: the event's data (`{}`) |
| `resetTextButton(p)` | button that puts `p`'s text back to what its `file` held when the page opened. Does not move time | `label` ("Reset text") |
| `restartButton()` | button that starts the run over from time zero, keeping current texts and knob settings | `label` ("Start over") |
| `runControls()` | pause/resume button and step-back-one-step button, with the current time | none |
| `timeSlider()` | slider over the recorded run. Dragging pauses and moves all programs together; it stays paused on release | none |

Options are a second argument: `knob(mixer.knob.level, { size: "large" })`.

Knob details: a list of knobs must all have the same range. When the page opens, all are set to the first one's value.

## What happens without being asked

- Typing in an editor replaces the program's text; it is checked at once. While a text has problems, the program keeps running its last good text.
- Going back in time and pressing resume replays what happened. Changing anything while in the past (text, knob, button) drops the later part of the record and continues from there.
- Editors, knobs, readouts and views always show the moment the run is at.
- Controls are disabled while the run is broken, except time controls, restart, editors and reset.
- If the browser will not play sound until the person has clicked, the page waits for the first click before the clock starts.
- Nothing appears unless you put it on the page: no problems list, no pause button.

## Checker rules

Messages are printed as `file:line: message`. Any message stops the page from being built. `{x}` is filled in.

| # | rule | message |
|---|---|---|
| 1 | file contains only the allowed statements and values | `{construct} is not allowed in a client; list each thing with its own call` |
| 2 | exactly one `export default client({...})` | `a client needs exactly one "export default client({ ... })"` |
| 3 | functions used are imported and exist | `"{name}" is not part of workbench` / `"{name}" is used but not imported from "workbench"` |
| 4 | package imports are named `<name>Package` | `import package "{pkg}" as {pkg}Package` |
| 5 | package exists | `there is no package "{pkg}"` |
| 6 | no const reuses an imported name | `"{name}" is already a workbench function; choose another name` |
| 7 | required arguments and options present | `{call} needs {what}` |
| 8 | no unknown options | `{call} has no option "{opt}"; it has: {list}` |
| 9 | option values have the right type | `{call} option "{opt}" must be {expected}, not {got}` |
| 10 | program names unique | `two programs are named "{name}"` |
| 11 | program file can be read | `cannot read "{file}" for program "{name}"` |
| 12 | member exists | `{pkg} has no {kind} "{name}"; its {kind}s are: {list}` |
| 13 | right kind of thing passed | `{call} needs {expected}, got {got}; did you mean {suggestion}?` |
| 14 | wire goes output → input | `wire goes from an output to an input; got {a} to {b}` |
| 15 | wire kinds match | `cannot wire {kind} output {a} to {kind} input {b}` |
| 16 | one wire per value input | `value input {b} is already wired from {a}` |
| 17 | no loops | `wires form a loop: {path}` |
| 18 | `readout` takes a value output | `readout needs a value output; {a} is an event output` |
| 19 | `sendButton` takes event inputs | `sendButton needs an event input; {a} is a value input` |
| 20 | `send` data fits the input | `{input} does not accept {data}; it expects {shape}` |
| 21 | knobs in one list share a range | `{a} ({range}) and {b} ({range}) cannot share a control` |
| 22 | a knob is on only one control | `{knob} already has a control on line {n}` |
| 23 | an element is placed once | `"{name}" is placed twice; write a second call for a second copy` |
| 24 | containers are not empty; `tabs` has two or more | `{call} needs at least {n} element(s)` |
| 25 | tab titles exist and differ | `tab {n} needs a title; wrap it in panel("...", ...)` / `two tabs are titled "{t}"` |
| 26 | wires only in `wires`, elements only in `page` | `{call} cannot go in {place}` |

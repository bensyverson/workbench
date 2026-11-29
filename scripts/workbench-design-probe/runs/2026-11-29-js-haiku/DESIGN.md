# Deck — reference for writing client files

A **client** is one plain ES module file that describes one page. The page is
built by the workbench from that file. This page is everything you need to
write one. Nothing else is part of the language.

Examples to copy from: `examples/1.js` (the usual) through `examples/6.js`.

---

## 1. The shape of a file

A file has three kinds of top-level statements, in this order:

1. **Programs.** One `const` per program, from `program(...)`.
2. **Connections.** Any number of `wire(...)` calls, and `const` lines from `link(...)`.
3. **The page.** Exactly one `page(...)` call, as the last statement.

Top-level statements allowed, and nothing else:

- `const NAME = program(...)`
- `const NAME = link(...)` or any other `const NAME = <expression from this reference>`
- `wire(...)`
- `page(...)` — exactly one, last

Expressions allowed: calls to names in this reference; method calls `NAME.knob(...)`,
`NAME.view(...)`, `NAME.out(...)`, `NAME.in(...)` on a program handle; object literals
with the option names given below; array literals are **not** allowed; string
literals; template literals **with no `${`**; numbers; `true` and `false`; and
the names of `const`s declared earlier in the file.

Not allowed anywhere: `import`, `export`, `function`, arrow functions, `let`, `var`,
`if`, loops, `+` and other operators, `await`, `new`, and any call not listed here.

Rule R1: "deck: line N: `<text>` is not allowed. A client file holds only const
declarations, wire(...), and one page(...) as its last statement."

Rule R2: "deck: line N: page(...) must be the last statement. Found `<text>` after it."
Rule R3: "deck: file has no page(...) call. Add one as the last statement."
Rule R4: "deck: file has N page(...) calls. Keep exactly one."

Names used in this file are checked against the packages (section 4).

---

## 2. Programs

### `program(id, package, options)`

Starts a program running in a package. Returns a **handle**.

- `id` — a string, lowercase letters, digits and `_`, starting with a letter. It is
  the name the program shows as in tabs and problem lists. By convention the `const`
  has the same name as `id`.
- `package` — a string, the name of a package, e.g. `"plot"`.
- `options` — an object, optional. Its keys:
  - `text` — a string or template literal with no `${`. The program's starting text.
    Default: `""`.
  - `editable` — `true` or `false`. Whether a person may change the text in an editor.
    Default: `true`.

Nothing else is an option. The text is the package's own language. Deck does not read it.

Errors:

- `deck: line N: program id "lead" is used twice. Ids must be unique.`
- `deck: line N: unknown package "plt". Known packages: plot, voice, keys, mixer.`
- `deck: line N: program "lead": option "autostart" is not known. Options: text, editable.`
- `deck: line N: program "lead": text must be a string. Use a template literal with no ${.`
- `deck: line N: program "lead": editable must be true or false.`

### Handle methods

- `handle.knob("name")` — a knob of that program. Returns a **knob ref**.
- `handle.view("name")` — a view of that program. Returns a **view ref**.
- `handle.out("name")` — an output of that program. Returns an **output ref**.
- `handle.in("name")` — an input of that program. Returns an **input ref**.

The names come from the package. A wrong name is an error:

- `deck: line N: "plot" has no knob "zomo". Its knobs are: zoom.`
- `deck: line N: "plot" has no view "graf". Its views are: graph.`
- `deck: line N: "plot" has no output "area2". Its outputs are: area.`
- `deck: line N: "plot" has no input "x". It has no inputs.`

---

## 3. Connections

### `wire(output, input)`

Sends an output of one program into an input of another, every step of the run.

- Value output to value input, or event output to event input. Kinds must match.
- An input takes at most one wire. An output may feed many inputs.
- A program may not wire to itself.

Errors:

- `deck: line N: wire: "keys.played" is an event; "mix.a" takes a value. Connect events to events.`
- `deck: line N: wire: "lead.signal" is a value; "lead.note" takes events.`
- `deck: line N: wire: "mix.a" is already wired from "lead.signal". An input takes one wire.`
- `deck: line N: wire: a program cannot wire to itself ("lead").`

### `link(label, knob, knob, ...)`

Makes one control that drives several knobs. Returns a **knob ref** that can be
placed anywhere a knob ref can.

- `label` — a string, shown on the slider.
- At least two knob refs. Each knob must have the same range as the others.
- Moving the control sets all of them to the same value.

Errors:

- `deck: line N: link "depth" needs at least two knobs.`
- `deck: line N: link "depth": lead.depth ranges 0–1 but pad.depth ranges 0–10. Linked knobs need the same range.`

---

## 4. Shown things

Each element below is placed by writing it in a layout (section 5) or in `page(...)`.
Placing is the only way something is shown. **Nothing appears by default.**
A program's text, problems and views are only seen if placed.

Each element may be placed **once**. Placing the same thing twice is an error:
`deck: line N: lead.cutoff is placed twice. Place each thing once.`

### Knob ref and view ref (placed directly)

- A **knob ref** shows as a slider. Its label is the knob name, or the link label.
  Its range and starting value come from the package.
- A **view ref** shows the package's view at its own size.

An unplaced knob keeps the package's default value. An unplaced view is not shown.
Leaving something unplaced is never a warning: hiding a voice or a knob is a legal
choice. The checker prints one info line at the end instead:
`deck: info: shown: lead.view(face), mix.view(meter), ...  not shown: lead.view(face) ...`

### `editor(program, ...)`

Shows a program's text, which a person can change when `editable` is `true`.

- One program: that program's text.
- Two or more programs: tabs, one per program, labelled by id, in the order given.
  The first is shown first.
- A program may appear in at most one editor.
- Read-only when the program has `editable: false`. Shows the same text, no typing.

Errors: `deck: line N: editor needs at least one program.`
`deck: line N: program "lead" is already in an editor.`

### `problems(program, ...)`

A list of the problems in the given programs' texts, with line and column.
With no arguments, lists the problems of every program on the page.
Grouped by program id when more than one program is listed.

### `log()`

The run's log: messages from the packages and the core, newest last.

### `transport()`

The run's controls: a play/pause button, and a time slider over the whole run that
can move back and forth. The run is shared, so one `transport()` moves every program.
At most one per page.

Error: `deck: line N: transport() is placed twice. The run has one clock.`

### `readout(output)`

Shows an output's latest value, with the output's name as its label.
Value outputs only.

Error: `deck: line N: readout: "keys.played" is an event. readout shows values. Use log() or a view.`

### `button(label, action)`

A button with a string label. Actions:

- `reset(program)` — puts that program's text back to the text it started with.
- `pause()` — pauses the run.
- `resume()` — resumes the run.
- `restart()` — moves the run to its first moment and starts it again from there.

Error: `deck: line N: button: "<text>" is not an action. Actions: reset, pause, resume, restart.`

### `tabs({ "Label": element, ... })`

Shows one element at a time, with a tab per label. The first label is selected
first. Elements may be anything placeable, including other `tabs`.

Errors: `deck: line N: tabs needs at least two tabs.`
`deck: line N: tabs: label "Log" appears twice.`

### `big(element)`

Draws the element at double size. Only for a knob ref, a `readout`, or a `button`.

Error: `deck: line N: big works on a knob, readout or button, not on "editor".`

---

## 5. Layout

### `row(child, ...)` and `column(child, ...)`

`row` puts its children left to right. `column` puts them top to bottom.
Children share the space equally unless wrapped in `weight`.

A child is any element, knob ref, view ref, or another `row`, `column` or `tabs`.

Error: `deck: line N: row needs at least one child.`

### `weight(n, child)`

Gives `child` `n` shares of the space, where a plain child gets 1. `n` is a whole
number from 1 to 9.

Error: `deck: line N: weight: n must be a whole number from 1 to 9.`

---

## 6. The page

### `page(tree, options)`

The whole page. Its first argument is the top element. Its second, optional, argument
is an object with these keys:

- `title` — a string shown at the top. Default: `""` (no title).
- `autoStart` — `true` or `false`. When `true` the run starts as the page opens.
  Default: `false` (the page opens paused at the first moment).
- `onBreak` — a string. When the run breaks, the page is replaced by this one line
  and nothing else. Default: no replacement. A broken run then shows its status in
  `transport()` and the log, if they are placed.

Errors:

- `deck: line N: page: options must be an object with title, autoStart or onBreak.`
- `deck: line N: page: nothing is placed. Put at least one element in the tree.`

---

## 7. Checks in order

A checker runs these and reports the first error in each, in file order.
Errors stop the page from being built. Warnings do not.

1. Parse as an ES module. `deck: line N: syntax error: <parser message>`
2. Top-level statements (R1–R4).
3. Program ids unique; packages known (section 2).
4. Every `.knob`, `.view`, `.out`, `.in` name exists in its package.
5. Every `wire` kinds match; no input wired twice.
6. `link` ranges match.
7. Each element placed once; `editor` programs not repeated; `transport` at most once.
8. Info line listing what is shown and what is not (section 4). The checker emits
   no warnings for unplaced things, so the only output for a valid file is info.

---

## 8. Defaults in one place

| Thing | Default |
| --- | --- |
| `text` | `""` |
| `editable` | `true` |
| `title` | `""` |
| `autoStart` | `false` |
| `onBreak` | none |
| share of a child in a layout | 1 |
| `problems()` with no arguments | every program on the page |
| `tabs` first selected | first label |
| unplaced knob | package default value |
| unplaced view, text, problems, log | not shown |

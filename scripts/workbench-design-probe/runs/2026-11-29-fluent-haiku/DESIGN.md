# Client language: reference

A **client** describes one workbench page. It is one ES module file. Its only export is a default export, and that value is one chain: `page("Title")` followed by method calls. Every call returns the same builder, so the chain is the whole description.

```js
export default page("Curve")
  .program("curve", "plot", `x from 0 to 6
y = sin(x)`)
  .editor("text", ["curve"])
  .show("graph", "curve", "graph")
  .knob("zoom", "curve.zoom")
  .transport("transport")
  .layout(row("text", column("graph", "zoom", "transport")));
```

Read it as: a page called Curve. It runs one program, `curve`, written in the `plot` language. A text editor shows it. The `graph` view of that program is shown. A zoom slider drives the program's `zoom` knob. Transport controls sit below. The layout places the editor on the left and the rest in a column on the right.

---

## 1. File shape

- One file, one `export default`, one chain. Nothing else is exported.
- Before the export, the file may contain only `const NAME = "..."` or `const NAME = \`...\`` declarations whose values are literal strings. Use them to avoid repeating a program's text. Any other top-level statement is an error (E002).
- Template literals must not contain `${`. There is no interpolation (E018).
- Method order does not matter. Names resolve across the whole chain.
- A trailing `;` is allowed. `//` comments are allowed.
- Arguments are plain values (strings, numbers, booleans, arrays, object literals of those) or constructor calls (`row(...)`, `weight(...)`, `send(...)`, and so on). Constructor calls take no methods.

## 2. Names (ids)

- An id is a lowercase letter followed by lowercase letters, digits or hyphens: `zoom`, `lead-face`, `teacher-text`. Anything else is E019.
- Programs and screen elements share one namespace. Each id is declared once (E004).
- A program's parts are named with a dot: `program.knob`, `program.output`, `program.input`, `program.view`. The second half is the package's own name for the thing, unchanged.

## 3. Programs

`.program(id, package, text)` declares a program.
`.program(id, package, text, {editable: false})` declares one nobody can change.

- `package` is a name from the list of packages this page is given. An unknown name is E006.
- `text` is the initial text. It is required. A string or a template literal with no `${`.
- `editable` defaults to `true`. With `false`, every editor that shows this program shows it read-only, and the reset and edit actions are unavailable for it.
- A program that no element shows still runs. The core runs every program on the page.

## 4. Connections

`.connect("from.output", "to.input")` wires one program's output to another's input.

- An event output may feed a value input, or an event input, only if the kinds match. Event to event, and value to value. Anything else is E008.
- A value input takes exactly one source. A second `.connect` to the same input is E009.
- An event output may feed many event inputs.
- An event input with no connection receives nothing. This is silent, not a warning.
- A value input with no connection reads its declared default. Warning W001.
- The package's own names are checked here: an unknown output or input is E030.

## 5. Screen elements

Every element is declared once and placed once in `.layout`. The rules for placement are in section 6.

### 5.1 `.editor(id, [programs])`

A text editor for the listed programs.

- One program: a plain editor.
- Several programs: a tab for each, in the order given. The first is shown first. Each tab's label is the program id.
- Each program's read-only flag comes from its `editable` setting.
- An edit is a core action (replace text). It is applied at the moment it is made and recorded there.
- Errors are not listed here. Use `.problems` for that.

Checks: each listed id must be a program (E005).

### 5.2 `.show(id, program, view)`

Puts a package's view on the page. The view is a finished web element that the package supplies. The client does not draw it.

- `view` must be one of the views the program's package declares. Otherwise E007 lists the ones that exist.

### 5.3 `.knob(id, targets)` and `.knob(id, targets, {label, size})`

A slider bound to one or more knobs.

- `targets` is a `"program.knob"` string, or an array of them.
- Default label: the id with hyphens turned to spaces (`lead-cutoff` gives "lead cutoff").
- `size`: `"normal"` (default) or `"large"`.
- Dragging sets every target. The shown value is the first target's value.
- All targets must have the same range. Otherwise E010.
- If the targets' defaults differ, warning W002. The shown value is the first target's.
- An unknown knob is E029, and the message lists the package's knobs.

### 5.4 `.readout(id, "program.output")` and `.readout(id, "program.output", {label})`

Shows the latest value of a value output as a number. Default label: the id. An event output is E015.

### 5.5 `.problems(id, [programs])`

A list of the problems in the listed programs. Each row gives the program, the line and column, and the message. Clicking a row selects that place in an editor that shows the program, if one is on the page.

Problems from programs not listed are not shown. Listing is required; an empty list is an error. A list shows problems of all its programs together.

### 5.6 `.log(id)`

The run log, in order. Required parameter: id only.

### 5.7 `.transport(id)`

Three controls: pause or resume, step back, and start over.

- Pause or resume toggles the run.
- Step back moves the run back one core tick. This is one core step, not one second of music or one plot point.
- Start over moves the run to time 0. It keeps the program texts and knob values as they are now.
- The control shows the state: running, paused, or broken.

### 5.8 `.time(id)`

A slider over the recorded timeline, from time 0 to the latest time.

- Moving it back pauses the run. Moving it forward does not resume it; use pause/resume for that.
- All programs on the page move together, because the core runs them on one clock.

### 5.9 `.reset(id, program)`

A button that sets the program's text back to the text it was declared with. Applied as an edit at the current moment. An error (E033) if the program is not editable.

### 5.10 `.button(id, label, action, ...)`

A button. Its actions run in order on each click. Each action is one of:

- `send("program.input", value)`: sends one event to an event input. The value is a number, string or boolean. Target must be an event input (E016).
- `set("program.knob", value)`: sets a knob. The value must lie in the knob's range (E017).

At least one action is required. Other action names are E027.

### 5.11 `.onBreak(message)`

When the run is broken, the whole page is replaced by one line of text: `message`. Nothing else is shown. This may appear once (E023).

When `.onBreak` is absent, a broken run keeps the layout. The transport shows "broken", and the log and problems show the cause.

### 5.12 `.start(mode)`

`"running"` (default) or `"paused"`. Sets the state when the page opens. Any other value is E024.

## 6. Layout

`.layout(expression)` places the elements. It must appear exactly once on the page. Missing it is E013; a second one is E014.

Expressions:

- `"id"`: a single element.
- `row(a, b, ...)`: children side by side, equal shares.
- `column(a, b, ...)`: children stacked, equal shares.
- `tabs(a, b, ...)`: children in one place; one is shown at a time; the first is shown first. Needs at least two children (E020).
- `weight(n, expression)`: inside a `row` or `column`, gives this child `n` shares instead of 1. `n` must be a positive number (E021).

Rules:

- Every screen element must appear exactly once (E011 for missing, E012 for repeated).
- Program ids may not appear (E022). Programs have no screen element of their own.
- Shares are relative within their parent. Nothing has a pixel size.
- Nesting is unlimited.

## 7. Checker messages

Errors stop the page from starting. Warnings let it start and are shown in the problems list of the page.

| Code | Kind | Message |
|---|---|---|
| E001 | error | `file must default-export one chain that starts with page(...)` |
| E002 | error | `only const string declarations may come before the export; found <kind> on line <n>` |
| E003 | error | `unknown method .<name>() on page; methods are: program, connect, editor, show, knob, readout, problems, log, transport, time, reset, button, onBreak, start, layout` |
| E004 | error | `"<id>" is declared more than once` |
| E005 | error | `"<id>" is not a program on this page; programs are: <list>` |
| E006 | error | `program "<p>" uses package "<pkg>", which this page does not have; packages are: <list>` |
| E007 | error | `program "<p>" (package <pkg>) has no view "<v>"; its views are: <list>` |
| E008 | error | `connect: "<from>" is a(n) <event\|value> output but "<to>" is a(n) <event\|value> input; kinds must match` |
| E009 | error | `value input "<to>" already has the source "<old>"` |
| E010 | error | `knob "<id>": "<t1>" has range <a>..<b> but "<t2>" has <c>..<d>; targets must share one range` |
| E011 | error | `"<id>" is declared but not placed in .layout` |
| E012 | error | `"<id>" is placed more than once in .layout` |
| E013 | error | `page has no .layout; add one that places: <list>` |
| E014 | error | `.layout may appear once; found a second on line <n>` |
| E015 | error | `readout "<id>": "<src>" is an event output; readouts show value outputs` |
| E016 | error | `button "<id>": send target "<to>" is not an event input` |
| E017 | error | `button "<id>": set "<knob>" to <v> is outside its range <a>..<b>` |
| E018 | error | `template text contains "${"; interpolation is not allowed` |
| E019 | error | `"<id>" is not a valid id; use lowercase letters, digits and hyphens, starting with a letter` |
| E020 | error | `tabs needs at least two children; got <n>` |
| E021 | error | `weight must be a positive number; got <v>` |
| E022 | error | `program "<id>" appears in .layout; programs have no screen element` |
| E023 | error | `.onBreak may appear once` |
| E024 | error | `.start must be "running" or "paused"; got "<v>"` |
| E025 | error | `"<id>" is not a valid argument to <method>; expected <expected>` |
| E027 | error | `button "<id>": action "<name>" is not send or set` |
| E029 | error | `knob "<id>": "<t>" is not a knob of <pkg>; its knobs are: <list>` |
| E030 | error | `connect: "<name>" is not an output or input of <pkg>; outputs are: <list>; inputs are: <list>` |
| E031 | error | `program text must be a string or template literal` |
| E033 | error | `reset "<id>": program "<p>" is not editable` |
| W001 | warning | `value input "<p>.<in>" has no source; it reads its declared default <v>` |
| W002 | warning | `knob "<id>": "<t1>" defaults to <a> but "<t2>" defaults to <b>; the shown value follows "<t1>"` |

Codes E026, E028 and E032 are unused; they are left so the numbers stay stable.

## 8. Reserved words and what the checker does not do

- The checker does not run programs and does not read package texts. It checks names, kinds, ranges and placement against the package declarations the host supplies.
- The checker does not check that a program's text is valid in its language. That is the package's own check, and its problems appear in `.problems`.

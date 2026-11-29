# Workbench client language: reference

A client file says which programs run, how they connect, and what is on the page.

## The file

```js
import { client, ui } from "workbench";

export default client("Curve plotter")      // the page title
  .program("curve", "plot")                 // a program called curve, in package plot
  .autoplay()                               // running when the page opens
  .page(                                    // what the person sees, top to bottom
    ui.row(
      ui.editor("curve"),
      ui.view("curve.graph"),
    ),
    ui.transport(),
  );
```

- The first line is always exactly `import { client, ui } from "workbench";`.
- After it comes one `export default client(...)...;` chain and nothing else.
  Comments are allowed. No variables, functions, loops, spreads or `${}`.
- Arguments are literals (strings, numbers, booleans, arrays, plain objects) or `ui.` chains.

## Names

- A **program name** is what you choose in `.program`: letters and digits, starting with a letter.
- A **member** is written `"program.member"`: `"curve.zoom"`, `"keys.played"`.
  The member is a name the program's package declares: an input, output, knob or view.

## Client methods

Chain these on `client("Title")`. Write them in this order.

| Method | Meaning | If left out |
|---|---|---|
| `.program(name, package)` | Adds a program. It starts with the package's starter text. | At least one is required. |
| `.program(name, package, file)` | Same, starting with the text in `file` (path relative to this file). | |
| `.wire(from, to)` | Output `from` feeds input `to`: value to value, or event to event. One output may feed many inputs. | An unwired value input reads its package default. An unwired event input gets only what `ui.send` sends. |
| `.autoplay()` | The run starts when the page opens. | The page opens paused at the first moment. |
| `.whenBroken(line)` | While the run is broken, the whole page is replaced by this one line of text. | The page stays; `ui.transport` shows "broken" and `ui.log` shows why. |
| `.page(piece, ...)` | The page. Pieces are stacked top to bottom and fill the window. Use exactly once, last. | Required. |

All programs share one clock. Pause, step back, the time slider and start over act on all of them.

## Pieces

### Arranging

| Piece | Meaning |
|---|---|
| `ui.row(piece, ...)` | Side by side, left to right. |
| `ui.column(piece, ...)` | Stacked, top to bottom. |
| `ui.tabs(piece, ...)` | The pieces share one place, one shown at a time. The first is shown at the start. A tab bar picks. |

### Showing

| Piece | Meaning |
|---|---|
| `ui.editor(program)` | The program's text. Edits reach the core after a short pause in typing. Problems are underlined in the text. |
| `ui.view("program.view")` | A view from the package. |
| `ui.value("program.output")` | A readout of a value output's latest value. |
| `ui.problems()` | The problems of every program, with program and position. |
| `ui.problems(program, ...)` | The problems of the named programs only. |
| `ui.log()` | The core's log. |

Choosing a problem in a list puts the cursor there in that program's editor, opening its tab if needed.
If the program has no editor, choosing does nothing.
A problems list with nothing in it says "No problems".

### Controlling

| Piece | Meaning |
|---|---|
| `ui.knob("program.knob", ...)` | One control for one knob, or for several at once. Range comes from the package. With several, moving it sets them all to the same value; when the page opens and after start over, all are set to the first one's value. |
| `ui.transport()` | Pause/resume, step back one step, start over, the current time, and whether the run is running, paused or broken. |
| `ui.timeline()` | A time slider from the start to the latest moment reached. Dragging it pauses and moves the whole run. |
| `ui.send("program.input")` | A button that sends one event to an event input. |
| `ui.send("program.input", data)` | Same, carrying `data`, a literal in the shape the package declares. |
| `ui.resetText(program)` | A button that puts the program's text back to its starting text. It does not move time. |

### Modifiers

Chain these on a piece.

| Modifier | On | Meaning | If left out |
|---|---|---|---|
| `.title(text)` | any piece | The piece's label: a heading above it, a button's or control's caption, or its tab's name inside `ui.tabs`. | See below. |
| `.share(n)` | any piece | Takes `n` parts of the free space in its row, column or page. | See sizes. |
| `.large()` | `knob`, `value`, `send` | Drawn big. | Normal size. |
| `.readOnly()` | `editor` | The person can read and select the text but not change it. | Editable. |

**Default labels.** Views and rows and columns have no heading. `knob`, `value` and `send` are captioned
with the member name (`cutoff`), preceded by the program name when the client has more than one program
(`lead cutoff`). A knob driving several is captioned with their member name alone (`depth`).
An editor is headed by its program name when the client has more than one. `problems` is "Problems",
`log` is "Log". `resetText` is "Reset text". Inside tabs, the tab name is the default label
(for a view, `lead face`).

**Sizes.** There are two kinds of piece.
- **Panels** (`editor`, `view`, `problems`, `log`, `tabs`) stretch. Free space is divided equally among them; `.share(n)` changes the proportions.
- **Controls** (`knob`, `value`, `transport`, `timeline`, `send`, `resetText`) take only the room they need.
  `timeline` is as wide as its container.
- A `row` or `column` stretches if anything in it is a panel, and otherwise acts as a control.

On a screen too narrow for a row, its pieces stack in order.

## Common shapes

```js
ui.column(ui.editor("a").share(3), ui.problems())      // problems under the text
ui.tabs(ui.problems(), ui.log())                       // one place, two lists
ui.tabs(ui.editor("a"), ui.editor("b"))                // one editor switching between texts
ui.row(ui.view("a.face"), ui.knob("a.cutoff"))         // a knob beside a view
ui.knob("a.depth", "b.depth")                          // one knob driving two
```

## Rules the checker enforces

Each message is printed as `file:line:column: message`. Words in `<>` are filled in.
Where a name is unknown, the checker adds `Did you mean "<name>"?` when one is close.

| # | Rule | Message |
|---|---|---|
| 1 | The file is the import line and one default-export chain. | `A client file holds only the import line and one "export default client(...)" chain.` |
| 2 | The import is the fixed one. | `The first line must be: import { client, ui } from "workbench";` |
| 3 | Arguments are literals or `ui.` chains. | `Write the value here directly; variables, functions and computed values are not allowed.` |
| 4 | `client` has a non-empty title. | `client() needs a title, such as client("My bench").` |
| 5 | Methods and modifiers exist. | `There is no "<name>" here. Choose one of: <list>.` |
| 6 | Argument count and types match the tables. | `<method> takes <expected>; got <found>.` |
| 7 | At least one program. | `Add a program: .program("name", "package").` |
| 8 | Program names are well formed. | `"<name>" is not a program name: use letters and digits, starting with a letter.` |
| 9 | Program names are unique. | `There is already a program called "<name>".` |
| 10 | The package exists. | `No package called "<package>". Available: <list>.` |
| 11 | The starting file can be read. | `Cannot read the starting text "<file>".` |
| 12 | A program name used anywhere is declared. | `No program called "<name>". Programs: <list>.` |
| 13 | A member is written `program.member`. | `Write "<text>" as "program.member".` |
| 14 | The member exists and is the kind needed. | `"<program>" has no <kind> called "<member>". It has: <list>.` |
| 15 | A wire goes from an output to an input. | `.wire goes from an output to an input; "<member>" is not an <output or input>.` |
| 16 | Both ends of a wire are the same kind. | `Cannot wire <value or event> "<from>" to <value or event> "<to>".` |
| 17 | Events or values on a wire have matching types. | `"<from>" carries <type> but "<to>" takes <type>.` |
| 18 | An input has at most one wire. | `"<to>" is already fed by "<from>".` |
| 19 | Wires form no loop. | `These wires form a loop: <a → b → a>.` |
| 20 | `ui.send` data fits the event. | `"<input>" takes <shape>; got <found>.` |
| 21 | `ui.value` names a value output. | `ui.value shows a value output; "<member>" is not one.` |
| 22 | Knobs on one control have the same range. | `"<a>" ranges <range> but "<b>" ranges <range>; one control needs one range.` |
| 23 | A knob is on only one control, unless each of those controls drives just it. | `"<knob>" is driven by two different controls.` |
| 24 | `.page` appears once, last, with at least one piece. | `End the chain with one .page(...) holding at least one piece.` |
| 25 | `.autoplay` and `.whenBroken` appear at most once. | `.<method> is already set.` |
| 26 | Without `.autoplay()`, the page has `ui.transport()`. | `Nothing can start the run. Add .autoplay() or ui.transport().` |
| 27 | A modifier is used on a piece that allows it. | `.<modifier> does not apply to ui.<piece>.` |
| 28 | `.share` is a positive number. | `.share needs a number above 0.` |
| 29 | `ui.tabs` has at least two pieces. | `ui.tabs needs two or more pieces.` |
| 30 | Each tab has a name. A row, column, tabs or control in tabs needs `.title`. | `Give this tab a name with .title("...").` |
| 31 | `ui.row` and `ui.column` are not empty. | `ui.<piece> needs at least one piece.` |

A program with no editor, view or knob on the page is fine: it still runs.

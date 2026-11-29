# The client language: reference

A client is one JavaScript file that describes a workbench page: which programs run, how they
are joined, and what the person sees and touches. A reader program turns the file into the
working page. The file is **read, never run**: it is a description that happens to be valid
JavaScript.

```js
import { client, row, column, editor, problems, view, knob, transport } from "workbench/client";

export default client("Plot")
  .program("curve", "plot", "./curve.plot")
  .page(
    row(
      column(editor().grow(3), problems()),
      column(view("graph"), row(knob("zoom"), transport())),
    ),
  );
```

## 1. Shape of the file

- One `import { … } from "workbench/client"` line, then one `export default client("…")…;`.
  Nothing else except comments.
- Every argument is a **plain value** (string, number, `true`/`false`, or an array/object of
  those) or a **chain** started by one of the imported words. No variables, no functions, no
  arithmetic, no `${}`, no spread.
- A string is always exactly one of: **one name** (of a program, package, view, knob, input,
  output, key), **one file path**, or **words shown to the person**. Never two names joined
  with a dot.
- There are two kinds of chain:
  - the **client chain** (`client(…).program(…).wire(…).page(…)`). Each call is a complete
    statement on its own. No call changes the meaning of the one before or after it, so the
    order is free. The customary order is: programs, wires, `starts`, `page`, `whenBroken`.
  - **piece chains** (`knob("zoom").of("a").label("Zoom")`). A piece is one thing on the page;
    the calls after it describe that one piece, in any order.

## 2. The client chain

| Call | Meaning | Left out |
|---|---|---|
| `client(title)` | Starts the file. `title` is the page's title. | Required. |
| `.program(name, package)`<br>`.program(name, package, file)` | Runs one program, called `name`, in the language `package`. `file` is the path, relative to this file, of its starting text. Call once per program; several programs may use one package. Names: a letter, then letters, digits, `-` or `_`. | At least one is required. No `file`: the package's own starter text. |
| `.wire(from(program, output), to(program, input), …)` | The output feeds the input(s), every step. One `from`, then one or more `to`. A value goes to a value input; events go to an event input. A value input takes one wire; an event input may take many (the events merge). | Nothing is joined. An unwired value input reads its package's resting value; an unwired event input gets only what buttons send it. |
| `.starts("running")`<br>`.starts("paused")` | What the run does when the page opens. | `"running"`. |
| `.page(piece)` | The one piece that fills the page (usually a `row` or `column`). | Required, exactly once. |
| `.whenBroken(piece)` | While the run is broken, this piece is shown **instead of** the whole page. It leaves when the run is no longer broken. | The page stays, and a strip across the top shows the core's reason for the break and a "start over" button. |

## 3. Pieces

### Arranging

| Piece | Meaning |
|---|---|
| `row(a, b, …)` | Its pieces side by side, left to right. |
| `column(a, b, …)` | Its pieces one above another, top to bottom. |
| `tabs(a, b, …)` | Its pieces share one place; one is shown at a time and the person switches by title. The first is shown at the start. A tab's title is the piece's label. Hidden tabs keep running. |

### Showing a program

| Piece | Meaning | `.of(…)` left out |
|---|---|---|
| `editor()` | The program's text, editable. Problems are also underlined in the text. With several programs it is **one** editor with a switch between the texts, in the order given. | All programs, in the order declared. |
| `problems()` | The list of problems, with positions. Choosing one moves an editor of that program to the place. | All programs. |
| `log()` | The core's log, newest last. | The whole log. |
| `view(name)` | The package's finished view called `name`, for one program. | The one program that has a view by that name. |
| `knob(name)` | A control for the knob `name`, with the package's range. With several programs it is **one** control that sets them all. | The one program that has a knob by that name. |
| `readout(name)` | The latest value of the output `name` (for an event output, the latest event). | The one program that has an output by that name. |

`.of(program, …)` says which programs a piece is about. For `view`, `knob` and `readout`,
leaving it out is allowed only when exactly one program has that name; otherwise the checker
asks for it. Leaving it out never means "all" for these three.

### Time

| Piece | Meaning |
|---|---|
| `transport()` | Pause/resume, one step back, one step forward, start over, and the current moment. `.step(n)`: back and forward move `n` clock steps (left out: 1). |
| `timeline()` | A slider over the recorded run, from the start to the latest moment. Dragging pauses the run and moves every program to that moment together. |

There is one clock for the whole client; all programs always move in time together.

### Other

| Piece | Meaning |
|---|---|
| `text(words)` | The words, as written. |
| `button(words)` | A button. It needs exactly one action (below). |

Button actions (exactly one per button):

| Action | Meaning | `.of(…)` left out |
|---|---|---|
| `.restoresText()` | Puts the text back to its starting text. | All programs. |
| `.sends(input)`<br>`.sends(input, value)` | Sends one event to the event input `input`. `value` is a plain value. With several programs, each gets the event at the same step. | The one program with an event input by that name. |
| `.sets(knob, value)` | Sets the knob. | The one program with a knob by that name. |
| `.pauses()` `.resumes()` `.startsOver()` | Tell the run so. | (`.of` not allowed.) |

### Calls any piece accepts

| Call | Meaning | Left out |
|---|---|---|
| `.label(words)` | The words shown with the piece, and its title in `tabs`. | `knob`, `readout`: the name, with the program's name before it when the client has several programs and the piece is about one of them ("lead cutoff"). `editor`: the program's name when there is one program and the client has several, otherwise "Text". `problems`: "Problems". `log`: "Log". `view`: the view's name, used as a tab title only. Others: none. |
| `.grow(n)` | The piece takes `n` shares of the spare room in its row or column. | See sizes. |
| `.large()` | Drawn at about twice its usual size. For `knob`, `readout`, `text`, `button`, `transport`. | Usual size. |

### Calls for one kind of piece

| Call | On | Meaning | Left out |
|---|---|---|---|
| `.readOnly()` | `editor` | The text can be read and selected, not changed. | Editable. |
| `.digits(n)` | `readout` | Numbers are shown with `n` decimal places. | 2. |
| `.key(name)` | `button` | Pressing this key presses the button, except while typing in an editor. `name` is a standard key name: `"ArrowLeft"`, `" "`, `"r"`. | No key. |
| `.step(n)` | `transport` | See above. | 1. |

## 4. Sizes

There are no pixel sizes. Along a row or a column:

- **small pieces** take the room they need: `knob`, `readout`, `transport`, `button`, `text`,
  and `timeline` when in a column;
- **roomy pieces** split what is left equally: `editor`, `problems`, `log`, `view`, `tabs`,
  `timeline` when in a row, and any `row` or `column` that contains a roomy piece;
- `.grow(n)` makes any piece roomy with `n` shares; a roomy piece without it has 1 share.

Across (the height in a row, the width in a column) every piece fills its place.

## 5. What happens without being said

- The text in an editor is given to the core a moment after the person stops typing.
- Setting a knob, sending an event, or changing a text at an earlier moment drops what was
  recorded after that moment. Otherwise resuming from an earlier moment replays the recording
  and then carries on live.
- A page with no editor shows no text; a page with no `problems()` shows no problems; and so
  on. Nothing appears that the file does not name, except the strip described at `.whenBroken`.
- A program that no piece shows still runs.

## 6. The checker

The checker reads the file and the declarations of the packages it names. Errors stop the page
from being built; warnings do not. `LINE` is where it found the fault.

### File

| # | Rule | Message |
|---|---|---|
| F1 | Only the import and the default export. | `LINE: only the import line and "export default client(...)" may appear in a client file; remove this statement.` |
| F2 | The export starts with `client(title)`. | `LINE: the default export must begin with client("title").` |
| F3 | Arguments are plain values or chains. | `LINE: "X" is not a plain value or a piece; write the value itself here (no variables, functions, sums or ${}).` |
| F4 | Only words of this language. | `LINE: "stack" is not part of the client language. Did you mean "column"?` |
| F5 | Every word used is imported. | `LINE: "tabs" is used but not imported. The import line should read: import { … } from "workbench/client";` (printed in full) |
| F6 | A call is used on a thing that has it. | `LINE: .readOnly() belongs to editor, not to view. view accepts: .of .label .grow.` |
| F7 | Right number and kind of arguments. | `LINE: knob takes one name in quotes; it was given 2 arguments. To name the program, write knob("zoom").of("curve").` |
| F8 | A call appears once in a piece chain. | `LINE: .of(...) appears twice on this knob; put all the programs in one .of(...).` |
| F9 | A name is one name. | `LINE: "keys.played" is two names. Write them apart: from("keys", "played").` |

### Client chain

| # | Rule | Message |
|---|---|---|
| C1 | At least one program. | `a client needs at least one .program(name, package).` |
| C2 | Program names differ. | `LINE: there are two programs called "lead"; give each its own name.` |
| C3 | The package exists. | `LINE: there is no package "lead". Packages: keys, mixer, voice. The order is .program(name, package).` |
| C4 | The text file exists. | `LINE: no file at "./lead.voice" (looked beside this file).` |
| C5 | Exactly one page. | `a client needs one .page(...).` / `LINE: second .page(...); a client has one page. Put both pieces in a row, column or tabs.` |
| C6 | `.starts` and `.whenBroken` at most once; `.starts` takes one of two words. | `LINE: .starts takes "running" or "paused", not "auto".` / `LINE: second .starts(...).` |
| C7 | A program name is well formed. | `LINE: "lead voice" cannot be a program name; use letters, digits, - and _ , starting with a letter.` |

### Wires

| # | Rule | Message |
|---|---|---|
| W1 | First `from`, then `to`s. | `LINE: a wire is .wire(from(program, output), to(program, input), ...).` |
| W2 | The ends exist. | `LINE: "keys" has no output "play". Outputs of keys (package keys): played.` (likewise for inputs and for programs) |
| W3 | Like joins like. | `LINE: keys played is a stream of events, but mixer a reads a value; a wire joins a value to a value or events to events.` |
| W4 | One wire per value input. | `LINE: mixer a is already fed by lead signal (line N); a value input takes one wire.` |
| W5 | (warning) Value input left unwired. | `warning: mixer c is not wired; it will read its resting value.` |

### Pieces

| # | Rule | Message |
|---|---|---|
| P1 | The name exists on the program. | `LINE: "curve" has no view "graf". Views of curve (package plot): graph.` |
| P2 | Without `.of`, exactly one program has the name. | `LINE: knob "depth" is found on lead, pad and bass. Add .of("lead") for one, or .of("lead", "pad", "bass") for one knob that drives them all.` / `LINE: no program has a knob "depht". Knobs: lead cutoff, lead depth, …` |
| P3 | `.of` names declared programs. | `LINE: there is no program "leed". Programs: lead, pad, bass, keys, mixer.` |
| P4 | `view` and `readout` are about one program. | `LINE: a view shows one program; .of was given 2. Use one view(...) for each.` |
| P5 | Knobs driven together have the same range. | `LINE: lead depth runs 0 to 1 but mixer depth runs 0 to 10; a shared knob needs the same range on every program.` |
| P6 | Two knob pieces for one knob are about the same programs. | `LINE: lead depth is also driven by the knob on line N, which drives lead, pad and bass; the two would disagree. Give both the same .of(...).` |
| P7 | A view of a program appears once in the page (and may appear once more in `.whenBroken`). | `LINE: the view "graph" of curve is already on the page (line N); a view can be placed once.` |
| P8 | A button has exactly one action. | `LINE: button "Reset" does nothing; add one of .restoresText() .sends() .sets() .pauses() .resumes() .startsOver().` / `LINE: button "Reset" has two actions; make two buttons.` |
| P9 | `.sends` names an event input. | `LINE: mixer a reads a value, not events; only a wire can feed it.` |
| P10 | `.sets` is inside the knob's range. | `LINE: 12 is outside the range of mixer level (0 to 1).` |
| P11 | A key is used by one button. | `LINE: the key "ArrowLeft" is already taken by the button on line N.` |
| P12 | `row`, `column`, `tabs` are not empty; numbers are sensible. | `LINE: this row is empty.` / `LINE: .grow takes a number above 0.` |
| P13 | (warning) `tabs` with one piece. | `warning: LINE: tabs with one piece; nothing to switch between.` |
| P14 | (warning) Opens paused with no way to resume. | `warning: the page opens paused and has no transport() and no button that .resumes().` |
| P15 | (warning) A program is neither shown nor wired. | `warning: LINE: program "pad" runs, but no piece shows it and no wire leaves it.` |
| P16 | (warning) A starting text has problems. | `warning: LINE: "./lead.voice" has 2 problems as written (first: line 3, …).` |
| P17 | (warning) An imported word is unused. | `warning: "log" is imported but not used.` |

## 7. All the words

Start: `client`. Client chain: `.program .wire .starts .page .whenBroken`.
Wire ends: `from to`.
Pieces: `row column tabs editor problems log view knob readout transport timeline text button`.
On any piece: `.label .grow .large`; on pieces about programs: `.of`.
On one kind: `.readOnly` (editor), `.digits` (readout), `.step` (transport), `.key` (button),
`.restoresText .sends .sets .pauses .resumes .startsOver` (button).

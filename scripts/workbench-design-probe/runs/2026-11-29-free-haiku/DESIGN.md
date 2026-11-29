# Stage: reference

A Stage file describes one page. It says which programs the page holds, which package each one uses, what text each starts with, which page knobs drive which program knobs, which outputs feed which inputs, what the person sees, and what replaces it when the run breaks.

Stage describes. It does not compute, draw, style, or react to values.

File extension: `.stage`.

---

## 1. Shape of a file

- Plain text, UTF-8.
- Indentation is exactly two spaces per level. Tabs are errors.
- A line is one of: blank; a comment (`#` to end of line, only where `#` starts a non-text line); or a declaration.
- A line that ends in `:` opens a block. Its children are the following lines indented two more spaces. A block ends at the first line indented less.
- Names are lowercase letters, digits and `_`, starting with a letter. This applies to program ids, knob names, package names, and (taken from the package) view and port names.
- Strings are in double quotes. The only escapes are `\"` and `\\`.
- Numbers are plain decimals (`2`, `0.5`).

## 2. Order

1. `page` is the first non-comment line. Exactly one.
2. `program`, `knob`, `wire`, `when` may appear in any order, any number of times (`when` at most once).
3. `layout:` appears exactly once, after everything else.

---

## 3. Declarations

### 3.1 `page`

```
page "Title"
page "Title" running
page "Title" paused
```

The title is shown in the page header. The optional word says whether the run starts when the page opens.
**Left out:** `paused`.

### 3.2 `program`

```
program <id> uses <package>
  text:
    | first line of the starting text
    | second line
```

or, for a text the person cannot change:

```
program <id> uses <package>
  text locked:
    | line
```

- `<id>` is unique on the page. `<package>` must be a loaded package.
- The `text` block is the **starting text**. Each line begins with `|` and one space; everything after that one space is the text, including any further leading spaces. A bare `|` is an empty line.
- A `text` block is required. A `text:` block with no lines means the empty text.
- `locked` means the person cannot edit the text. The editor shows it read-only.
- **Left out:** the text is editable.

### 3.3 `knob`

```
knob <name> = <program>.<knob>
knob <name> = <program>.<knob>, <program>.<knob>, ...
```

- Declares a page knob. Moving it writes the same value to every listed program knob.
- Every listed target must exist and have the same range (minimum and maximum). The default value is the first target's default, and every target starts at that value.
- A page knob must be placed exactly once in `layout` (rule E302).

### 3.4 `wire`

```
wire <program>.<output> -> <program>.<input>
```

- Connects an output to an input. Value output to value input, or event output to event input.
- An input takes at most one wire. An output may feed any number of inputs.
- **Left out:**
  - an unwired value input reads the package's declared default;
  - an unwired event input receives no events;
  - an unwired output goes nowhere (the package decides whether it makes sound or anything else on its own).

### 3.5 `when`

```
when broken show only "Something went wrong"
```

- The only condition is `broken`: some program's run has failed.
- While broken, the page shows the given text and nothing else. The transport, the log and the editors are hidden too.
- **Left out:** the layout stays. The transport shows status `broken`, and the log holds the reason.

---

## 4. Layout

```
layout:
  <node>
  <node>
```

A node is a container or a widget.

### 4.1 Containers

| Line | Meaning |
|---|---|
| `row` | Children side by side, left to right. |
| `column` | Children stacked, top to bottom. |
| `one-of` | Children, one shown at a time, each under a tab. Needs at least two children. |

A container line has this shape, in this order, all parts optional except the keyword and the colon:

```
<container> [<weight> ...] [as "Label"]:
```

- **Weights** are whole numbers above zero, one per child. They share the space in proportion (`row 2 1:` gives two thirds and one third). **Left out:** equal shares. A weight count that differs from the child count is an error.
- `as "Label"` sets the tab label (inside `one-of`) or the title (elsewhere).

### 4.2 Widgets

One line each. A widget takes these forms, optionally followed by `large` (knobs only) and `as "Label"`:

| Line | Shows | Notes |
|---|---|---|
| `editor <p> [<p> ...]` | The text of each listed program. One program: one editor. Several: one editor with a tab per program. | Locked programs are read-only. |
| `view <p>.<v>` | View `<v>` of program `<p>`, as the package draws it. | Views of programs not placed are not shown. |
| `readout <p>.<o>` | The latest value of value output `<o>`, as text. | Event outputs are an error. |
| `knob <name>` | The page knob, with its range and current value. | `large` makes the control bigger. |
| `problems [<p> ...]` | The problems in the listed programs' texts, each with line and column. | No list: all programs. |
| `log` | The core's log of the run. | |
| `transport` | Status (`running`, `paused`, `broken`); a pause or resume button; a step-back button; a start-over button. | |
| `timeline` | A slider over the recorded time. Moves every program together. Moving it pauses the run. | |
| `button "<Label>" reset <p>` | A button that puts program `<p>`'s text back to its starting text. | No effect on locked programs (warning W503). |
| `text "<words>"` | A fixed line of text. | |

**Default labels** when `as` is left out: editor: the program id (or the tab's program id); view: the view name; readout: the output name; knob: the knob name; `problems`: `Problems`; `log`: `Log`; `transport` and `timeline`: none; `button`: its own label; `text`: its own words.

**Placement:**
- Each page knob is placed exactly once.
- Each view is placed at most once.
- Each program's editor is placed at most once.
- `problems`, `log`, `transport`, `timeline`, `readout`, `text` and `button` may be placed any number of times.
- A program with no placed editor still runs. Its text is not shown (warning W501).

---

## 5. Defaults at a glance

| Left out | Implied |
|---|---|
| `running` / `paused` on `page` | paused |
| `locked` on `text` | editable |
| Weights on a container | equal shares |
| `as` on a node | the default label of section 4.2 |
| `problems` with no list | all programs |
| Unwired value input | package default |
| Unwired event input | no events |
| `when broken` | the layout stays; transport shows `broken` |
| `one-of` tab selected at start | the first child |
| `large` on a knob | normal size |
| A view not placed | not shown, no error |

---

## 6. Rules a checker enforces

Each rule is reported as `line N: <message>` (errors) or `warning line N: <message>` (warnings). Errors stop the file from loading. Warnings are printed and the page loads.

Where a message has no line (a missing declaration), it is written without `line N:`.

### 6.1 Syntax

| Code | Condition | Message |
|---|---|---|
| E101 | Tab character | `use two spaces for indentation, not a tab` |
| E102 | Indentation not a multiple of two | `indentation must be a multiple of two spaces` |
| E103 | Unknown word `W` | `unknown word 'W'; did you mean 'K'?` (no suggestion if none is close) |
| E104 | A block line with no children | `'X' needs at least one line under it` |
| E105 | Indented line under a line that is not a block | `unexpected indentation under 'X'` |
| E106 | Unclosed string | `string starts at column C and never closes` |
| E107 | Invalid name | `'X' is not a valid name; use lowercase letters, digits and _, starting with a letter` |
| E108 | Text line not starting with `\|` | `lines inside a text block start with '\| '` |
| E109 | No `page` line, or it is not first | `the first line must be page "Title"` / `there is no page line` |

### 6.2 Declarations

| Code | Condition | Message |
|---|---|---|
| E201 | Program id declared twice | `program 'x' is already declared on line M` |
| E202 | Unknown package | `package 'x' is not loaded; loaded packages are: a, b` |
| E203 | Knob name declared twice | `knob 'x' is already declared on line M` |
| E204 | Target program unknown | `no program named 'x'` |
| E205 | Target knob not in the package | `program 'x' (package 'p') has no knob 'y'; its knobs are: ...` |
| E206 | Shared knob ranges differ | `knob 'k' joins a.k (min to max) and b.k (min to max); the ranges must match` |
| E207 | Wire starts at an input or ends at an output | `'x.y' is an input; a wire must start at an output` (and the mirror message) |
| E208 | Value output joined to event input, or the reverse | `wire joins value output 'a.o' to event input 'b.i'; the kinds must match` |
| E209 | Input already wired | `input 'x.y' already has a wire on line M` |
| E210 | Unknown port | `program 'x' has no port 'y'; its ports are: ...` |

### 6.3 Layout

| Code | Condition | Message |
|---|---|---|
| E301 | No `layout:` block, or more than one | `there must be exactly one layout: block` |
| E302 | Knob never placed | `knob 'k' is declared on line M but not placed in layout` |
| E303 | Knob placed twice | `knob 'k' is already placed on line M` |
| E304 | View placed twice | `view 'p.v' is already placed on line M` |
| E305 | Editor for a program placed twice | `editor for 'p' is already placed on line M` |
| E306 | Unknown view | `program 'p' (package 'k') has no view 'v'; its views are: ...` |
| E307 | `readout` of an event output | `'p.o' is an event output; readout needs a value output` |
| E308 | Weight count differs from child count | `'row' has 3 children but 2 weights` |
| E309 | Weight not a whole number above zero | `weights must be whole numbers above zero` |
| E310 | `one-of` with fewer than two children | `'one-of' needs at least two children` |
| E311 | `large` on something other than a knob | `'large' applies only to knob` |
| E312 | `reset` names an unknown program | `no program named 'x'` |
| E313 | Name in `editor` or `problems` is not a program | `'x' is not a program` |
| E314 | `view` or `readout` without `program.name` form | `'view' needs a program and a name, like lead.face` |
| E315 | `editor` with no program | `'editor' needs at least one program` |
| E316 | Container or widget with children that are not allowed | `'X' cannot have lines under it` |

### 6.4 When

| Code | Condition | Message |
|---|---|---|
| E401 | Condition other than `broken` | `'when' only accepts 'broken'` |
| E402 | More than one `when` line | `'when broken' is already declared on line M` |

### 6.5 Warnings

| Code | Condition | Message |
|---|---|---|
| W501 | Program has no placed editor | `program 'p' has no editor; its text is not shown` |
| W502 | No `transport` on the page | `nothing on the page lets the person pause the run` |
| W503 | `reset` on a locked program | `reset has no effect on locked program 'p'` |

Problems inside a program's text are not Stage errors. They come from the package and are shown by `problems`.

---

## 7. Assumed packages

The examples use these packages. They are assumed only for the examples; the checker reads the real declarations.

| Package | Inputs | Outputs | Knobs (min to max, default) | Views |
|---|---|---|---|---|
| `plot` | none | `area` (value) | `zoom` (0.5 to 4, 1) | `graph` |
| `voice` | `note` (event) | `signal` (value) | `cutoff` (200 to 8000, 1200); `depth` (0 to 1, 0.3) | `face` |
| `keys` | none | `played` (event) | none | `grid` |
| `mixer` | `a`, `b`, `c` (value) | `mix` (value) | `level` (0 to 1, 0.8) | `meter` |

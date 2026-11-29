# Bench: a language for workbench clients

A Bench file describes one page: which programs run, how they are connected, and what the person sees. It looks like HTML, but only the elements on this page exist. There is no CSS, no script, no expressions. File extension: `.bench`.

```
<workbench title="Curves">
  <program package="plot" file="curve.plot"/>

  <columns>
    <editor of="plot"/>
    <view of="plot.graph"/>
  </columns>
</workbench>
```

## Syntax

- One `<workbench>` element holds everything.
- Every element is closed: `<x .../>` or `<x ...> ... </x>`.
- Attribute values are in double quotes. Two attributes are switches written alone: `readonly`, `large`.
- No text between tags. Words shown on the page go in `label="..."`.
- Comments: `<!-- ... -->`. In values, write `&amp;` `&lt;` `&quot;` for `&` `<` `"`.
- Names are letters, digits, `_` and `-`, starting with a letter. Case matters.

## Naming things

- `lead` is a **program** (declared on this page).
- `lead.cutoff` is a **member** of it: a knob, view, input or output that its package declares.
- The attribute `of` always says what an element is about. Where a list is allowed, separate names with spaces.

Write a file in this order: programs, wires, layout.

## workbench

| attribute | meaning | if left out |
|---|---|---|
| `title` | browser tab title | `Workbench` |
| `start` | `running` or `paused` when the page opens | `running` |
| `broken` | if the run breaks, the **whole page** is replaced by this one line | the page stays, with the core's error in a bar at the top; time controls still work |

Several layout elements directly inside `<workbench>` are stacked top to bottom, as in `<rows>`.

## program

`<program name="lead" package="voice" file="lead.voice"/>`

| attribute | meaning | if left out |
|---|---|---|
| `package` | which language | required |
| `file` | its starting text; path relative to the `.bench` file | required |
| `name` | how the page refers to it | the package name |

Every program runs, whether or not anything on the page shows it. Edits are kept until the page is reloaded; the file is never written.

## wire

`<wire from="keys.played" to="lead.note"/>` connects an output to an input.

- `from` is an output, `to` is an input. Both must be values, or both event streams.
- One output may feed many inputs (write one wire each).
- A value input takes one wire. An event input may take several; their events are merged.
- An input with no wire gets whatever its package does by default.
- A loop of wires is allowed; the core delays it by one step.

## Layout

| element | meaning |
|---|---|
| `<rows>` | children top to bottom |
| `<columns>` | children left to right |
| `<tabs>` | children share one place; one is shown at a time; the first is shown at the start |

On a narrow screen, columns stack as rows.

**Space.** Panes are `editor`, `view`, `problems`, `log`, and any `rows`/`columns`/`tabs` that contains a pane. Panes divide the free space, each with `grow="1"`. Everything else (controls) takes only the space it needs. `grow="3"` on any element gives it three shares.

**label.** Any layout element, pane or control (not `program` or `wire`) may have `label`. On rows, columns, editor, view, problems and log it is a heading; on a child of `tabs` it is the tab's name; on a control it is the text on the control.

**Tab names**, if there is no `label`: editor = program name; view = view name; problems = `Problems` (with a count); log = `Log`. Any other child of `tabs` needs a `label`.

## Panes

| element | `of` | shows | if `of` is left out |
|---|---|---|---|
| `<editor of="lead"/>` | one program | its text, editable; problems are underlined in place. With `readonly`, the person cannot change it | required |
| `<view of="lead.face"/>` | one view | the package's element | required |
| `<problems of="student"/>` | list of programs | their problems with positions; clicking one goes to it in that program's editor, switching tabs if needed | all programs |
| `<log of="lead"/>` | list of programs | log lines | all programs |

An edit is sent to the core as the person types (after a short pause). While a text has problems, the core decides what keeps running.

## Controls

**knob** `<knob of="plot.zoom"/>`
A dial with its value, using the range the package declares. List several knobs to drive them together: `<knob of="lead.depth pad.depth bass.depth"/>`. They must have the same range. When the page opens, all are set to the first one's value. `large` makes it big. Default label: the knob name (required if the names differ).

**readout** `<readout of="plot.area"/>`
The latest value of one value output, as a number or short text. Default label: the output name.

**button** `<button do="..." label="..."/>`

| `do` | effect | `of` | default label |
|---|---|---|---|
| `pause` | pause | none | Pause |
| `resume` | resume | none | Play |
| `back` | pause and go back one step | none | Step back |
| `restart` | start the run over; texts and knobs stay | none | Start over |
| `revert` | put texts back to their `file` contents | list of programs; if left out, every program with an editable editor | Reset |
| `send` | send one event | list of event inputs; add `value="..."` if the event carries one | required |

`value` that reads as a number is sent as a number, otherwise as text.

**transport** `<transport/>`: play/pause, step back, start over, and the current time. Acts on the whole run.

**timeline** `<timeline/>`: play/pause and a slider from the start to the latest moment reached. Dragging pauses and moves every program together. Play from an earlier moment replays what was recorded.

There is one clock, so `transport` and `timeline` take no `of`.

## Not written, but always true

- A control or pane that shows the same thing as another stays in step with it.
- The page follows rewinding: views, readouts, knobs and log show the chosen moment. Editor texts do too.
- Changing a text, knob or sending an event while back in time discards what came after that moment.
- A problem in a program that no editor or problems list shows is simply not shown.

## Checker

The checker reports every error it finds as `file:line:column: message`, and builds no page if there is any. `{…}` is filled in.

| # | rule | message |
|---|---|---|
| 1 | tags close and nest properly | `<{tag}> is never closed. Write <{tag} .../> or add </{tag}>.` |
| 2 | one root | `The file must be one <workbench>…</workbench>.` |
| 3 | known element | `Unknown element <{tag}>. Elements are: program, wire, rows, columns, tabs, editor, view, problems, log, knob, readout, button, transport, timeline.` |
| 4 | known attribute | `<{tag}> has no attribute "{attr}". It takes: {list}.` |
| 5 | quoted values; bare only for switches | `Write {attr}="…" with double quotes.` |
| 6 | switch value | `"{attr}" is a switch: write it alone, like <{tag} {attr}/>.` (`="true"` is also accepted) |
| 7 | no text | `Text between tags is not shown. Put it in label="…".` |
| 8 | required attribute | `<{tag}> needs {attr}="…".` |
| 9 | allowed word | `{attr} must be one of: {list}. Got "{value}".` |
| 10 | valid name | `"{name}" is not a valid name: use letters, digits, _ and -, starting with a letter.` |
| 11 | program names differ | `Two programs are named "{name}". Give each its own name="…".` |
| 12 | package exists | `No package "{package}". Available: {list}.` |
| 13 | file exists | `Cannot read file "{file}".` |
| 14 | at least one program | `The page has no <program>.` |
| 15 | program exists | `No program "{name}". Programs: {list}.` |
| 16 | member exists | `"{program}" ({package}) has no "{member}". It has: {list with kinds}.` |
| 17 | right kind | `<{tag}> needs {wanted}, but "{ref}" is {found}.` |
| 18 | one name where one is allowed | `<{tag}> takes one name in {attr}, got {n}.` |
| 19 | wire kinds match | `Cannot wire {from} ({kind}) to {to} ({kind}).` |
| 20 | value input wired once | `"{to}" already has a wire. A value input takes one.` |
| 21 | shared knobs match | `{a} ranges {range} but {b} ranges {range}; one knob cannot drive both.` |
| 22 | shared knob label | `These knobs have different names. Add label="…".` |
| 23 | send has label | `<button do="send"> needs label="…".` |
| 24 | event value | `{ref} {needs a value / takes no value / cannot take "{value}"}.` |
| 25 | `of` not allowed | `<button do="{do}"> takes no "of": it acts on the whole run.` |
| 26 | tab names | `This child of <tabs> needs label="…".` |
| 27 | container not empty | `<{tag}> is empty.` |
| 28 | grow is positive | `grow must be a number above 0, got "{value}".` |
| 29 | programs and wires at top | `<{tag}> goes directly inside <workbench>.` |
| 30 | something to see | `The page shows nothing. Add a view, editor or control.` |
| 31 | childless elements | `<{tag}> cannot contain other elements.` |

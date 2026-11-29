# Bench: a language for workbench clients

A Bench file describes one workbench page. A reader program turns it into the working page over the core.
This page is the whole language.

## 1. Shape of a file

A Bench file is well-formed XML with one root, `<workbench>`. No namespaces, no DTD, no entities beyond the five XML ones. Comments (`<!-- -->`) are allowed anywhere.

Inside the root come two groups, in this order:

1. **Declarations** — what runs: `<program>`, `<wire>`, `<gang>`, `<set>`.
2. **Parts** — what the person sees and touches: everything else.

```xml
<workbench title="Plot">
  <program id="main" language="plot" src="main.plot"/>

  <row>
    <column>
      <editor of="main" size="3"/>
      <problems of="main"/>
    </column>
    <column>
      <view of="main.graph"/>
      <knob of="main.zoom"/>
      <transport/>
    </column>
  </row>
</workbench>
```

Three conventions hold everywhere:

- **`of` says what a part is about.** Its value is one name or several separated by spaces.
- **Names.** A program is named by its `id` (`lead`). Something a package declares is named `program.member` (`lead.cutoff`, `main.graph`, `keys.played`). A gang is named by its `id`. Three facts about the run are named `run.time` (seconds), `run.step` (step number) and `run.state` (`running`, `paused` or `broken`).
- **Yes/no attributes** take `"true"` or `"false"`.

The reader checks the file against the packages' declarations before building anything. If the checker prints an error (section 6) no page is built.

## 2. Declarations

### `<workbench>`

| attribute | meaning | left out |
|---|---|---|
| `title` | the page's title | `Workbench` |
| `start` | `running` or `paused`: the run's state when the page opens | `running` |
| `rate` | steps per second of the clock | the core's own rate |

There is one run per page. All programs step together on one clock, so pausing, stepping and moving in time always act on every program at once.

### `<program id language src locked/>`

One running program. Empty element.

| attribute | meaning | left out |
|---|---|---|
| `id` | its name on this page. Letters, digits and `-`, starting with a letter. `run` is taken. | required |
| `language` | the package that checks and runs it | required |
| `src` | file holding its starting text, relative to this file | starts as empty text |
| `locked` | `true`: nothing on the page can change its text. An editor shows it read-only. | `false` |

Several programs may use the same language. The starting text is remembered for `revert`.

### `<wire from to/>`

Carries an output of one program to an input of another (or the same) program. `from` is `program.output`, `to` is `program.input`. Both must be the same kind: value to value, events to events.

- An output may feed any number of wires, or none.
- A value input takes at most one wire. Left unwired, it reads the resting value its package declares.
- An event input may take several wires; their events are merged in the order the wires are written. Left unwired, it gets only what buttons send.
- Value wires may not form a loop.

### `<gang id of/>`

Ties two or more knobs into one. `of` lists them (`lead.depth pad.depth bass.depth`). All members must have the same range. From then on the gang is the knob: setting it sets every member in the same step, and members can no longer be set one by one. It starts at the first member's starting value.

### `<set knob value/>`

Gives a knob (or gang) its value at the start of the run. Left out, a knob starts at the value its package declares.

## 3. Parts

Parts written directly inside `<workbench>` are stacked top to bottom and fill the page.

### Attributes every part takes

| attribute | meaning | left out |
|---|---|---|
| `size` | a number: its share of the room left over in its row or column. `fit`: only the room it needs. | see each part: **box** means `1`, **control** means `fit` |
| `label` | words shown with the part: a caption, or the tab's name inside `<tabs>` | see each part |
| `when` | run states in which the part is shown, from `running paused broken`. Hidden parts take no room. | always shown |

### Containers

| part | meaning | default size |
|---|---|---|
| `<row>` | children side by side, left to right | `fit` if every child is `fit`, else `1` |
| `<column>` | children stacked, top to bottom | same rule |
| `<tabs>` | children share one place; one is shown at a time, picked from a strip of tab names. Needs two or more children. The first is shown at the start. | box |

`label` left out: rows and columns have no caption. A child of `<tabs>` without `label` is named after itself: `Problems`, `Log`, `Editor`, the view's name, and so on.

### Parts that show a program

| part | `of` | meaning | default size | `label` left out |
|---|---|---|---|---|
| `<editor of/>` | one or more program ids | The text, editable unless the program is locked. Problems are marked in the text at their positions. With several ids it shows one text at a time, with a switcher named by the ids. Edits go to the core a moment after typing stops. | box | no caption |
| `<view of/>` | one `program.view` | The package's finished element for that program. Each view may be placed once. | box | no caption |
| `<problems of/>` | program ids; left out: all programs | The problems in those texts, with positions. Choosing one moves to its place in an editor of that program if the page has one. With several programs each line begins with the program's id. | box | no caption |
| `<log/>` | — | The run's log, newest last. | box | no caption |
| `<knob of/>` | one `program.knob` or gang id | A control that shows and sets the knob over its declared range. `look`: `slider` (default), `dial` or `number`. Give it a number `size` to make it large. | control | the knob's or gang's name without the program id (`cutoff`) |
| `<readout of/>` | one `program.output`, `program.knob`, gang id, `run.time`, `run.step` or `run.state` | The latest value, as text. `digits`: decimals for numbers (default `2`). For an event output: the latest event. | control | the name's last word (`area`, `time`) |

### Parts for time and actions

**`<timeline/>`** — control. A slider from the start of the run to the latest recorded moment. Dragging it pauses the run and moves every program to that moment. While running, the thumb follows the latest moment.

**`<button do of value key>words</button>`** — control. `do` is one of:

| `do` | `of` | `value` | effect | words left out |
|---|---|---|---|---|
| `pause` | — | — | pause the run | `Pause` |
| `resume` | — | — | resume the run | `Resume` |
| `toggle` | — | — | pause if running, resume if paused | `Pause` / `Resume`, following the state |
| `back` | — | steps, default `1` | pause and move that many steps earlier | `Step back` |
| `forward` | — | steps, default `1` | while paused, move that many steps later | `Step` |
| `restart` | — | — | start the run over from step 0, keeping the current texts and knob values | `Start over` |
| `revert` | program ids | — | put those texts back to their starting text | `Reset` |
| `send` | one `program.input` (events) | the event, as the package reads it; may be left out for an event with no content | send one event | required |
| `set` | one `program.knob` or gang id | the value | set the knob | required |

`key` names a keyboard key that presses the button: one character, or `Space`, `Enter`, `Escape`, `ArrowLeft`, `ArrowRight`, `ArrowUp`, `ArrowDown`. It works only while the button is shown and the caret is not in an editor. A button that cannot act now (for example `forward` while running) is greyed.

**`<transport/>`** — control. Shorthand for exactly:

```xml
<row>
  <button do="toggle"/> <button do="back"/> <button do="forward"/> <button do="restart"/>
  <readout of="run.time"/>
</row>
```

**`<text>words</text>`** — control. The words, as written.

## 4. How the page behaves

- **Editing.** A changed text is sent to the core. If it has problems they are listed and marked, and the program keeps running its last good text.
- **Going back.** `back`, `forward` and the timeline move among recorded moments; every view, readout and knob shows that moment. If the person then changes anything (a text, a knob, an event), the record after that moment is dropped and the run continues from there.
- **Breaking.** When the run breaks, parts are shown or hidden by their `when`. If *no part in the file names `broken` in a `when`*, the reader lays a strip over the top of the page while the run is broken: the core's message, `Step back` and `Start over`. To say what a broken page looks like yourself, give some part `when="broken"`; the strip then never appears.
- **Hidden parts** (by `when` or an unpicked tab) keep their programs running; only the display goes.
- **Narrow pages.** The reader may stack a row's children when the page is too narrow. Colours, fonts and spacing are the reader's.

## 5. What is implied when left out

| left out | implied |
|---|---|
| `title` | `Workbench` |
| `start` | `running` |
| `rate` | the core's own rate |
| `src` | empty starting text |
| `locked` | `false` |
| a wire to a value input | it reads its package's resting value (warning W1) |
| a wire to an event input | it receives only what buttons send |
| `<set>` for a knob | the package's starting value; for a gang, the first member's |
| `of` on `<problems>` | all programs |
| `size` | boxes `1`; controls `fit`; a row or column of only `fit` children is `fit` |
| `label` | as listed per part |
| `when` | always shown |
| `look` | `slider` |
| `digits` | `2` |
| `value` on `back` / `forward` | `1` |
| words in a button | as listed per `do` |
| any part with `when` naming `broken` | the reader's strip over the page when the run breaks |
| an `<editor>` for a program | its text is never shown and cannot be changed by typing |

## 6. What the checker enforces

Messages are printed as `file:line: code message`. Errors (E) stop the page being built. Warnings (W) do not. Words in `«»` are filled in.

**Shape**

| code | rule | message |
|---|---|---|
| E01 | The file is well-formed XML with root `<workbench>`. | `not well-formed: «detail»` / `the root must be <workbench>, found <«x»>` |
| E02 | Only the elements on this page exist. | `<«x»> is not part of Bench. Parts: row, column, tabs, editor, view, problems, log, knob, readout, timeline, transport, button, text. Declarations: program, wire, gang, set.` |
| E03 | Only an element's own attributes are allowed. | `<«el»> has no attribute "«a»". It takes: «list».` |
| E04 | Required attributes are present. | `<«el»> needs "«a»".` |
| E05 | Declarations sit directly inside `<workbench>`, before the first part. | `<«el»> must be directly inside <workbench>, above the first part.` |
| E06 | Only `row`, `column` and `tabs` hold parts; `text` and `button` hold only words; the rest are empty. | `<«el»> cannot hold <«child»>. Only row, column and tabs hold parts.` |
| E07 | There is at least one part. | `the page is empty: add a part after the declarations.` |
| E08 | An attribute's value is one of those allowed. | `«a»="«v»" is not allowed on <«el»>. Use one of: «list».` |
| E09 | `size` is `fit` or a number above 0; `rate`, `digits` and step counts are whole numbers above 0 (`digits` may be 0). | `«a»="«v»" must be «what».` |

**Names**

| code | rule | message |
|---|---|---|
| E10 | Ids are unique among programs and gangs. | `the id "«id»" is already used at line «n».` |
| E11 | Ids are letters, digits and `-`, starting with a letter, and not `run`. | `"«id»" cannot be an id: use letters, digits and "-", starting with a letter; "run" is taken.` |
| E12 | `language` names a package the reader has. | `no package for language "«x»". Packages here: «list».` |
| E13 | A program id that is used exists. | `no program called "«x»". Programs: «list».` |
| E14 | `program.member` names something the package declares. | `"«prog»" («language») has no «kind» "«x»". Its «kind»s: «list».` |
| E15 | The name is of the kind the part needs. | `<«el»> needs «a view / a knob or gang / an output, knob, gang or run fact / program ids / an event input», but "«name»" is «what it is». «Hint, e.g. Use <knob of="main.zoom"/>.»` |
| E16 | `of` holds one name where one is asked for. | `<«el»> takes one name in "of", found «n».` |

**Wires, gangs, sets**

| code | rule | message |
|---|---|---|
| E20 | `from` is an output and `to` is an input. | `a wire runs from an output to an input; "«name»" is «what it is».` |
| E21 | Both ends are the same kind. | `cannot wire «from» («kind») to «to» («kind»).` |
| E22 | A value input has at most one wire. | `«input» already has a wire (line «n»). A value input takes one.` |
| E23 | Value wires form no loop. | `these wires form a loop: «a» → «b» → … → «a». Value wires may not loop.` |
| E30 | A gang lists two or more knobs, each once. | `a gang needs two or more different knobs.` |
| E31 | A gang's knobs share one range. | `gang "«id»": «k1» runs «lo»..«hi» but «k2» runs «lo»..«hi». Ganged knobs need the same range.` |
| E32 | A knob is in at most one gang. | `«knob» is already in gang "«id»".` |
| E33 | A ganged knob is not set or controlled alone (`<knob>`, `<set>`, `do="set"`). Reading it with `<readout>` is fine. | `«knob» belongs to gang "«id»". Use "«id»" here instead.` |
| E34 | A `<set>` or `do="set"` value is inside the knob's range. | `«value» is outside «knob»'s range «lo»..«hi».` |
| E35 | A knob or gang has at most one `<set>`. | `«knob» is already set at line «n».` |

**Parts**

| code | rule | message |
|---|---|---|
| E40 | `when` lists only `running`, `paused`, `broken`, at least one. | `when takes one or more of: running paused broken. Found "«x»".` |
| E41 | `<tabs>` has two or more children. | `<tabs> needs two or more parts to switch among.` |
| E42 | A view is placed at most once. | `the view «name» is already on the page (line «n»). A view can be placed once.` |
| E43 | A button has the `of` and `value` its `do` asks for, and no others. | `do="«x»" «needs / does not take» "«a»".` |
| E44 | `send` and `set` buttons have words. | `a «send/set» button needs words between its tags.` |
| E45 | `revert` does not name a locked program. | `"«id»" is locked, so its text never changes and cannot be reverted.` |
| E46 | A `key` is used by one button only. | `the key "«k»" is already used at line «n».` |
| E47 | If `start="paused"`, the page has a `<transport/>` or a `resume` or `toggle` button whose `when` allows `paused`. | `the run starts paused and nothing on the page can resume it.` |
| E48 | `<text>` has words. | `<text> is empty.` |

**Warnings**

| code | rule | message |
|---|---|---|
| W1 | A value input has no wire. | `«input» has no wire; it will read its resting value.` |
| W2 | A program is wired to nothing and no part is about it. | `program "«id»" is neither shown nor wired.` |
| W3 | A gang is used by no part and no `<set>`. | `gang "«id»" is never used.` |
| W4 | A `src` file cannot be found. | `cannot find "«path»"; "«id»" will start empty.` |
| W5 | An unlocked program appears in no `<editor>` but in a `<problems>`. | `"«id»" has no editor, so its problems cannot be fixed on this page.` |

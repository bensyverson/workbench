# A view's own dropdown: a select of set rows

2026-12-07, leaf v2Pu4C (select66). Lens Bench's prescription picked the glass behind each surface with a `<details>` disclosure holding one `set` row per catalog glass (a session-65 stopgap). Ben found the disclosure not ideal: it opens a long list inline, over the table. The view language had a native `.select` only for a target the kit can list itself (an enum, an `int in` range, a `choice` Control: `[gesture.options]`). A glass is a `String` from a catalog, with a label (nd, vd) that is not the value it writes, so the kit cannot list its options.

## The spelling

A `.select` with no `on:` lists its own options, spelled as radios already are:

```
el(.select, .(), [
  el(.option, .(checked: <bool>, on: set(<target>, <value>)), [text(<label>)]),
  …
])
```

- `option` joins the `Tag` enum (the native controls row). It is the only new name.
- `checked:` marks the option in force, as on a radio; lowering writes it as the DOM's `selected`.
- Each option's `on:` is a `set`, so its value is checked against the target's type where it is written (`[gesture.set]`), and a pick is that `set`: one edit, written as the target's literal. The page forwards the select's `change`; lowering values each option by its place, and `control_input::route` sends the picked option's `set`.
- The render check (W007) holds the spelling to one form: an `.option` outside a `.select`, an `.option` whose `on:` is not a `set`, and a `.select` with `on:` that holds `.option`s are findings.

## Options weighed

1. **Option rows of `set`, `checked:` the one in force (chosen).** It adds one tag and no gesture or attribute. It reuses what the checker already holds (a `set`'s value is the target's type) and the radio idiom VIEWS.md already teaches for options the author writes. The label is free text, so a catalog glass can show its nd and vd. It needs no type for the target beyond what `set` needs, so it serves texts, numbers, members and computed lists alike.
2. **`bind(<target>)` on the select, with `.option(value: <text>)` children.** This keeps `bind` as the one way a select writes. But an option's `value` would be a string the checker cannot type against the target, so a typo or a wrong type would surface only at the write. It would also need a new `value` attribute.
3. **A new gesture, `pick(<target>, [(<value>, <label>)])`, on the select.** It is compact, but it is a second spelling for "a list of values to a target" beside radios' `set`s. It goes against the smaller API surface rule, and every agent would have to learn its shape from a new row of the gesture table.
4. **Let the kit mark the selected option by comparing each `set`'s value with the target's value now, with no `checked:`.** The view would decide less. But a target may name its value by an alias: a Lens Bench surface may say a glass's six-digit code, while the option writes its name. The view knows the alias, and the kit does not, so `checked:` stays with the view, as on radios.

`selected:` (HTML's own name) was passed over for `checked:`: one attribute means "this choice is in force" for radios and options alike. An agent that writes `selected:` gets the checker's unknown-field refusal, which names the nearest field.

## Which workbenches it serves

- Lens Bench: the glass behind each surface. The dropdown lists air and the catalog's 36 glasses, each with its nd and vd, and a glass the catalog lacks is listed too, so the dropdown still shows what the text says.
- A non-founding one, the PEG language playground (`examples/gallery/playground/`, a JS sketch not yet ported): its example pick (COMPLETE.md items 2 and 3) is a `String` target naming one of the current language's example programs. The options depend on the language loaded, so no enum holds them. The same spelling lists them, with each example's one-line lesson in its label. Its starting-rule pick, from the rules the grammar declares, is the same shape.
- Where the target is an enum (the FM synth's waveform), `bind` on a childless select stays the spelling. The kit lists the members itself, and this design changes nothing there.

## A field the step left out

The first draft of this leaf left one gap. A Lens Bench surface with no `glass:` (air by default) had no literal to write (H011), so a pick on 4 of the 11 surfaces was dropped. That was a regression from the plain "air" text those surfaces showed before. The main thread ruled the fix the same day: write-back may insert an omitted labeled argument (`[path.literal]`).

- When a target's path ends at a record item's field that the step call left out, the write inserts `<field>: <literal>` after the call's last argument. An empty call takes it alone.
- The next write edits that literal, and undo takes the argument out.
- Picking air back writes `glass: "air"`. Nothing deletes the argument.
- It holds for every writer: `set`, `bind`, a Control's `to:` and a Grip. A Grip reads the value at the press from the Program (`GripHost::held`), because the text has no literal to read it from.
- A builder's once field with no step in the chain still has no call to write into, and stays H011.

## What it does not do

- **No disabled drawing for a target that cannot be written.** `[path.literal]` says such gestures are drawn disabled, but the page marks only Grips (`wb-disabled`). Bound inputs and set rows are not marked, and this leaf did not add the marking.

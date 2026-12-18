# Bench views: the codes

**The codes table of [VIEWS.md](VIEWS.md)**, kept apart so that VIEWS.md, which every package author reads, fits in one read of an agent's file tool. A package author needs only the code a finding prints. Rule ids here are unique across the kit's spec files, as in VIEWS.md.

**[views.codes]** Each code the render check and the page print: W (views), G (panels), H (the page) and N (Controls). A finding prints as `<file>:<line>:<col> <code> <message>`, then its tip. Numbers not listed (W002, W003, W004, W005, W006, W008, W010, W011, G001, G004, G006, H001 to H003, H005, H009, H010, H016, N013) are not printed: the checker refuses those cases with its own A or B codes, or the case cannot be written. H codes whose subject is not a view (package tests, tools) are listed so the table is whole.

| Code | Meaning |
|---|---|
| W001 | a view or panel trapped on a state (`[render.total]`) |
| W007 | framed markup that cannot land (`[land.root]`, `[land.at]`, an `at` inside a lifted element), a Grip in a view with no frame, an attribute on a tag that does not take it (`[attr.misplaced]`), an `.option` outside a `.select` of set rows or sending other than a `set`, a bound `.select` holding `.option`s (`[gesture.options]`), a `send` on an `.input`, `.select` or `.textarea` (`[gesture.send]`; a `.button` may send), and a `hold` on one of those or on an element with a `drag:` (`[gesture.one]`). Retired: an attribute that cannot be read or written in two letter cases, an HTML name in upper case (attributes are typed fields, tags enum members) |
| W009 | a send the host refuses, judged by type and range with no build: a bound control narrowed outside its target, a bound control whose `min` or `max` lies past its target's range or its integer type's width, a bound control over a target with no literal to write (`[path.literal]`: H011, the host would drop every write to it), a text past its Control's `max` (`[gesture.range]`, `[control.refused]`), a computed `hold` index outside its Control's places (`[gesture.hold]`). What a literal or a type rules out is the checker's |
| W012 | a drag that can never send: no `over` in the view gives its target's type (`[drag.over]`) |
| W013 | a warning: a view's drags can send more than 2,000 records, so the check judged a sample |
| W015 | a warning: a `transform` that turns an element that takes a gesture (on it, above it or inside it) by an angle that is not a multiple of 90 degrees; the page points through it, `wb run` cannot |
| W016 | an `image` node the page cannot draw (`[image.size]`): `rgba` not `width * height * 4` bytes long, a width or height under 0, a side over 32,767 pixels, or more than 16,777,216 pixels; it draws nothing |
| W017 | a `surface` in a workbench file's view: a workbench's panes ask the GPU for no program, so it draws nothing there (`[gpu.surface-workbench]`); `wb check` says so, and an `image` node is the way out |
| W019 | a warning: two lifted `.text` elements that cross in a pane 240 px across (`[land.overlap]`): their `at` points are frame units apart and their text is pixels high; one `at` and a `dy` or `dx` in pixels clears it at every scale |
| W020 | an `accumulate` surface whose `passes` is missing or not from 1 to 1,000,000 (`[gpu.accumulate]`); it draws nothing |
| G002 | a prop the box does not take (`[panel.props]`) |
| G003 | numbers that disagree (`max` at or under `min`, a meter's value outside them, `maxLines` above 1 without `wrap`); a wrong type is the checker's |
| G005 | `scroll` on a box with no height (`[panel.sizes]`) |
| G007 | a grid row of the wrong length; a child that is no box, a row outside a grid and a header after a row cannot be written (`[panel.box]`) |
| G008 | two children of one box with one key, and two sibling elements of a view (`[node.key]`) |
| G009 | boxes more than 200 deep |
| H004 | a frame threw: the run's, not a view's |
| H006 to H008 | a package test's expectation, error or failure to run: package tests, not views |
| H011 | a target that cannot be written: a path whose argument is computed, whose call is reached twice, or that names a once field with no step in the chain (a record item's omitted field is written by inserting its argument); its gestures are disabled (`[path.literal]`, `[grip.disabled]`); `wb gpu --set` says which of these it was, and what to write |
| H012 | a write-back that cannot apply: the text changed, or the edit does not build |
| H013 | an action that trapped, gave a file with a bad name, or gave two edits to one place (VIEWS.md, "Actions": `[action.edits]`, `[action.failures]`) |
| H014 | a device adapter absent or refused (`[control.devices]`) |
| H015 | a view that trapped on the page, shown by its part's text until the next rebuild, or a stack that cannot be placed |
| H017 | a package example run alone under an unsafe name: examples, not views |
| H018, H019 | a tool's view asking for an action or a reveal the host does not do: tools, not this spec |
| N012 | a record outside its type's range or a text past its `max`, refused, never clamped (`[control.refused]`) |


**[views.layout-notes]** **A panel's layout problems are information, not defects**: an overflow, a clipped or squeezed box, an empty or unmeasured one is a note. `wb preview` prints each with the fix that was tried and still exits 0, and the page shows WB007 (a panel that has such a problem at its pane's real size) as a note (`Severity::Note`), never a failure. A mistake of the panel itself (a G code) is an error. A warning for a box the author declared must fit is not built.

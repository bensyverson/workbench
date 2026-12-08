# Bench views: the codes

**The codes table of [VIEWS.md](VIEWS.md)**, kept apart so that VIEWS.md, which every package author reads, fits in one read of an agent's file tool (2026-12-06, [the stage 3 dogfood findings](../../project/2026-12-06-stage3-view-dogfood-findings.md)). It is for the leaves that build the checker, wb-ui and the render check; a package author needs only the code a finding prints. Rule ids here are unique across the kit's spec files, as in VIEWS.md.

**[views.codes]** Each code of kit/view (W), kit/panel (G) and the page's (H), and what it is in Bench. **Kept** codes keep their number and meaning, narrowed where the note says; **checker** codes become refusals of bench-check (their own A or B codes, citing this file's rule); **retired** numbers are not reused; **4jWnye** codes arrive with workbench views, stacks and page Controls. H codes whose subject is not a view (package tests, actions, tools) are kept for their owners and listed so the table is whole. A finding prints as `<file>:<line>:<col> <code> <message>`, then its tip.

| Code | In Bench | Meaning, and what changed |
|---|---|---|
| W001 | kept | a view or panel trapped on a state (`[render.total]`) |
| W002 | checker | a render's result is no string: a view's return type is `Node` or `Box` (`[ui.view]`) |
| W003 | retired | markup not well formed: there is no markup (`[node.text]`) |
| W004 | retired | an enabled Grip with no handle: a Grip is its handle (`[grip.handle]`) |
| W005 | checker | a gesture naming what the part lacks: a Control is a typed name (`[ui.names]`), a target a checked path (`[path.roots]`), a record a typed value (`[gesture.send]`) |
| W006 | retired | an impure render: a Bench function has no clock or random number (`[ui.functions]`) |
| W007 | kept, narrowed | framed markup that cannot land (`[land.root]`, `[land.at]`, an `at` inside a lifted element), a Grip in a view with no frame, an attribute on a tag that does not take it (`[attr.misplaced]`), an `.option` outside a `.select` of set rows or sending other than a `set`, a bound `.select` holding `.option`s (`[gesture.options]`), a `send` on an `.input`, `.select` or `.textarea` (`[gesture.send]`; a `.button` may send), and a `hold` on one of those or on an element with a `drag:` (`[gesture.one]`). Retired: an attribute that cannot be read or written in two letter cases, an HTML name in upper case (attributes are typed fields, tags enum members) |
| W008 | checker | no render export: a view is a `ui` entry whose shape the checker holds (`[ui.view]`) |
| W009 | kept, narrowed | a send the host refuses, judged by type and range with no build: a bound control narrowed outside its target, a bound control whose `min` or `max` lies past its target's range or its integer type's width, a text past its Control's `max` (`[gesture.range]`, `[control.refused]`), a computed `hold` index outside its Control's places (`[gesture.hold]`). What a literal or a type rules out is the checker's |
| W010 | retired | a bound input whose values cannot be listed: such inputs cannot be written (`[attr.input]`) |
| W011 | checker | previews that cannot be read: a `preview` entry is typed (`[ui.preview]`) |
| W012 | kept | a drag that can never send: no `over` in the view gives its target's type (`[drag.over]`) |
| W013 | kept | a warning: a view's drags can send more than 2,000 records, so the check judged a sample (leaf `drag`) |
| G001 | checker | a box's arguments: typed functions (`[panel.box]`) |
| G002 | kept | a prop the box does not take (`[panel.props]`) |
| G003 | kept, narrowed | numbers that disagree (`max` at or under `min`, a meter's value outside them, `maxLines` above 1 without `wrap`); a wrong type is the checker's |
| G004 | checker | a color literal: props take `Ink` only (`[panel.props]`) |
| G005 | kept | `scroll` on a box with no height (`[panel.sizes]`) |
| G006 | checker | a send missing or of no shape: a send is a typed `Gesture` (`[panel.sends]`) |
| G007 | kept, narrowed | a grid row of the wrong length; a child that is no box, a row outside a grid and a header after a row cannot be written (`[panel.box]`) |
| G008 | kept | two children of one box with one key, and now two sibling elements of a view (`[node.key]`) |
| G009 | kept | boxes more than 200 deep |
| H004 | kept | a frame threw: the run's, not a view's |
| H005 | retired | a JavaScript Program file made no Program: a Bench Program is a checked `pub let` |
| H006 to H008 | kept | a package test's expectation, error or failure to run: package tests, not views |
| H011 | kept | a target that cannot be written: a path whose argument is computed, whose call is reached twice, or that names a once field with no step in the chain (a record item's omitted field is written by inserting its argument); its gestures are disabled (`[path.literal]`, `[grip.disabled]`); `wb gpu --set` says which of these it was, and what to write |
| H012 | kept | a write-back that cannot apply: the text changed, or the edit does not build (leaf `paths`) |
| H013 | kept | an action that trapped, gave a file with a bad name, or gave two edits to one place (VIEWS.md, "Actions (draft)": `[action.edits]`, `[action.failures]`) |
| H014 | kept | a device adapter absent or refused (`[control.devices]`) |
| H015 | changed | kept: a view that trapped on the page, shown by its part's text until the next rebuild. Retired: a module or element that did not load (there are none). 4jWnye: a stack that cannot be placed |
| H016 | retired | a view's read failed: reads retire (`[render.receives]`) |
| H017 | kept | a package example run alone under an unsafe name: examples, not views |
| H018, H019 | kept | a tool's view asking for an action or a reveal the host does not do: tools, not this spec |
| H001 to H003, H009, H010 | retired | already retired in kit/page (the canvas; declared Controls) |
| N012 | kept | a record outside its type's range or a text past its `max`, refused, never clamped (`[control.refused]`) |
| N013 | checker | a Control the view's part lacks (`[ui.names]`) |


**[views.layout-notes]** **A panel's layout problems are information, not defects** (Ben, 2026-12-08): an overflow, a clipped or squeezed box, an empty or unmeasured one is a note. `wb preview` prints each with the fix that was tried and still exits 0, and the page shows WB007 (a panel that has such a problem at its pane's real size) as a note (`Severity::Note`), never a failure. A mistake of the panel itself (a G code) is an error as before. A warning for a box the author declared must fit is not built.

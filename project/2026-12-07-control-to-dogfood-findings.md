# Control-to dogfood findings: a button sends, and the doc gaps the legs hit

*Session 67, 2026-12-07, leaf `YsYJ0Y`. The dogfood of a Control's `to:` ([VIEWS.md](../kit/bench/VIEWS.md) `[control.to]`); its tasks, rules and check are in [scripts/control-to-dogfood](../scripts/control-to-dogfood/README.md). Method: [dogfooding.md](dogfooding.md).*

## Result

Four blind legs, two tasks (a lens designer's setup form, a synthesizer patch's settings form: neither a game) by two models (Sonnet, Haiku). **All four pass `check.sh`.** Reproduce one with `scripts/control-to-dogfood/check.sh scripts/control-to-dogfood/legs/<leg>` (the legs' files are in `scripts/control-to-dogfood/legs/`; `check.sh` builds `wb` and `play_controls` when they are missing).

| Leg | RESULT line | Runs of check.sh | Difficulty (leg's own) |
|---|---|---|---|
| `lens-sonnet` | controls=10 to=5 writes=5 guess=0 strain=0 | 1 | 1 |
| `lens-haiku` | guess=2 strain=1 | 1 | 2 |
| `synth-sonnet` | controls=12 to=5 writes=6 guess=0 | 1 | 1 |
| `synth-haiku` | guess=2 | 2 | 2 |

`synth-haiku`'s first run missed importing `send`; the checker's A001 tip named it and the second run passed. A leg with no GUESS or STRAIN line gets a `NOTE` from `run-controls.mjs`: that is the script saying it saw none, not a finding (`rules.md` now says so).

The kit's own claim held: a `to:` Control over a key path, an int place and an f64 place, a `choice` with `label:`, a text and a vec2 target, and a click that plays a Control with a value computed from state were all written from the docs alone, and each write landed in the right place in the right literal form.

## Friction, and what each leg wanted

1. **A `.button` that sends** (both Haiku legs). Both read `[gesture.one]`'s row, `send` "on any element but a native control", took `.button` for a native control, and drew the button as a `.div` (`lens-haiku` marked it STRAIN, `synth-haiku` GUESS). Both Sonnet legs wrote `el(.button, .(on: send(...)), ...)` and passed, because **nothing in the checker or the render check refused it**: the table's words were the only refusal. The behavior wanted: a button the person can see is a button, and clicking it plays a Control.
   - *Options:* (a) keep the words and refuse the button (a new finding; forces every button into a `.div`, which a screen reader cannot find); (b) drop the words, allow `send` on any element (then a `send` on an `.input` has two meanings, its own value and the click); (c) **allow `send` on a `.button` and refuse it on `.input`, `.select` and `.textarea`**, which hold a value of their own that `bind` or `play` carries; (d) a doc-only note that a button may send, leaving the table's words.
   - *Chosen (Ben's ruling, 2026-12-07): (c).* A click is all a button does. `[gesture.one]`, `[gesture.send]` and `[attr.input]` say so, and the render check now holds the other three (W007, `findings::send_rules`), which it did not before: the old refusal was the table's words alone.
2. **Where the `ui` block goes in a Program file** (three legs unsure). The fixture's builder is imported (`use "tonepatch" { Patch, … }`) and the Program is the leg's own file, so the block for `Patch` sits in the Program file, not the package's. `[ui.block]` said one block "beside its `language` block", and the last bullet of "What does not check yet" said a builder of another package keeps its block in the language's file. The reference solutions do put it in the Program file and it checks. *Fix:* `[ui.block]` and that bullet now say a Program file may hold the `ui` block of a builder it imports.
3. **`send` in the `use "view"` import examples** (`synth-haiku`'s first run, and `lens-haiku`'s GUESS: "send is a view-package name the pages call bare"). The examples listed `Node, View, el, text, …` and none named a gesture. *Fix:* the three `use "view"` examples in VIEWS.md list `send` and say a gesture is imported as it is used. (The checker's A001 tip already named the import; that is why the cost was one run.)
4. **`f64(...).clamped()` into a ranged target** (`lens-sonnet`). `send(thickness, .(value: f64(st.surfaces).clamped()))` worked from `[gesture.send]` and `[range.into]`; no friction beyond reading both. Recorded as the docs working.
5. **`.vector` needs no range; the `.record` row sat outside its table.** Named in the leaf, not in a leg file I could read: the `.record` row was written after `[control.to]`'s paragraph, so it fell out of the kinds table. *Fix:* the row is in the table; the `.vector` row says it takes no range.

## What changed in response

- **Ruling (1)**: a `.button` may take `send(<input>, <record>)`. VIEWS.md `[gesture.one]` (the table's row), `[gesture.send]`'s neighbor `[attr.input]`, and VIEW-CODES.md's W007 row say so. `wb-ui`'s render check refuses a `send` on `.input`, `.select` and `.textarea` with W007 (`crates/wb-ui/src/findings.rs`, `send_rules`). Tests: `crates/wb-ui/tests/it/send_native.rs` (a button's click is delivered as the Control's record; the three others are refused) and `crates/bench-check/tests/it/views_decls.rs` (`gesture_send_button_ok`: the checker holds a button's send to the Control's record type as any other element's).
- **Docs (2)**: the import examples, `[ui.block]` and the last "What does not check yet" bullet, the `.vector` row and the `.record` row of `[control.kinds]`, and `scripts/control-to-dogfood/rules.md` on the no-GUESS `NOTE`.

## Not changed, for the next batch

- Both Haiku legs reached for `send` on a native element that holds a value; the finding says what to write instead (`bind` or `play`). Whether a Haiku leg now reads it right is for the next combined batch, not a solo rerun (dogfooding.md, Cadence).
- `.points` is still not exercised (see the folder's README: a list of points can be a `to:` target only as a record's field, and the page's form committed nothing for a point edit).
- A test that was green on its first run: `a_button_that_sends_is_no_finding_and_a_click_on_it_sends_the_record` and `gesture_send_button_ok`. They hold what the Sonnet legs already showed (nothing refused a button); they guard the ruling against a later refusal.

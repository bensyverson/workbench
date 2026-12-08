# The hold gesture: a view plays a held Control

*2026-12-08, session 68. Main thread's design for leaf `hold68`; Ben asked for a piano-like key UI on the FM synth and for the gesture in the UI kit. Serves the FM synth (a piano), Lens Bench (hold to compare) and any drum pad or momentary switch; not founding.*

## The gap

A view reaches a person through `send` (fires on the click, at the release), `drag` (begins after 3 px) and the value gestures. None says "down at the press, up at the release". The generated controls view already has exactly that for `.triggers` and `.buttons` (`crates/wb-ui/src/controls_hold.rs`, `GestureKind::Hold`, ported from kit/page/host's `hold()`), but it has no VIEWS.md case, so a view cannot use it.

## The design

- **`on: hold(<input>, <index>)` makes an element a held trigger or button of a `.triggers` or `.buttons` Control.** It is a new `Gesture` case in `packages/view`, an `on:` gesture like the others (`[gesture.one]`: not with `send`, `grip` or a value gesture on one element). The press sends the Control's record with the slot on; the release sends it off. The records are the ones the Control's keys, MIDI and the generated form already send (`[control.kinds]`, `[control.devices]`), so the step that reads them changes nothing.
- **`<index>`** is an `int`. For `.triggers` it is the trigger's `index`: `first` up to `first + count - 1`, the same number the record carries and MIDI plays, with velocity 1 (`[control.devices]`). For `.buttons` it is the field's place in the record, from 0, as `keys:` lists them. A literal out of that range is refused where it is written. A computed one needs `.clamped()` or the conversion, as `send`'s does (`[gesture.send]`). A Control of another kind is refused, with the tip naming `send` or `drag`.
- **Every down has exactly one up.** The release ends a hold wherever it happens, on or off the page, and so do a lost pointer, a lost capture and Escape. A hold is not an edit, so there is no cancel: a sounding note must stop. When the element is removed under the pointer (a new text, a scrub, the view gone), the kit still sends the up. This invariant is the gesture's whole point, and its tests carry it.
- **Each pointer holds on its own**, so two fingers on a touch screen play a chord. That is `Held`'s per-pointer map, unchanged.
- **Sliding moves the hold.** While a pointer is held, moving it onto another `hold` element of the same Control sends an up for the old slot and a down for the new one. Moving it off every such element sends the up. That gives a glissando across piano keys and harms nothing elsewhere. The generated form's held buttons slide the same way, so there is one behavior.
- **A held slot is drawn held, whatever holds it.** The kit sets `data-held` on every `hold` element whose slot is down, from a pointer, a key or MIDI (the key path already holds that state in `keys.rs`), and the paper styles it (a darkening filter that works on HTML and SVG alike). A view therefore shows which keys sound with no state of its own, and a pointer's press shows at once, without a round trip through the run.
- **Logged and replayed like any record**: each down and up is an input record of the Control (`[gesture.delivered]`).

## Passed over

- **A new `HoldPhase` field filled by type** (as `DragPhase` is), on any record Control: more general, but it adds a second way to send triggers. The FM synth's `Key` record would need a parallel record and a second step input. The held kinds already define on and off.
- **A piano widget in the kit** (a `.triggers` form drawn as keys): that is music vocabulary in the kit (the overfit ruling). The piano is the FM synth's own view.
- **Velocity from where a key is struck**: the press could report its point in the element. Parked until a workbench asks for it. A view can approximate it today with several hold elements per key.
- **Taking `.buttons` by field name**: Bench has no field-name value. A place index matches `keys:`, which already counts that way.

## What the leaf builds

VIEWS.md (`[gesture.hold]` with the rules above, the table row, "What does not check yet" updated), the `view` package's case and `hold` function, bench-check's refusals, wb-ui's routing through `Held` (glide, `data-held` from every source, the up on removal), the paper's style, web/ only where the pointer wiring needs it, and the FM synth's piano view on `keys` placed in its page layout.

> **Built (leaf `QqYP9p`, hold68).** Three calls the design left open. (1) `data-held` is read from the records the Control plays, not from three separate states: `Player` observes every record it delivers (`hold_marks::Downs`), so a pointer, a key and a MIDI note are one source and a place two of them hold is on until the last holder lets go (corrected in review, rev68d: `Downs` counts a trigger's holders, so the first down sends the on record, later holders send nothing and only the last up sends the off; it was first built as a set, where one holder's up cut the note and darkened the key while another still held it). (2) A view's `hold` is read into the generated form's own gesture tuple with the role `hold:<index>`, resolved against the Control where it is pressed, so the view and the form share one `Held`. (3) The darkening is an SVG `<filter>` in `web/index.html` (`filter: url(#wb-held)`), not a CSS `brightness()`: WebKit applies a CSS filter function to HTML but not to an SVG element (measured in headless WebKit, 2026-12-08; the computed style read `brightness(...)` and the keys did not change), a filter reference works on both. Escape is the page's: `web/dom.js` cancels each captured hold pointer, which the core takes as the up. A pointer that slides off every hold element holds nothing after, even over one again. The screenshot is `2026-12-08-hold68-piano.png`: four keys held from the pointer, drawn darker in the Piano and the form.

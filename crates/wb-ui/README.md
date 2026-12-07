# wb-ui: a view's nodes, from Bench to the page

What a view shows. A view's render returns `Node`s of the kit's `view` package ([VIEWS.md](../../kit/bench/VIEWS.md), `[node.*]`); this crate reads that value, lands it in its frame, lowers it to the strings the browser reads and diffs it against the tree the page holds, so the page gets DOM patches by node id and no tree ever crosses. Zero crates of its own: `bench-check` and `bench-rt` for the values, `wb-abi` for the patches. It builds for `wasm32-unknown-unknown`. Grips, Controls, panels and the render check are later leaves; the three seams they stand on are here: `Gestures` on a node, `listens_of`, and `Options::value_of`.

```rust,ignore
let reader = Reader::new(&checked);
let node = reader.node(&render_result)?;                     // a bench-rt Val of `Node`
let extent = reader.extent(&extent_result).ok();             // the view's `frame <F>` extent, if it has one
let mut view = View::new(host_node_id, schema::VIEW_NODE_BASE, schema::VIEW_NODE_SPAN);
let rendered = view.render(&node, extent.as_ref(), &Options::default())?;
// rendered.patches: what the page applies, in order; rendered.findings: W007 and G008 for the render check
let who = view.holders(event.target);                         // the gestures an event on a node is subject to, nearest first
```

## API

| Item | Does |
|---|---|
| `table::{TAGS, ATTRS, tag, attr, TagSel, Dom, AttrTy}` | the tag and attribute table as data (`[node.tags]`, `[attr.table]`): each attribute's type, its DOM name (`Same`, `Name`, `Css`, `Presence`, `Kit`) and which tags take it. `tests/it/table.rs` compares it with VIEWS.md's two tables and with `Tag` and `Attrs` in `packages/view` |
| `node::{Node, Element, Attrs, Value, Color, Ink, Transform, Gesture, GestureKind, Extent}` | the typed nodes; an attribute left out is absent; a gesture keeps its kind and the value the run made |
| `read::Reader::{node, extent}`, `MAX_DEPTH`, `ReadError` | a render's `Val` read by the checked program's case, field and member names (never by position); an attribute the table lacks is refused, a tree deeper than `MAX_DEPTH` (256) is `TooDeep` |
| `lower::{lower, Lowering, Options, listens_of, color_css}` | typed nodes to `DomNode`s: attributes by DOM name, the CSS ones in one `style` (the written `style` last), colors and enums as CSS and SVG spell them, `checked` also as a property, `key` taken out, and the `schema::event` kinds the node's gestures need (`listens_of` is the one place that says so). `Options::value_of` is where a leaf that knows a bound target's value supplies the `value` property, and `Options::options_of` the `option` elements of a childless `select` (`[gesture.options]`: the kit's, never a node a view writes, so the tag table has no `option`) |
| `land::land(node, extent, opts)` | the frame rule (`[land.*]`): geometry into a nested `svg` whose `viewBox` is the extent (y negated and the geometry flipped inside it when the extent says `y: .up`), each element with an `at` lifted into a pixel layer at its point (percent of the extent) inside a `wb-upright` group, held by one kit-made `g` for each gesture-holding element that was around it. With no extent, or one with no area, nothing lands |
| `findings::{misplaced, duplicate_keys, Finding}` | W007 for an attribute on a tag that does not take it, G008 for two siblings with one key; `land` adds W007 for a root that is no `.svg`, a sized root, a `.text` in the geometry, and an `at` or a Grip in a view with no frame |
| `dom::{DomNode, Kind, Gestures}` | what the page holds, with the gestures kept in the core. `DomNode::markup()` writes it as sorted-attribute markup, which the tests and the golden frames compare |
| `diff::Diff` | the diff: children matched by `key`, else by their place among the keyless; the unmatched old ones removed; the new list walked from its end so the longest run that kept its order stays and every other node is moved (`MOVE`) or made (`CREATE_BEFORE`) before the one after it. A matched node keeps its id; a listener is added, never taken off |
| `view::View::{new, render, show, reset, dom, node, holders}` | a view in the page: its host node, the range of ids it makes (`VIEW_NODE_BASE`, `VIEW_NODE_SPAN`), the tree last shown. A render that could outgrow the range clears the host and starts again from the first id; a tree bigger than the whole range is `TooBig`. `holders(target)` is the nodes whose gestures an event on `target` is subject to |
| `controls::{Control, Kind, Record, Field, Schema, Refusal, Instance}` | the closed list of Control kinds (kit/API.md's Controls table) and `Control::judge`: a record outside its declaration is refused (N012), never clamped. `to`, keyed instances and a pick's rows are host data (`with_to`, `with_instances`, `with_rows`) until the checker declares them. A `value` field's declared literal default (a number, bool, text, member or `vecN` of numbers, read from the checked syntax) is the Control's first value (`[control.record]`); a computed default is not read |
| `controls_read` | a declared kind and a gesture's record read from Bench values; a payload that is no well-typed record (a hand-built `Gesture.send`, Ee8oso) is N012 |
| `control_input::route` | a view's click, `input` or `change` on a bound element to a Control's record and phase |
| `controls_view`, `controls_multi` | the generated controls view as nodes, `value_of`, `options_of`, `route_generated`: a vector (a slider and a number for each component, each edit sending the whole vector), a point list (rows, remove, add up to `max`), a pick (a `select` of the host's rows; no filter box, no carried columns) and a menu choice as a `select`; each gesture carries the value shown so one edit sends the rest. A component runs 0 to 1: the declaration gives none yet. A `radio` or `tabs` look stays radios |
| `controls_hold::Held` | a generated button or trigger is held (`GestureKind::Hold`, made only by the generated view; VIEWS.md has no gesture for it): down at the press, up at the release, cancel or lost capture, by pointer, so a chord keeps its other buttons and a node removed under the pointer still releases. `route` returns a `Vec<Routed>`: a second press by a pointer that still holds one sends the first's release, then the new down |
| `controls::Control::step`, `play::Literal` | a `.number` Control's step as it plays: an `int` value's is a whole number, 1 when left out (VIEWS.md `[control.kinds]`), which the keys' nudge, the generated view's `step` and the literal written all use; `play::Literal` is `wb_base::Literal`, the one type bench-eval's write-back takes |
| `keys::{key_map, key_targets, KeyState}` | kit/page's keyMap: held buttons, nudged numbers, moved choices, flipped toggles, the lock, focus and blur (a key let up that was held is released though a text Control has focus) |
| `devices::{gamepad_records, midi_records}` | kit/page/devices.js as pure functions |
| `play::{Player, Seams, Phase, GESTURE_IDLE_MS}` | a record judged, delivered (equal to the last or not), previewed once a frame and committed as one edit through the host's `Seams`. A device record (`device(name, record, at_ms)`) on a Control with a target previews and opens a gesture; `settle(now_ms)` commits it once 300 ms of device time pass with no message (the host passes the time; the library has no clock); a commit of that Control from a person ends the gesture, so a stale device record never settles over it. Each record of a gesture is logged as it arrives (a preview delivers); the end writes the last one and does not log it again |
| `grip_math::{grip_value, round_number, Kind, Drag, Bounds}` | `[grip.kinds]` and `[grip.clamp]`, a port of kit/page's grips.js and round.js (JS `Math.round` ties); Controls round with it too |
| `grip_target::{read_move, target_bounds}`, `grip_math::Bounds::within` | a `grip(…)` gesture's move; a target's range from the checker's types. A param's range is the run's (`bench_eval::Program::param_range`): `GripHost::bounds` returns it, laid over the types' with `Bounds::within`; the Grip reads no text |
| `events::{PointerEvent, frame_point}` | an event's point in the view's frame, y flipped for `y: .up` |
| `hold::{PointerHold, ExtentHold}` | kit/page/host's view-hold.js: the geometry the pointer went down on, kept until the release |
| `press::Presses`, `release::{Rect, released_off_page}` | kit/view's press.js (one send per gesture) and the release rule of `[gesture.release]`: a drag cancels only off the page (Ben, 2026-12-07), judged against the page's viewport, which the page reports with the release (`Rect`, in the pointer's space); none reported means inside. `GripDesk::pointer` takes it as `viewport` |
| `grips::{GripHost, GripDrag}` | a drag's life: a preview at most once a frame, one edit at the commit, a cancel back through the log, dropped with nothing logged when the record in force changes. A drag that never previewed releases nothing |
| `grip_desk::{GripDesk, grip_at, mark_disabled}` | pointer events to Grips, and the disabled mark (`wb-disabled`, H011). A new press by the pointer that holds a drag takes it over (the old one is cancelled, as view-hold.js); another pointer's press is ignored |
| `drag_schema::{DragSchema, Role, Shape}` | a drag's record type, read by type: the `DragPhase` field, the one plain `vec2` (the point), and optional fields as slots a target's `over` fills by type (a target fits only when exactly one slot has its type) |
| `drag::{DragSpec, OverValue, DragPhase, framed_point, target_under, overs_for}` | kit/view's drag.js rules: the record a drag makes, the targets that fit, the dragged thing skipped and not what is around it, the start point from `from` else `at` |
| `dragger::{Dragger, Pointer, Sent, Scene}` | one drag's life: begins after `DRAG_SLOP`, previews at most once a frame (`flush`), `outside` once, commits at the release, cancels after a preview; returns `Sent` for `Player` to judge. `Pointer::of` reads the event's `under` list |
| `check_drag::{check_drags, DragCheck, DRAG_RECORD_CAP}` | the check of a view's drags with no build: every record at each target, phase and frame corner or center, judged by `Control::judge`; W012, W013, W009, W007 |
| `check_bind::check_binds` | the check of a view's bound range and number inputs (`on: bind(<target>)`): the values from the input's `min` to its last step before `max` (a range with none is 0 to 100; a number input none) must lie in the target's range, `grip_target::target_bounds` narrowed by a param's `in:` (`Program::param_range`), else W009. Two ends are judged, nothing is sent or built; the address's program must be a named `let` for a param's range, and a preview's anonymous Program gives the type's alone |
| `measure::{Measurer, Probe, PANEL_FACE, CACHE_LIMIT}` | text widths from the page: one `Request::Measure` per frame for the strings with no cached width, cached by face and text (at most `CACHE_LIMIT`); `Measurer::monospace()` is the CLI's bound and never asks |
| `panel_read::{BoxReader, PanelOptions, SliderState, Read}` | a Bench `Box` into `wb_panel::Node` (props under kit/panel's names, a `GridRow`'s `on`, `key`, `background` and `line`), its gestures in a side table; a prop a box does not take is G002. A slider's range, step and value come from its bound Control's declaration (`PanelOptions::controls`, for `play(<input>, <value>)`: the value is the one the gesture shows), or for a `bind(<target>)` from `PanelOptions::target_of` (the host reads the target's type range, a param's through `Program::param_range`, and its value); none given, a slider runs 0 to 1. `grips::slider_state(host, address)` is that reader over a `GripHost` (the bounds and literal a Grip press reads), `None` for a target with no range at both ends or none that can be written |
| `panel_draw::{draw_panel, panel_style, Meta}` | kit/view's panel-draw.js: a solved panel as keyed `DomNode`s (its key, else `@column`, else `#place`), one span per text line, the gutter, sticky headers, tabs, a native range input; the CSS for a `.wb-panel` host |
| `panel::{Panel, Outcome, Click}` | render, wait for widths (`Outcome::Waiting`, nothing patched), `settle` after the answer (at most 12 rounds), draw and patch through `View`'s diff; a tab's choice is the page's and not logged; presses as panel-live.js |

## What the page does with it

`web/dom.js` applies the patches and forwards the events a `LISTEN` asked for; `web/abi.js` is generated from [wb-abi](../wb-abi/README.md). The browser facts it keeps (focus, caret, a range input not overwritten while it is dragged) are `web/dom.js`'s, tested over a fake DOM in `web/test/dom-views.test.mjs`, which applies the frames this crate writes (`web/test/fixtures/view-frames.json`, kept current by `tests/it/golden.rs`).

## Tests

`cargo test -p wb-ui` (one test binary, `tests/it/main.rs`: add a file there with `mod <name>;`). Views are Bench over the kit's `view` package, run by bench-eval (`tests/common/`).

| File | Holds |
|---|---|
| `tests/it/table.rs` | the table against VIEWS.md and `packages/view` |
| `tests/it/read.rs`, `tests/it/lower.rs` | reading values, and the strings they lower to, with the events each gesture needs |
| `tests/it/land.rs` | the frame rule: kit/view/land.js's cases in the new design, y up, holders, what cannot land |
| `tests/it/diff.rs` | the diff against a page that applies patches as `web/dom.js` does (`tests/common/page.rs`), minimal patches, keyed moves, id ranges, and 400 rounds of random trees, each shown and edited three times |
| `tests/it/view.rs` | Bench views end to end: a recursive tree and a framed cross-section, two states each |
| `tests/it/golden.rs` | the committed frames are the diff's output (`cargo run -p wb-ui --example gen_view_frames > web/test/fixtures/view-frames.json`) |
| `tests/it/controls_int.rs` | an integer `.number` Control (a voice count, a step count): range, keys by the whole step, MIDI and gamepad rounding, the literal, the generated view's step-1 input |
| `tests/it/controls.rs` | kit/page's controls and devices cases as goldens over a Bench synth fixture; commits, previews, N012 refusals and unwritable targets through a wb-run host |
| `tests/it/grips/*`, `tests/golden/grips.json` | the Grip math against kit/page's cases (`node scripts/parity/parity.js grips`), events, the hold, press and release, and drags over a wb-run fixture (`rig.rs`, the host adapter the live page will lift) |
| `tests/it/panel.rs`, `tests/it/measure.rs` | a survey-tally panel (a scrolling table, tabs, a slider, a meter) drawn at the solver's place with browser widths and patched by key; the measure request, cache and stale answers |
| `tests/it/drag/*` | the drag rules, a drag's life and the check, over a card-board and a note-roll fixture |

## Traps

- **A drag finds no target** → a pointer event's `under` is the node ids under the pointer, top first, set by `web/dom.js`'s `underPointer` for down, move and up only; a test event must fill it. (confirmed 2026-12-06)
- **A panel draws nothing** → it waits for widths: hand the page's answer to `Measurer::answer`, then call `Panel::settle`; the CLI uses `Measurer::monospace()`. (confirmed 2026-12-06)
- **`web/test/fixtures/view-frames.json` is stale (`tests/it/golden.rs` fails)** → regenerate it with the example's command above; the file changes whenever the diff, the lowering, the ABI `VERSION` or the fixture views do. (confirmed 2026-12-06)
- **A test that builds a 200-deep tree overflows the stack in a debug build** → run it on a thread of 64 MiB (`tests/it/view.rs` does); the recursion over reading, lowering and diffing is the reason for `MAX_DEPTH`, which is not yet measured against a browser's wasm call stack. (confirmed 2026-12-06)

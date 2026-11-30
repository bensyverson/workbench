# Draft: a checked drag in a render view

> **Ruled (Ben, 2026-11-30): "a `record` kind feels like the right compromise".** The draft as first written could not be built (a drag's record fit no Control kind). The current draft is "Revised draft" at the end; the sections before "What the legs found" are the first round's record.

*2026-11-30, session 27, leaf `kzjN2Q`. A draft for blind legs: nothing here is built. The ruling it serves (Ben, 2026-11-29): a render view gets a checked drag gesture that sends a Control's value while a person drags, for what only the run holds. Why: [the piano roll legs](2026-11-29-piano-roll-leg-findings.md). Every choice below is the integrator's and open to the legs.*

## The shape

```html
<g wb-drag="<input>" wb-value='{"<field>": <value>}' wb-point="<field>">…</g>
<rect wb-over='{"<field>": <value>}' …/>
```

| Attribute | On | Means |
|---|---|---|
| `wb-drag="<input>"` | any element that is no native input | a drag from it sends the Control `<input>` a record |
| `wb-value='<JSON>'` | the same element | the record's fields that the drag does not fill (which note, which card) |
| `wb-point="<field>"` | the same element, in a view with a frame | the record's field that takes the pointer's frame point, `[x, y]`, held inside the frame |
| `wb-over='<JSON>'` | any element | what the record gains while the pointer is over it (which cell, which column) |
| `wb-phase="<field>"` | the element with `wb-drag` | the record's field that takes `"preview"`, `"commit"` or `"cancel"`; asks for sends during the drag |

The record sent is `wb-value`, then the `wb-over` fields of the topmost element under the pointer that has any, then the point. The element being dragged and what is inside it are not looked under: an element drawn under the pointer does not hide its own targets.

## When it sends

- **A drag begins after the pointer moves 3 px.** A press and release in place is a click, so a click gesture on a child or an ancestor of the handle still works (click a note to remove it, drag it to move it).
- **Without `wb-phase`: one record, at the release.** Escape, a cancelled pointer or a release over no target (when the drag needs one) sends nothing.
- **With `wb-phase`: a `preview` at each change** of the record (at most one a frame), a `commit` at the release, and a `cancel` on Escape, a cancelled pointer or a release over no target, carrying the last record sent. Every one reaches the Event input and is logged, so the Program decides what a preview shows and what a cancel puts back. The kit restores nothing: what a drag changed lives in the run's state, and only the Program knows what was there.
- The pointer is captured by the view, never by the handle, as a Grip's drag is, so snapshots may replace the handle.

A drag **needs a target** when it has no `wb-point` and its `wb-value` alone does not fill the record.

## The three cases it must serve

| Case | Handle | Where from |
|---|---|---|
| Move a note on a piano roll | the note, `wb-value` its id | `wb-over` on each cell: pitch and beat |
| Move a card on a board (not a game) | the card, `wb-value` its id | `wb-over` on each column and each card: column and position |
| Move a unit on a map | the unit, `wb-value` its id | `wb-point`: the frame point |

## What the check does

- A name that is no declared Control or a field the Control's record lacks is W005; attributes that cannot be read (`wb-over` that is no object, `wb-point` with no frame, `wb-drag` on a native input, `wb-phase` with no `wb-drag`) are W007.
- W009: the host's own judge is asked about each handle's record with each distinct `wb-over` value, and, for `wb-point`, at the frame's corners and center, in every phase it can send. Above 2,000 records for one view the check judges a sample and says how many it did not.
- A drag that needs a target in markup with no `wb-over` that completes its record is a new finding: it can never send.

The check cannot see layout, so it cannot tell that a target can be reached with the pointer.

## What the fuzzer does

A drag event picks a handle, then a target or a point, and ends in a commit or a cancel; with `wb-phase` it sends previews on the way.

## Left out

Dragging between two views; scrolling while dragging near an edge; touch gestures with two fingers; a modifier key (a Grip's Alt); how far the pointer moved (a view can send where it is, not how far it went); keyboard dragging.

## Open for the legs

1. Is one send at release enough, or do they reach for `wb-phase` and handle `cancel` correctly?
2. Do they find `wb-over` or ask for coordinates in an unframed view?
3. Is click-and-drag on one thing expressible as written?
4. `perFrame` and record caps: does a preview a frame run into them?

## What the legs found

Three paper legs on the draft above (`## The shape` through `## What the fuzzer does`), each with START.md, API.md, kit/view/README.md and kit/define/README.md, writing a `render` view by hand; nothing ran their markup. Sonnet: a reading-list board (not a game), difficulty 3. Haiku: a piano roll, 4. Haiku: a stake map, 3. Each report came back as text.

**The premise fails (all three).** A Control's kind fixes its record (`number` and `vector` have one `value`; no kind holds an id, a target and a phase), so `wb-value` plus `wb-over` plus `wb-phase` makes a record no Control takes. The board leg wrote `kind: "???"`, the roll leg could not express move or resize, and the map leg declared a bare Event input.

| Also found | Legs | Proposed |
|---|---|---|
| A target's fields overwrite the source's of the same name | roll, board | a field in both is a check finding |
| Whether a click follows a drag or an Escape | board | no click follows a drag that began |
| Nested `wb-over`: do ancestors' fields merge | board | the nearest element with `wb-over` under the pointer, alone |
| After a preview reorders items, which element is skipped | board, roll | every element whose `wb-drag` and `wb-value` equal the dragged one's, and what they hold |
| The point is the pointer's, so a stake jumps to it | map | with `wb-at` on the handle, the point is that `wb-at` moved by the pointer's travel, as a Grip's value is |
| A drag the kit drops (rebuild, scrub) leaves the preview in the state | board | `cancel` always follows a sent `preview` |
| Is a `commit` or `cancel` ever folded by `perFrame` | board | never |
| Cancel before any preview | board | nothing is sent |
| A release outside every target when `wb-point` fills the record | map | it commits; a Program that wants zones checks the point |
| W009 grows as handles times targets | board | 25 cards already pass 2,000; sample, and say so |

## The shape recommended, and ruled

A Control kind whose record **is** the Event input's own record (say `record`): judged by the input's seam, the fields named by the wire's type, no generated widget in the `controls` view. `wb-drag`, `wb-click` and custom elements could all send it. Passed over: a fixed `drag` kind (`{ id, to, phase }`), which fits none of the three cases whole; letting `wb-drag` name an Event input with no Control, which drops the one rule that what a person does enters by a declared Control. The cost: a closed list of kinds is what lets the page draw a control for every Control and bind keys to it, and a `record` Control has neither. That is a change to what a Control is, so it is Ben's call before this is built.

## Revised draft

Nothing here is built. Two additions: a Control kind, `record`, and a drag gesture in a render view's markup.

### The `record` Control kind

```js
controls: { <input>: { kind: "record", label: "<label>" } }
```

The Control's record is the Event input's own record, as your Dialect declares the input. It takes no other keys but `label`, `note`, `perFrame` and `latency`: no `value`, no `keys`, `gamepad`, `midi`, `each` or `to`. It needs an input of its name, and the workbench wires `page.out.<input>` to it as for any Control. The `controls` view draws nothing for it: only your view sends it, by a click's `wb-value`, a drag, or a custom element's event. The kit refuses a record with an unknown field, a missing field that has no default, or a value of the wrong type (`N012`). A number has no declared range, so your step checks it. Its records are carried in order and never folded together or dropped.

### The drag

```html
<g wb-drag="<input>" wb-value='{"<field>": <value>}' wb-point="<field>" wb-phase="<field>">…</g>
<rect wb-over='{"<field>": <value>}' …/>
```

| Attribute | On | Means |
|---|---|---|
| `wb-drag="<input>"` | any element that is no native input | a drag from it sends the `record` Control `<input>` |
| `wb-value='<JSON>'` | the same element | the fields the drag does not fill (which note, which card) |
| `wb-point="<field>"` | the same element, in a view with a frame | the field (a point) that takes a frame point, held inside the frame. With `wb-at` on the same element, that point moved as far as the pointer has traveled, so the thing does not jump to the pointer; without it, the pointer's own point |
| `wb-over='<JSON>'` | any element | the fields the record gains while the pointer is over it (which cell, which column) |
| `wb-phase="<field>"` | the element with `wb-drag` | the field that takes `"preview"`, `"commit"` or `"cancel"`; asks for sends during the drag |

- **The record** is `wb-value`, the target's `wb-over` and the point, together. A field named by two of them is a mistake the check reports, so give the source and the target different names (`from`, `to`).
- **The target** is the nearest element with `wb-over` at or around the topmost element under the pointer, alone: an outer element's `wb-over` is not merged in. Elements with the same `wb-drag` and `wb-value` as the one dragged, and what they hold, are not looked under, so a preview that moves the dragged thing under the pointer does not hide its targets.
- **A drag needs a target** when `wb-value` and the point do not fill the record. Over no target, a drag that needs one sends nothing and releasing it cancels. A drag that does not need one commits wherever it is released.
- **A drag begins after the pointer moves 3 px.** A press and release in place is a click. No click follows a drag that began, however it ended.
- **Without `wb-phase`:** one record, at the release. Escape or a cancelled pointer sends nothing.
- **With `wb-phase`:** a `preview` at each change of the record (at most one a frame), `commit` at the release, `cancel` on Escape, a cancelled pointer, a release that cancels, or the kit dropping the drag (an edit, a scrub). A `cancel` follows every drag that sent a `preview` and did not commit, and carries the last record sent; before any preview nothing is sent. The kit restores nothing: your step keeps what it needs to put back.
- The view captures the pointer, so a snapshot may replace the handle.

### The check

An unknown Control, or one that is not a `record` kind, is W005. Attributes that cannot be read (`wb-over` that is no object, `wb-point` with no frame, `wb-drag` on a native input, `wb-phase` with no `wb-drag`, a field named twice) are W007. The kit's own judge is asked about every record the markup can send, by handle and target, and for a point at the frame's corners and center (W009); above 2,000 records it judges a sample and says how many it left. It cannot see layout, so it cannot tell that a target can be reached.

### Left out

Dragging between two views, scrolling while dragging near an edge, two-finger gestures, modifier keys, keyboard dragging, which half of a target the pointer is over.

## What the second legs found, and the amendments

Three more paper legs on the revised draft (board: Sonnet, difficulty 3; piano roll: Haiku, 4; stake map: Haiku, 3). With the `record` kind all three declared their drag's record and wrote it. Nothing ran their markup. These amendments are the integrator's calls and are **not yet dogfooded**; the build follows them, and legs run again on the built gesture.

| Found | Legs | Amendment |
|---|---|---|
| Over no target nothing is sent, so a landing mark stays and a followed thing stops, while a release would cancel | board, map | With `wb-phase`, leaving every target sends one fourth phase, `"outside"`, carrying the last record sent; returning sends `preview` again |
| What the target search looks at | map, board | It looks down through what is painted under the pointer, skipping the dragged thing: the first element with `wb-over` at or around each, in paint order. A card that must be a target of its own needs `wb-over` on a wrapper |
| When `wb-at` is read | map | At the press, and kept for the drag |
| A click and a drag on one element | board, roll | One element may have `wb-control` and `wb-drag`: a press and release in place sends the click's record, a drag the drag's. Both read the element's `wb-value`, so where they need different records, put the click on a child |
| The phase and target fields' types | roll, map | The input declares them: the phase field an enum of the four words; a click on the same input leaves it to its default. The check reports a missing field or default |
| `wb-at` was read as a pixel position | roll | Say in the docs, where `wb-point` is, that `wb-at` is a frame point, with the note-start case worked |
| A preview that moves layout can oscillate | board | Docs: mark the landing place without moving targets |
| Text selection and touch scrolling during a drag | board | The shell prevents selection and sets `touch-action` on drag handles |
| `perFrame` for a `record` Control | board | No cap that drops: previews are at most one a frame, and records are carried in order |

> **Added 2026-11-30, session 28 (the integrator's call, after blind agents built with the gesture):** `wb-from="<x> <y>"`, with `wb-point` on a `wb-drag` element, is the start point that moves with the pointer's travel and wins over `wb-at`. Why: `wb-at` also draws its element in pixels, so a shape drawn in frame units (a desk in meters, a note on a roll) could not be its own handle without jumping to the pointer. Also corrected: "a `cancel` follows every drag that sent a `preview` and did not commit" holds for a drag still held; a scrub into the middle of a finished drag leaves its preview with neither.

# kit/view: a view as a pure render function

*A prototype (2026-11-29, leaf `X7ckxu`; [the view contract draft](../../project/2026-11-29-view-contract-draft.md), "The next iteration"). The custom element of [kit/API.md](../API.md#views-a-packages-web-views) stays as it was: this is a layer on the same protocol, not a second mechanism.*

A view's module exports `render(snapshot)`, a pure function that returns markup (SVG or HTML) as a string. The kit's one shell element, `<wb-view>`, does the rest: it calls `render` whenever the host sets a snapshot, updates the page in place, applies the frame rule, and turns the gestures the markup declares into the four view events. Because `render` is a function from data to text, a program can run it: [the render check](#the-render-check) calls it on the snapshots of a real run in Node, and [the fuzzer](../page/host/README.md#the-generated-fuzzer) calls it after every generated interaction.

```js
// in the package's UI
views: { <view>: { render: "./<file>.js", label: "<label>", frame: "<frame>", reads: { … } } }

// <file>.js, listed in the manifest's "modules"
export function render(snapshot) {
  return `<svg> … </svg>`;
}
```

## The paper

**A render view is on light paper in both of the host's themes** ([`paper.js`](paper.js), part of the shell's own style): a white background, dark ink (`#1a1a1a`) for text that names no color, and `color-scheme: light`, so a `<select>`, a range input or a button is drawn light too. A view's author writes for a light page and cannot ask which theme is showing; there is no option to turn the paper off. Do not write a view that reads `prefers-color-scheme`: the paper does not change with it.

- **A view with its own ground** paints it and its own ink, everywhere: text that names no color is dark, so on a dark ground give it a light one. A drawing whose box is not its own shape (an `<svg>` with a `viewBox` in a cell of another shape) shows paper around it: put the ground's color on the root too (`<svg style="background:<color>">`).
- The rule has no specificity (`:where(wb-view)`), so a host's or the view's own style wins. The [workbench page](../page/host/README.md#views) makes a stack with a render view in it one sheet, whose upper layers are clear, so the layers under them show.
- A [panel](#the-panel-on-the-page), a generated view and a custom element are not on this paper: the first two follow the theme, and a custom element is the author's to color for both.

## The markup

**Well formed, XML style** ([`markup.js`](markup.js): `parseMarkup(text)` gives `{ ok: true, nodes }` or `{ ok: false, message, line, column }`). Every tag is closed (`<input …/>`, `<br/>`), every attribute has a quoted value (`disabled="disabled"`), and `<` and `&` in text and in attribute values are written `&lt;` and `&amp;`. The references are `&amp; &lt; &gt; &quot; &apos;` and numbers (`&#160;`). Comments are skipped; a DOCTYPE, a processing instruction and CDATA are refused. This is narrower than what a browser's HTML parser forgives, on purpose: a small parser of the kit's own can then read a view in Node, and the shell builds the page from the same tree, so the check and the page never read one markup two ways. The shell makes elements itself (SVG from an `<svg>` down, HTML again inside a `<foreignObject>`), so markup needs no `xmlns`, and it makes each by its name as written: write HTML's names in lower case (`<input>`, never `<INPUT>`, W007).

**Text from the state must be escaped**, by the author: `render` returns a string, and a title a person typed may hold `<`. One line does it:

```js
const esc = (text) => String(text).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/"/g, "&quot;").replace(/'/g, "&#39;");
```

The fuzzer sends text Controls `<`, `&` and quotes, so a `render` that forgets is found (W003). The apostrophe is escaped too, because `wb-value` is written in single quotes: a key with one in it would end the attribute. **Text that is not escaped is markup**: the shell makes the elements and the attributes it says, `<script>` and `onclick` among them, and they run. Only text Controls are fuzzed with such text; a string from the Program or from a data file is not.

**A native control's `value` attribute is its value** (`checked="checked"` for a checkbox or a radio; `value` on a `<select>` and a `<textarea>` too, which HTML does not have). Write the snapshot's value there on every render; the shell sets the control's live value to follow it, except in the control a person is in.

## The gesture attributes

Declared in the markup; [`gestures.js`](gestures.js) reads them (`gesturesOf(nodes)`), for the check and for the shell alike.

| Attribute | On | Means |
|---|---|---|
| `wb-grip="<grip>"` | any element | this element is the handle of the Grip: a drag from it sends `wb-grip` |
| `wb-index="<n>"` | with `wb-grip` | which item of an `each` Grip (the snapshot's `grips[i].index`; 0 if left out) |
| `wb-control="<input>"` | a native input | the input is **bound** to a field of the Control's record |
| | any other element | a **click** sends the Control the record in `wb-value` |
| `wb-param="<param>"` | a native input / any other | bound to the param / a click sets it to `wb-value` |
| `wb-edit="arg.<address>"` or `"param.<name>"` | a native input / any other | bound to the argument / a click writes `wb-value` |
| `wb-field="<field>"` | a bound input, with `wb-control` | the record's field the input fills (`value` if left out) |
| `wb-value='<JSON>'` | a click element | what the click sends: a record for a Control, a value otherwise |
| | a bound input, with `wb-control` | the record's other fields (a keyed Control's `key`) |
| `wb-at="<x> <y>"` | an element of a framed view | the frame point it lands at ([below](#the-frame-rule-done-by-the-shell)) |
| `wb-drag="<input>"` | any element that is no native input | a drag from it sends the `record` Control ([below](#the-drag)) |
| `wb-point="<field>"`, `wb-phase="<field>"` | with `wb-drag` | the field that takes the frame point; the field that takes the phase |
| `wb-over='<JSON>'` | any element | what a drag's record gains while the pointer is over it |
| `wb-from="<x> <y>"` | with `wb-drag` and `wb-point` | the frame point that moves with the pointer's travel; the element stays as drawn |

- **A native input** is `<input>`, `<select>` or `<textarea>`. A bound one sends a `preview` on each `input` event and a `commit` on `change`. Its value is a number from `type="range"` and `type="number"`, a bool from `type="checkbox"`, a string from everything else.
- **The host refuses, it does not clamp** (N012): a number outside a Control's `min..max`, a text over its `max`. So a bound input carries its target's own range: `min` and `max` on a range or number input (a keyed Control's instance's own, when it has one), `maxlength` on a text input or a textarea (W009 otherwise). The shell holds a number to the input's `min` and `max` before it sends, since a person can type past them in a number input. A param is held the same way (N008): an input bound to one carries the `min` and `max` the Program declares for it, which the snapshot gives as `ranges.<param>`.
- **What a gesture can send must be what the host takes** (W009), since nothing else reads it: the fuzzer's events are made from the declarations, not from the markup. The check sends nothing itself: it lists every event the markup can send and asks the host's own judge about each ([below](#w009-the-hosts-own-judge)). So bind a number to a range or number input, a bool to a checkbox, a choice to a `<select>` or radios whose values are its options, a text to a text input or a textarea with `maxlength`. An input that fills one field of a record with several gives the others in `wb-value` (a keyed Control's `key`).
- **A gesture attribute's name is read in any letter case** ([`gestures.js`](gestures.js), `pageAttrs`): a browser lower-cases an HTML attribute's name as it is set, so `WB-CONTROL` on a button sends. The check reads it so, the patch writes it in lower case on an SVG element too (where a browser would keep it as written), and the shell finds it. An attribute written twice in two cases (`wb-value` and `WB-VALUE`; on a native input, `min` and `MIN`) is refused (W007): the page keeps one of the two, and which is the browser's to say. Write them in lower case.
- **A Grip's handle** is any element. The shell captures the pointer on itself, never on the handle, so the drag survives the snapshots its own previews cause; it converts the pointer to the view's frame, sends `preview` at the pointer's down and for each move, `commit` at the release, and `cancel` on a [release outside the view](#a-release-outside-the-view), Escape, a cancelled pointer or lost capture. A disabled Grip's handle does nothing.
- **An element takes one** of `wb-grip`, `wb-control`, `wb-param`, `wb-edit`. `wb-drag` may join `wb-control` and no other.
- **A click is held to its press** ([`press.js`](press.js)). It sends what the sending element at the press said then, and only when the click is for that element: the browser clicks the element around two when a press moves from one to the other, and an update in place may give the pressed element another item while the button is down. A click with no press (`detail` 0: a key's, `el.click()`) sends what the element says now. An element the update replaces under the button (another tag, the text node pressed) may get no click from the browser at all.
- **One thing a person does sends once, and the sender nearest the click wins** ([`press.js`](press.js)). A sender inside a label acts alone: the click's default is prevented, so the label's control is neither clicked nor toggled. Otherwise a click on a label's words is clicked again by the browser on the label's control. Where an element at or around the words sends, the second click sends nothing. The words of a bound checkbox's or radio's label stand for that input: only its own `change` sends. The words of a label whose control sends (a `<label for>` beside a button) send what that control sends, not what is around them, unless the label itself sends. A click on the input itself, and a key's, send as they would with no label.

## The drag

[`drag.js`](drag.js) (no DOM; [the draft and its amendments](../../project/2026-11-30-view-drag-draft.md)) holds the rules [kit/API.md](../API.md#views-a-packages-web-views) states for an author: the record, the target, the point, when a drag needs a target, and what it sends when (`createDragger`). The shell, the check and the fuzzer read them from there.

- **A record Control only.** `wb-drag` names a Control of kind `record`, whose record is its Event input's own. The host gives the element each one's fields and which have no default (`el.records`, from `session.controlRecords`): a drag needs them to know its targets and whether it can send.
- **A target fits a drag** when every field its `wb-over` names is a field of the drag's record, so two kinds of drag in one view (cards, and the columns themselves) keep their own targets. A target that does not fit is looked past.
- **The dragged thing is skipped, not what is around it.** The search starts from what is painted under the pointer (`elementsFromPoint`). In WebKit that lists the HTML boxes around a hit and no SVG `<g>` around it (probed 2026-11-30), so a `<g wb-over>` is found only where something in it that is not dragged is painted. `oversFor` is the same rule with no layout, which the fuzzer reads.
- **The start point** is `wb-from`, else `wb-at`, else the pointer. `wb-from` draws nothing; the check and the fuzzer send the points they would send without either.
- **A drag needs a target** when a field it does not fill has no default, or, with no `wb-point`, a fitting `wb-over` in the view gives it.
- **The handle is read at the press** (`wb-value`, `wb-at`, the fields), and the pointer is heard on the document, so a snapshot that replaces or rewrites the handle changes nothing. The same pointer pressing again means its release never reached the page, so the held drag is cancelled. The view captures the pointer only once the drag begins (3 px): captured at the press, the browser would give the view the click that belongs to the handle.
- **The events** are `wb-control` with the record, phase `"preview"` for a preview and an `outside` and `"commit"` for a commit and a cancel. Each one is logged, previews included, so a replay reaches the same state. A record Control is a page input like any other: a paused run applies it when it next runs (the page's status line says one waits).
- **The kit drops a drag** on a scrub, a seek or a new text: the session counts them (`session.drops`), and the stage calls each view's `drop()`, which sends the `cancel` where the run then stands. A rebuild by other means (a param) drops nothing. Only a held drag gets a `cancel`: a scrub into the middle of a finished one leaves its preview in the state.

## A release outside the view

> **Correction 2026-12-07 (Ben's ruling, delivery decisions: a drag cancels when released off the page, not off the view):** this describes the JS kit, which retires and whose behavior is not changed. The Rust page cancels a drag only for a release outside the page's viewport (the document's visible area, the artifact's frame when embedded); a release anywhere in it commits, and nothing below (the view's box, the marked area, the click's 3 px) applies there. See kit/bench/VIEWS.md `[gesture.release]`.

[`release.js`](release.js) cancels a drag let go outside its view, for every kind: `wb-drag`, a Grip, and the range input of a render view or a panel. It exists because Safari delivers no keys while a mouse button is held (a real mouse, 2026-11-30), so Escape, which cancels a `wb-drag` and a Grip where keys arrive, cannot be the only way out. Only the release counts: previews go on while the pointer is out. A custom element's drag is its own, and the host side panel's inputs are not views.

- **Outside** (`releasedOutside`) is outside both of these, each less what scrolling or clipping elements around it and the window cut off. The view element's box as drawn (a view with no frame also holds what it draws outside that box, overflow, floats and positioned content, taken as one box around it all). And the box of the nearest element around it that the host marked with `AREA_ATTR` (`data-wb-area`, [tag.js](tag.js)): a person sees a stacked layer's view as the whole stack, and a view with no frame as its whole cell (ruled 2026-12-01, issue `vIWE0W`). [kit/page/host](../page/host/README.md#views) marks a stack's box, and the slot of every view that is not stacked (a framed one's slot is its element's own box, so nothing changes for it). While it [holds a view's re-fit back](../page/host/README.md#views) under a pointer, it marks the box the view is fitted in instead. A host that marks nothing gets the element's box alone. Geometry, not a hit test: a stacked view lets hits through.
- **A click is unaffected**: a release within 3 px of the press is never outside, so a handle that overhangs its view still clicks.
- **A slider** has no cancel to send (a bound input's events are `preview` and `commit`), and the kit handles no Escape for one. So the element puts back the value the input had before the press, sends it as a `preview`, and drops the `change` the browser says after `pointerup`. A Program hears the old value as one more preview. A new primary press of the holding pointer's type, anywhere, forgets a slider still held, whose release never reached the page, so a later release writes nothing. Another pointer (a mouse or pen beside a finger) leaves it held, whatever it presses, releases or cancels.

## The frame rule, done by the shell

The rule ([kit/API.md](../API.md#views-a-packages-web-views)): a frame fixes where a point lands and nothing else; text, stroke widths and handle sizes are CSS pixels. An author of a custom element does that by hand. A render view's author writes:

```html
<svg>                                                  <!-- one root, no viewBox, no size -->
  <<shape> … stroke-width="<pixels>"/>                 <!-- geometry: coordinates in frame units -->
  <text wb-at="<x> <y>" dx="<pixels>" dy="<pixels>" font-size="<pixels>">…</text>
  <circle wb-grip="<grip>" wb-index="<n>" wb-at="<x> <y>" r="<pixels>"/>
</svg>
```

- **Geometry** is every element without `wb-at`: its coordinates are frame units, stretched to the view's box. Its strokes stay in pixels (the shell's style sets `vector-effect: non-scaling-stroke`). A `<circle>`'s `r` there is in frame units, so it is round only where the box has the frame's shape (it does, outside a stack whose edge is not uniform).
- **An element with `wb-at`** is lifted out of the geometry and drawn with its origin at that frame point, in pixels: write it around `0,0` (`dx`, `dy`, `r`, `x`, `y` are pixels). Labels and handles go here. A `<text>` without `wb-at` is refused (W007): it would be sized in frame units. Lifted, it is still part of what held it: every gesture attribute of the elements around it is around it again, so a label inside a handle is pressed, clicked, dragged and skipped with the handle, and one inside a `wb-over` is that target. Nothing else of those elements follows it (a class, a `transform`, an `opacity`).
- **A stack that mirrors the view** (a frame edge with a negative scale) mirrors the geometry, as it should, and everything with `wb-at` is flipped back, so text reads left to right. The host says which axes are mirrored with two CSS custom properties on the stacked layer, `--wb-flip-x` and `--wb-flip-y` (-1 or 1); a custom element may use them too.
- **The host sizes the view** ([kit/page/host](../page/host/README.md#views)): nothing here measures, and the author sets no size. A view with no frame is the page's as written: HTML or SVG, laid out by its own CSS in its cell, and `wb-at` there is refused (W007).

[`land.js`](land.js)'s `land(nodes, extent)` is the transform, a pure function of the tree: the geometry goes into a nested `<svg wb-layer="frame">` whose `viewBox` is the extent, and each marked element into an `<svg wb-layer="at">` at its point in percent.

## The update in place

Setting markup again on every snapshot would destroy focus, a caret, typed text and a handle mid-drag. [`patch.js`](patch.js)'s `patch(parent, nodes, { doc, keep })` walks the page's nodes and the new tree together, by position: attributes and text are patched, a node is replaced only where its tag differs, a longer list gains nodes at its end and a shorter one loses them there. It is 73 lines (`wc -l kit/view/patch.js`) and has no keys.

- **The control a person is in keeps its value**: the focused control, and a control between its first `input` event and its `change` (a range input being dragged is not focused in Safari), or their letting go of it with no `change` (the pointer released, the focus gone: a range dragged out and back to where it began fires none). Its other attributes are still patched. Once the person leaves it, the snapshot's value is put back, even when no new snapshot follows.
- **Measured in WebKit** (2026-11-29, `examples/render`, the run going, so a snapshot and a patch every frame): typing eleven characters kept focus on every frame, the input was never replaced or overwritten, and a caret set to 2 was still at 2 twenty frames later; a range input moved through 40 values was never overwritten and ended at the value it was left at; a handle dragged through 40 previews was the same node throughout, and the commit wrote the point the pointer ended at.

### What the patch does not do

- **No keys, so no moves.** Removing an item from the middle of a list patches every later item to its neighbor's content: correct, and only work, with one exception: if a person is typing in an input of a later item, that input now belongs to another item and still shows their text. A view whose list changes under an input a person is in wants keys; none has needed them yet. If one does, the answer may be to make that view a custom element rather than to grow this.
- **No view-local state.** Hover, zoom, a selected tab, a scroll position set by the view: `render` is a function of the snapshot, so it cannot keep or choose one. What matters is a Control or a param; the rest is CSS (`:hover`), or a custom element. A scroll position the person set is not lost by an update: the patch keeps the elements, so the view's cell (which scrolls what is taller or wider than it, [kit/API.md](../API.md#views-a-packages-web-views)) and any scrolling element of the markup stay where they were, while that element and those around it keep their tags and places.
- **No Canvas or WebGL.** Markup only. That is what the custom element is for.

## The render check

[`check.js`](check.js): `checkRender({ view, render, snapshots, declared, said? })` returns diagnostics, each `{ code, severity, message, fix }` naming the view; `declaredOf(ui, record, judge)` reads what a gesture attribute may name from a part's UI and record, and carries the host's judge of what a gesture sends (`judge(type, detail)`: the refusals, empty when the host would take the event). **The check throws without a judge**: a gesture nobody judged must not read as one that passed. `said` is a set a caller keeps across calls, so a problem on every snapshot is said once when each snapshot is checked on its own. [kit/page/host](../page/host/README.md#the-render-check-at-load) runs it when a workbench loads, and the fuzzer after every interaction. The codes are `VIEW_CODES` in [`codes.js`](codes.js):

| Code | When |
|---|---|
| W001 | `render` threw for a snapshot |
| W002 | `render` returned something that is not a string |
| W003 | the markup is not well formed (with the line and column) |
| W004 | an enabled Grip in the snapshot has no handle in the markup |
| W005 | a gesture attribute names a Grip, a Control, a field of a Control's record or a param the part does not declare |
| W006 | `render` is not pure: the same snapshot gave different markup twice |
| W007 | a gesture attribute that cannot be read (or one written twice in two letter cases), framed markup that cannot land (no single `<svg>` root, a `viewBox`, a `<text>` without `wb-at`, a `wb-at` in a view with no frame), or an HTML element named in upper case |
| W008 | the view's module has no `render` export that is a function |
| W009 | a gesture can send a Control, a param or an argument what the host refuses, by the host's own judge: a click's `wb-value`; any value a bound input can hold (with the record's other fields from `wb-value`) |
| W010 | a bound native input whose values cannot be listed, so it cannot be judged: a type no person changes (`hidden`, `submit`, `reset`, `button`, `image`), or `type="file"`, whose value is the browser's. A host also lists under it a check that threw (kit/page/host's load check), so a view nobody could check does not read as one that passed |
| W012 | a drag needs a target and no `wb-over` in the markup completes its record, so it can never send (the message names the fields with no default) |
| W013 | a warning: a view's drags can send more than 2,000 records, so the check judged a sample spread over them and says how many it left |

**A drag** ([`check-drag.js`](check-drag.js)): `wb-drag` naming no `record` Control, a field its record lacks, a `wb-over` field no `record` Control has, and a `wb-over` whose fields no one `record` Control has together are W005; `wb-point` with no frame, `wb-from` with no `wb-point`, a field named twice and attributes that cannot be read are W007. Every record each handle can send (each fitting target; each phase it can reach; a point at the frame's corners and center) is asked of the host's judge, one W009 for each input and code. It sees no layout, so a target no pointer can reach passes.

### W009: the host's own judge

W009 is no rule of the check's. An earlier form read the declarations and decided for itself what the host would refuse; an independent review found it passing seven classes of markup the host refuses on every event (issue `wBZMvp`). Now, for every event a piece of markup can send, the check builds that event as the shell builds it and asks the judge the host asks at event time:

- **A click** sends its `wb-value` once, as a commit (`sendDetail`).
- **A bound input** sends a preview and a commit of each value a person can leave it at. [`input-states.js`](input-states.js)'s `inputStates(node)` lists the states, reading the element as a browser does: each option of a `<select>` a person can choose (its `value`, else its text; never a disabled one; with `multiple` also `""`, its value with nothing chosen), a radio's `value` (`"on"` with none), both of a checkbox, each step of a range from its `min` (0 with none) to its `max` (100) by its `step` (1), a number input's ends (the largest numbers there are where it has no `min` or `max`), 0 and one number that is not whole, a text as long as `maxlength` lets it be (empty, negative or not a number is no limit, and the text is then longer than any Control takes), a date's, time's or color's own format. The shell's `inputValue` and `clampInput` turn each state into what is sent, and `bindDetail` into the event: the check decides no value. A range with more than 512 steps is judged at its ends and its first step. A disabled input sends nothing.
- **A refusal's own `fix`** (why a target cannot be written) is the diagnostic's fix, in place of the check's.
- **The judge** is `declared.judge`, which a host gives: kit/page/host's `session.viewJudge` ([its README](../page/host/README.md#the-render-check-at-load)), which runs the checks `session.viewEvent` runs, in their order, and logs, plays and commits nothing. One element is one diagnostic: the first value refused, with the host's code and message, and how many more of its values are refused.

So a keyed Control is judged by the instance its `key` names (that instance's range, and a key some instance has), a part-local Control by its seam and its range, a Control the workbench file took from the part (by the composed record's `viewControls`) is not judged, since the host drops it, and `wb-edit="arg.<address>"` by whether that argument is there and the value builds.

**What W009 cannot say.** A value built from the state is judged in the states the run reaches: `wb-value` computed from `snapshot.T` passes until the run is that old (the load check sees four frames, the fuzzer the states its seed reaches). A Control with `to` whose value is inside its own range and does not build is the page's H012, not a refusal of the event. The states of an input are a model of a browser, measured in WebKit only for the facts the review checked (an attribute's name is lower-cased; `maxlength=""` and `"-1"` are no limit).

**What it cannot see: pixels.** A view whose markup is sound and whose picture is wrong passes: colors, overlap, a shape drawn in the wrong place. CSS is not read at all. The check answers "does this view run, and can a person reach every Grip and Control it names"; a screenshot answers the rest. Nor does it see a control with no `value` attribute (the page then shows it empty, whatever the snapshot holds), or a `render` that keeps something between two different snapshots: W006 calls it twice on one.

## The panel check

A **panel** view returns a tree of boxes ([kit/panel](../panel/README.md)) where a render view returns markup. [`panel-check.js`](panel-check.js) checks it: `checkPanel({ view, layout, snapshot, declared, said? })` on a run's snapshot, `checkPreviews({ view, layout, previews, declared, said? })` on the states its `previews` export names, `readPreviews(view, exported)` for those states (each `{ name, size, snapshot }`, the snapshot frozen), and `laidOut(view, layout, snapshot, where)` for a caller that shows the node. The codes are W001, W002, W006, W008 (as above, for `layout`), W011 (previews that cannot be read), W005, W009, and kit/panel's G codes.

- **Sends are the gestures' events**, built by the same functions and judged by the same judge ([`judge.js`](judge.js), which `check.js` uses too). A press is a click. A slider is a bound range input: `step` left out is `step="any"` (any number in its range). The page draws a slider as that very input, from the same function ([`panel-gesture.js`](panel-gesture.js)), so it sends no number these steps do not cover.
- **A disabled box is not judged**, only its names (W005). A box with a G mistake is judged by neither: a prop of it was left out.
- **A preview's sends are not judged**, only named: sample data holds keys and addresses the run lacks.
- What does not fit a cell is not a diagnostic: it depends on the size, and `wb preview` says it.

**A tool's view** (kit/define's `defineTool`) has no run, so `checkTool({ view, layout, previews, tool, said? })` checks it over its previews alone: at least one, each snapshot holding exactly the facts the tool reads (W011); the only send an `act` the tool declares (W005), with data of that action's shape (W009); and everything a layout can get wrong (W001, W002, W006, W008, G). The load runs it for every loaded tool package.

## The panel on the page

A panel view is mounted in the kit's element `<wb-panel>` ([`panel-shell.js`](panel-shell.js), which only a page imports). The host sets `layout` once and `snapshot` as the run plays, and listens for `wb-control`, `wb-param` and `wb-edit` as it does on `<wb-view>`. The element only wires a DOM to [`panel-live.js`](panel-live.js) (layout, solve, draw, what a person does), which draws with [`panel-draw.js`](panel-draw.js) (a solved box as elements and their styles, no DOM) and [`panel-patch.js`](panel-patch.js) (the update in place). What it draws is [kit/panel's contract](../panel/README.md#what-a-page-must-do-with-a-solved-box):

- **Every size and place is the solver's**, for the element's own size; a change of size solves again. A line of text is its own element, in one monospace stack with no ligatures or kerning, and the browser wraps nothing.
- **The scroll bar is the browser's own**, thin, in the panel's colors, exactly as wide as the gutter the solver keeps ([`SCROLLBAR`](../panel/layout.js)), so it covers nothing and can be dragged. `PANEL_STYLE` ([`panel-draw.js`](panel-draw.js)) sets it with `::-webkit-scrollbar` rules, and holds `scrollbar-width` and `scrollbar-color` at `auto` (the second is inherited from the page): any other value makes a newer engine drop those rules. An engine without them gets `scrollbar-width: thin`, whose width is its own.
- **An element keeps its identity** by its `key`, else its column in a `gridRow`, else its place among the unkeyed boxes of its type, so a scroll position stays with its box. Give the items of a list that changes a `key`. A slider's identity holds what it sends to (its target, its field, a keyed Control's `key`), so a drag never moves to a new target.
- **A tab choice** is the element's own: kept across snapshots, not logged, not restored by a scrub, and lost when the run is replaced.
- **A press** is the nearest box's with a `send`; a disabled button or slider sends nothing, nor does the box around it where it is pressed. A pointer's press counts only for what it began on, so a slider or a button let go over the box around it sends nothing of that box's. A pressable box that is not a button has no keyboard.
- **A slider** is a native range input, so it previews, commits, and takes a cancelled pointer and a [release outside the view](#a-release-outside-the-view) as one in a render view does. While a person holds or focuses it, snapshots do not move it.
- **Sends are judged when sent**, by the session, as a render view's are. The load check saw four frames; a send from a later state that the host will not take is refused then.
- **A failure** (`layout` threw, returned no node, or the tree has a G mistake) is thrown from the `snapshot` setter with a `fix`: H015, and the part's text in the view's place. Impurity (W006) is not looked for on the page.

## Files

`markup.js` (the parser and printer), `gestures.js` (the attributes, the events' details, the pointer's place in a frame), `drag.js` (the drag), `press.js` (what a click sends), `release.js` (a release outside the view), `check-drag.js` (its check), `input-states.js` (what a bound native input can send, as a browser reads the element), `land.js` (the frame rule), `paper.js` (the light paper's style), `patch.js` (the update in place), `check.js` and `codes.js` (the render check), `panel-check.js` (the panel check), `judge.js` (what both ask the host), `tag.js` (the two elements' tags, `wb-view`, which is kit/define's `SHELL_TAG`, and `wb-panel`), `panel-gesture.js` (a panel's send as a gesture, for the check and the page), `panel-draw.js`, `panel-patch.js`, `panel-live.js` and `panel-shell.js` (the panel on the page, above), `index.js` (everything above, with no DOM), and `shell.js` and `panel-shell.js` (the elements: only a page imports them, and they hold no logic the others do not test). `fixtures/fake-dom.js` is the stand-in DOM the two patches' tests run on. Tests are in `test/`; the shell itself is checked in a browser, on `examples/render`.

## Traps

- **`shell.js` is not tested in Node.** Its parts are. A change to its event wiring (pointer capture, Escape, `focusout`, the document's `pointerup`) needs the browser check in [kit/page/host's README](../page/host/README.md#views), "Try it".
- **A synthetic pointer cannot be captured** (`setPointerCapture` throws for a pointer that is not active), so a probe that dispatches `PointerEvent`s must send its moves to the `<wb-view>` itself.
- **A package named `wb`** could declare an element `wb-view` or `wb-panel`; nothing refuses that yet.
- **A change to `panel-shell.js` has no Node test** → check it in a browser, on a panel with a scrolling table, tabs and a slider. (confirmed 2026-11-30)
- **A slider's `change` comes after `pointerup`** → release.js relies on it; seen with a trusted click in headless WebKit only, not in Chrome or Firefox. (confirmed 2026-11-30)
- **A drag's pointer wiring is barely tested in Node (`test/shell-drag.test.js`), and `sleepy` has no trusted drag** → synthetic `PointerEvent`s on the page (they cannot be captured), and a person's mouse for capture and touch. (confirmed 2026-11-30)
- **An element placed from `scrollTop` inside its scroller** → never: a trackpad's overscroll puts it past the content, `scrollHeight` grows for good, and a sticky header scrolls away. (confirmed 2026-11-30)

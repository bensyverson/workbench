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

- **A native input** is `<input>`, `<select>` or `<textarea>`. A bound one sends a `preview` on each `input` event and a `commit` on `change`. Its value is a number from `type="range"` and `type="number"`, a bool from `type="checkbox"`, a string from everything else.
- **The host refuses, it does not clamp** (N012): a number outside a Control's `min..max`, a text over its `max`. So a bound input carries the Control's own range: `min` and `max` on a range or number input, `maxlength` on a text input or a textarea (W009 otherwise). The shell holds a number to the input's `min` and `max` before it sends, since a person can type past them in a number input. A param is held the same way (N008): an input bound to one carries the `min` and `max` the Program declares for it.
- **What a gesture sends must be what the host takes** (W009), since nothing else reads it: the fuzzer's events are made from the declarations, not from the markup. A bound input's kind is its value's type, so bind a number field to a range or number input, a bool to a checkbox, a string or a choice to anything else (a `<select>` bound to a number sends a string, and every event is refused). An input that fills one field of a record with several gives the others in `wb-value`. A click's `wb-value` is checked whole, by the host's own rules: the record's fields and types, a number inside the Control's `min` and `max`, a param's type, range and options.
- **A Grip's handle** is any element. The shell captures the pointer on itself, never on the handle, so the drag survives the snapshots its own previews cause; it converts the pointer to the view's frame, sends `preview` at the pointer's down and for each move, `commit` at the release, and `cancel` on Escape, a cancelled pointer or lost capture. A disabled Grip's handle does nothing.
- **An element takes one** of `wb-grip`, `wb-control`, `wb-param`, `wb-edit`.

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
- **An element with `wb-at`** is lifted out of the geometry and drawn with its origin at that frame point, in pixels: write it around `0,0` (`dx`, `dy`, `r`, `x`, `y` are pixels). Labels and handles go here. A `<text>` without `wb-at` is refused (W007): it would be sized in frame units.
- **A stack that mirrors the view** (a frame edge with a negative scale) mirrors the geometry, as it should, and everything with `wb-at` is flipped back, so text reads left to right. The host says which axes are mirrored with two CSS custom properties on the stacked layer, `--wb-flip-x` and `--wb-flip-y` (-1 or 1); a custom element may use them too.
- **The host sizes the view** ([kit/page/host](../page/host/README.md#views)): nothing here measures, and the author sets no size. A view with no frame is the page's as written: HTML or SVG, laid out by its own CSS in its cell, and `wb-at` there is refused (W007).

[`land.js`](land.js)'s `land(nodes, extent)` is the transform, a pure function of the tree: the geometry goes into a nested `<svg wb-layer="frame">` whose `viewBox` is the extent, and each marked element into an `<svg wb-layer="at">` at its point in percent.

## The update in place

Setting markup again on every snapshot would destroy focus, a caret, typed text and a handle mid-drag. [`patch.js`](patch.js)'s `patch(parent, nodes, { doc, keep })` walks the page's nodes and the new tree together, by position: attributes and text are patched, a node is replaced only where its tag differs, a longer list gains nodes at its end and a shorter one loses them there. It is 66 lines (`wc -l kit/view/patch.js`) and has no keys.

- **The control a person is in keeps its value**: the focused control, and a control between its first `input` event and its `change` (a range input being dragged is not focused in Safari), or their letting go of it with no `change` (the pointer released, the focus gone: a range dragged out and back to where it began fires none). Its other attributes are still patched. Once the person leaves it, the snapshot's value is put back, even when no new snapshot follows.
- **Measured in WebKit** (2026-11-29, `examples/render`, the run going, so a snapshot and a patch every frame): typing eleven characters kept focus on every frame, the input was never replaced or overwritten, and a caret set to 2 was still at 2 twenty frames later; a range input moved through 40 values was never overwritten and ended at the value it was left at; a handle dragged through 40 previews was the same node throughout, and the commit wrote the point the pointer ended at.

### What the patch does not do

- **No keys, so no moves.** Removing an item from the middle of a list patches every later item to its neighbor's content: correct, and only work, with one exception: if a person is typing in an input of a later item, that input now belongs to another item and still shows their text. A view whose list changes under an input a person is in wants keys; none has needed them yet. If one does, the answer may be to make that view a custom element rather than to grow this.
- **No view-local state.** Hover, zoom, a selected tab, a scroll position restored: `render` is a function of the snapshot. What matters is a Control or a param; the rest is CSS (`:hover`), or a custom element.
- **No Canvas or WebGL.** Markup only. That is what the custom element is for.

## The render check

[`check.js`](check.js): `checkRender({ view, render, snapshots, declared })` returns diagnostics, each `{ code, severity, message, fix }` naming the view; `declaredOf(ui, record)` reads what a gesture attribute may name from a part's UI and record. [kit/page/host](../page/host/README.md#the-render-check-at-load) runs it when a workbench loads, and the fuzzer after every interaction. The codes are `VIEW_CODES` in [`codes.js`](codes.js):

| Code | When |
|---|---|
| W001 | `render` threw for a snapshot |
| W002 | `render` returned something that is not a string |
| W003 | the markup is not well formed (with the line and column) |
| W004 | an enabled Grip in the snapshot has no handle in the markup |
| W005 | a gesture attribute names a Grip, a Control, a field of a Control's record or a param the part does not declare |
| W006 | `render` is not pure: the same snapshot gave different markup twice |
| W007 | a gesture attribute that cannot be read, framed markup that cannot land (no single `<svg>` root, a `viewBox`, a `<text>` without `wb-at`, a `wb-at` in a view with no frame), or an HTML element named in upper case |
| W008 | the view's module has no `render` export that is a function |
| W009 | a gesture sends a Control or a param what the host refuses: a bound input whose `min`, `max` or `maxlength` is wider than the declaration's or missing, or whose kind sends another type than its field takes, or that leaves a field of the record out; a click whose `wb-value` does not fit |

**What it cannot see: pixels.** A view whose markup is sound and whose picture is wrong passes: colors, overlap, a shape drawn in the wrong place. CSS is not read at all. The check answers "does this view run, and can a person reach every Grip and Control it names"; a screenshot answers the rest. Nor does it see a control with no `value` attribute (the page then shows it empty, whatever the snapshot holds), or a `render` that keeps something between two different snapshots: W006 calls it twice on one.

## Files

`markup.js` (the parser and printer), `gestures.js` (the attributes, the events' details, the pointer's place in a frame), `land.js` (the frame rule), `patch.js` (the update in place), `check.js` and `codes.js` (the render check), `tag.js` (the shell's tag, `wb-view`, which is kit/define's `SHELL_TAG`), `index.js` (everything above, with no DOM), and `shell.js` (the element: only a page imports it, and it holds no logic the others do not test). `fixtures/fake-dom.js` is the stand-in DOM the patch's tests run on. Tests are in `test/`; the shell itself is checked in a browser, on `examples/render`.

## Traps

- **`shell.js` is not tested in Node.** Its parts are. A change to its event wiring (pointer capture, Escape, `focusout`, the document's `pointerup`) needs the browser check in [kit/page/host's README](../page/host/README.md#views), "Try it".
- **A synthetic pointer cannot be captured** (`setPointerCapture` throws for a pointer that is not active), so a probe that dispatches `PointerEvent`s must send its moves to the `<wb-view>` itself.
- **A package named `wb`** could declare an element `wb-view`; nothing refuses that yet.

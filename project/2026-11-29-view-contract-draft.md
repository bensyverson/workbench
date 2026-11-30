# Draft: the view contract

*2026-11-29, leaf `jb69Yh` (container `uskwCu`), for [the view-is-the-web plan](2026-11-29-view-is-the-web-plan.md). Written on the main thread by Fable. Inputs: Ben's ruling in [the delivery decisions](2026-11-23-delivery-decisions.md), [the view inventory](2026-11-29-view-inventory.md), [the Lens Bench leg findings](2026-11-29-lens-bench-leg-findings.md), [the M4 UI decision](2026-11-25-m4-ui-decision.md), Ben's device question (a note on the leaf) and his goal for this stage, said in session: "an end-to-end working workbench environment which proves we can easily glue DSLs together to create new applications". A draft: nothing here is built, and nothing is frozen until the dogfood ([below](#the-dogfood)) has used it. Snippets use placeholders (`<view>`, `<part>`), never example names.*

## The answer

**The view model is checked; the view is the web.**

1. **A view is a custom element a package declares.** It draws with whatever the web offers (DOM, SVG, Canvas, WebGL). Each time the shown instant changes, the host hands it one frozen snapshot: the part's state, its params, its output values, its Grips, its frame, and the values of the **reads** the package declares, which are checked lambdas of state. It talks back through four events, each checked against the declarations and stamped by the host.
2. **A view decides nothing.** Anything worth testing, replaying or wiring to another package is in state, an output or a read. The element maps data to pixels and gestures to events. This is the "an adapter that holds a decision is a bug" principle, applied to views.
3. **The kit keeps no picture vocabulary.** Draw lists, layers, hit tests, renderer profiles and the Canvas renderer retire. Views from several packages compose as stacked elements, placed by the frame graph the kit already has. What crosses a seam between packages is data, never a picture.
4. **The host page is a frame**: the editor, run control, diagnostics, generated panels, and a layout of named views (tabs, splits, stacks).
5. **About 2,290 lines of kit code retire whole**, with about 1,950 lines of tests ([the deletion list](#what-retires)).
6. **Three things are designed here and not built in this stage**, because they do not serve the proof Ben asked for: devices (a Game Boy, an e-ink screen), the audio clock, and a run that steps only on input. Each has a section saying what the contract leaves room for.

Ben accepted the direction the same day ([Rulings](#rulings-ben-2026-11-29)); and nothing is open.

> **Corrected 2026-11-29 by the prototype** (leaf `hGVLvu`, `aa8a6e2`; the builder's report). The contract was built as drafted and works in a browser on a two-package fixture (`examples/views`). Where the draft was wrong or silent:
> - **A read cannot compute a list.** A loop that fills one is refused (U007, L012: the CPU tier's). A read's list is a state list, a literal or a Library result, so a view's geometry stays in state. A read may also be an optional of an allowed shape (null in the snapshot).
> - **The frame rule was missing.** A view that declares a frame draws that frame's extent across its element's box, min at the top left. A stack depends on it and the host cannot check it. A stack needs 2-D frames with extents (S405, S256). A negative-scale edge mirrors the element, text included: open.
> - **A Grip with `each` has several handles**, so each snapshot `grips` entry carries `index` (and `label`), and `wb-grip` takes `index`. A Grip takes an optional `frame` when a UI's views draw in more than one.
> - **A view names a Control as its package declares it**; the host resolves the part's own keyed name.
> - **`layoutOf` was not reused** (it places tiles by `place`, which retires); the layout tree is kit/compose's, with `tabs`, `split` and `stack` defined in kit/define so a package's UI can use them.
> - **Generated views:** `controls`, `diagnostics`, `editor` and `text` are placed; `params`, `readouts`, `traces` and `state` show a note until the page's per-part column is taken apart (the build's work).
> - **New codes sit in tables of their own** (`UI_VIEW_CODES`, `LAYOUT_CODES`, `PAGE_VIEW_CODES`) because tests pin the main tables' key lists; the build merges them.
> - **Not served well yet:** a Grip's value math is still the four kinds, so a Grotesk handle with another gesture is a Control; a `wb-edit` or `wb-grip` rebuild reruns `init` (ruled: such values are params); a read that fails to lower is quiet until a snapshot is built (**since leaf `twJXv2`, the same day, it is listed when the workbench loads**: kit/page/host's README, "Loading").

> **Corrected 2026-11-29 by the first real view** (leaf `twJXv2`, `54223d8`: the frozen Lens package's cross-section, written from the docs alone, difficulty 2 of 5, drew on the first try). What the contract or its docs left unsaid:
> - **A drag is cut by its own previews.** Each preview returns as a snapshot; an element that redraws its handles and captured the pointer on the handle loses the drag. kit/API.md now says to capture off the handle.
> - **Nobody says who sizes a view outside a stack.** The frame rule fixes the mapping, not the box's height; the frozen view sets `aspect-ratio` from the extent itself. Open: the host should size a framed view's slot from its extent.
> - **Text under the frame rule scales with the box**, so a 1000-unit frame in a 430-pixel slot gives 5-pixel text. "At the screen's resolution with real text" (this draft's own claim for Lens Bench) does not hold for a framed view's labels as built. Open, with the mirrored-edge case: the frame rule likely wants to fix only where frame points land, leaving text and stroke sizes in CSS pixels.
> - **A consumer silently drops a producer's field it does not take** (the seams' rule since 2026-11-26): a package that forgets the lens's `abbe` hears nothing from the kit. A gluing finding, not a view one.

> **Corrected 2026-11-29 by giving views the page** (leaf `WWgEfw`; [the dogfood's](2026-11-29-view-contract-dogfood-findings.md) findings 1, 5 and 8). Two of the "Open" lines above are settled on the builder's branch, for Ben to overrule:
> - **The host sizes a view.** A framed view's slot is its frame's extent, as large as fits its cell of the layout; a view with no frame has its whole cell; a split's cells share a box that has a size, so a column split has a height. The layout takes the page's main area, not the stage column. A view sets no `aspect-ratio`. (kit/page/host's README, "Views".)
> - **The frame rule fixes only where frame points land**; text, stroke widths and handle sizes are CSS pixels (kit/API.md's frame rule, with a way to do it that measures nothing; the frozen Lens view follows it). "Draws the frame's extent across its box" is withdrawn: under it a label was 5 pixels high in a 430-pixel slot and would be 100 pixels high in a frame 50 units wide.
> - **Still open: the mirrored edge.** A stack still places a view whose edge flips an axis with `scale(-1)`, which mirrors its glyphs whichever rule holds. The new rule makes the remedy cheap (a label is its own pixel-sized element, so it alone can be flipped back), and the remedy belongs to the shell of "The next iteration", which would own text. Nothing was built for it.
> - **Not served:** a framed view taller than its cell is fitted whole, never scrolled (Page Layout's pages scroll only in a view with no frame).

## Why no picture vocabulary

The inventory's answer 1: the kit already has a web view, as its escape hatch (`stage: { element, module }`). Its answer 3: most of the view code is the workbench's, and what the draft must decide is the picture vocabulary itself, "because a Draw list does cross a seam between packages".

It crosses in one case: several packages' pictures shown as one (the draw trial's maze, particles and HUD). The browser already does that. Two elements in one box, one over the other, is CSS; where the top one sits is the frame edge kit/compose already computes. So the one seam a Draw list crossed needs no vocabulary of ours.

The other candidates for a picture across a seam, from the inventory's table (b), are each data in their own domain: a lens (a prescription), a font (outlines and metrics), a rendered image (a buffer), a diagram placed on a page (a view placed in a box, or outlines). A shared picture format would be the wrong type for every one of them.

The Lens leg is the evidence that Draw's checks bought little: both blind legs computed their geometry into state and used Draw builders only to copy state lists into ops (the leg findings, finding 1; the inventory, "What the rows say together"). A view that reads those lists directly loses no check.

**What this gives up**, plainly:
- **A view is unchecked code.** A mistake in it is a run-time exception or a wrong picture, not a diagnostic with a span. The rule "a view decides nothing" and the checked reads keep the decisions under the kit's checks; the pixels are not.
- **No picture as data in Node.** An agent with a shell could read a Draw list; it now reads state, reads and `text(state)`, and looks at a screenshot for the pixels.
- **The Game Boy profile's limit checks** (S401, J040 to J042) leave the kit and return only with a device package ([Devices](#devices-designed-not-built)).

**Serves:** Lens Bench (a cross-section in SVG at the screen's resolution with real text, a performance tab of charts), Grotesk (outline paths with a fill rule), an FM synth (a plugin face in DOM). None is expressible in Draw's six ops without the kit growing a browser.

## The view protocol

### Declaring views

A package's UI declares its views by name. `views` replaces `stage`.

```js
export const <ui> = defineUI(<builder>, {
  views: {
    <view>: {
      element: "<package>-<tag>",          // a custom element under the package's prefix (U008, as today)
      module: "./<file>.js",               // the package file that defines it
      label: "<label>",                    // what a tab shows
      frame: "<frame>",                    // optional: the Dialect frame this view draws in; needed to stack or to place Grips
      reads: {                             // optional: values computed for this view, checked and lowered as UI lambdas are today
        <read>: (s, $) => <value>,
      },
    },
  },
  controls: { … }, grips: { … }, actions: { … }, readouts: { … },   // below
});
```

- **Several views a package** (a cross-section and a performance tab). Today's stage allows one.
- **`reads`** are today's UI lambdas (kit/define/ui's `checkLambda`, `lowerUI`, `compileUI`: about 1,000 lines, kept), with one new result shape: a read may return a number, a string, a bool, a vector, a struct or a bounded list of those, typed against the Program as a tile's `value` is today. A read may have no effect (L004, as today).
- **No views declared**: the part is shown by its Dialect's `text(state)`, which stays required (D020). It is the agent's view and the oracle a test reads.
- **Serves:** Lens Bench needs two views; the Language Design Playground needs none of its own beyond text and a console.

### What a view receives

The host creates the element once and sets one property, `snapshot`, whenever the shown instant changes (a step committed, a scrub, a rebuild, a preview), at most once a display frame. Today the element is updated at the panels' 10 Hz (the inventory, answer 1).

```js
<element>.snapshot = {
  T: <seconds>,                            // the run's time, as a float for display only
  state: <state>,                          // the part's committed state, frozen
  params: { <param>: <value> },
  outputs: { <port>: <value> },            // the part's value outputs at this instant
  reads: { <read>: <value> },              // this view's reads, evaluated by the host
  grips: [{ id: "<grip>", kind: "<grip kind>", at: [<x>, <y>], disabled: <bool> }],   // in the view's frame
  frame: { name: "<frame>", extent: { min: [<x>, <y>], max: [<x>, <y>] } },           // null when the view declares none
  status: { paused: <bool>, live: <bool> },                                           // live: false while scrubbed back
};
```

- **A read that failed** to lower or threw is `{ error: "<message>" }` at its key, and is listed once as a diagnostic, as a tile's is today.
- **A throw from the element** (its `snapshot` setter, its module's load) is listed once with an H code, and the part is shown by its text view until the next rebuild. A view never stops the run.
- **Not in the snapshot:** other parts' state. A view shows its own part. What it needs from another package arrives over a wire into its part, where it is checked.
- **Designed, not built in this stage:** `kernels: { <slot>: { glsl: "<source>", uniforms: […] } }`, a slot's Kernel emitted for the GPU (kit/emit/glsl, kept as it is), so a view can run it as a shader. It serves the path tracer, and it is how the fields debugger page would become an ordinary view.

### What a view sends

Four `CustomEvent`s, bubbling from the element. The first three exist today (kit/page/host/element-events.js, kept); `wb-grip` is new.

| Event | `detail` | The host does |
|---|---|---|
| `wb-control` | `{ control: "<input>", value: <record>, phase?, time? }` | checks the record against the Control's seam (N012, N013), stamps it, logs a `control` input |
| `wb-param` | `{ param: "<param>", value, phase? }` | checks it against the param's declaration (N008), logs a `param` input, writes the literal back on commit |
| `wb-edit` | `{ to: "arg.<address>" \| "param.<name>", value, phase? }` | rebuilds with the argument overridden (the slot's check applies), writes back on commit (H011, H012) |
| `wb-grip` | `{ grip: "<grip>", at: [<x>, <y>], phase }` | computes the Grip's value from the point (kit/page/grips.js, kept), clamps it to the target's range, previews or commits as `wb-edit` does |

> **Corrected 2026-11-29 by the prototype's review** (issues `Afg8h5`, `0LzVlH` and `lLKfZP`, found by reviewer-view-97 and decided by the integrator; kit/page/host's README, "Views", says what is built). Three rows of this table changed:
> - **`wb-grip` gains `phase: "cancel"`**, which needs no `at`: it drops the held drag and its preview (the record the drag began on is in force again, through the log; nothing is written back). Without it a drag whose commit never came was held forever and shaped the next gesture on that Grip. The host also drops a held drag when the part's text or record changes other than by that drag, and on a scrub. Passed over: a required start phase (a commit alone could no longer be a whole drag).
> - **`wb-control` reaches only the view's own part's Controls**: a name its part's UI declares, and a shared one (not keyed, no `to`) only over a wire to that part; else N013. As first built, a view could send any page Control, another part's included. The generated controls view, the devices and a custom element stage are unchanged (a shared Control is shared by name, the 2026-11-27 ruling).
> - **"Checks the record against the Control's seam" was not the whole check**: a number's declared `min` and `max` were checked nowhere on the way in. They are now, where the run accepts the record (N012; refused, not clamped), with seam rule 3's text `max`. A `wb-control` with a phase that is not one is N012 too, as `wb-grip`'s is.

- **`phase`** is `"preview"` or `"commit"` (the default), as today.
- **`time`** is the DOM event's `timeStamp` that caused the send. The host maps it onto the run's time by the existing stamping (kit/page/page.js's device-time mapping, kept); without it the host stamps at receipt. A view never stamps.
- **A pick and the pointer are Controls.** A view that lets a person pick a thing sends the `pick` Control's record; a view that takes the pointer sends a Control whose record the package declares (a point, a button). The kit's own `pointer` input kind, with the `hit` op id the page computed, retires with Draw: hit-testing is the browser's (an SVG element's own listener), and what the view found goes into the log as the Control's record, which the seam checks.
- **Serves:** an FM synth's knob sends `wb-control` for a `number` Control; Grotesk's handle sends `wb-grip`; Lens Bench's glass catalog sends a `pick`.

### Grips

A Grip stays a declaration (its `kind`, `at`, `to`, and the range from the Grammar): it is write-back metadata, the workbench's. What changes is who draws the handle. Today the host draws DOM handles over its canvas. Under this draft the snapshot carries each Grip's point in the view's frame, the view draws a handle there in its own style, and on a drag it reports the pointer's position in its frame as `wb-grip`. The value math, the range, the slot's check, the preview and the write-back stay the host's.

So a view's whole Grip code is: draw a handle at each `grips[i].at`; on drag, convert the pointer to frame coordinates (an SVG's `getScreenCTM().inverse()`, the web's) and dispatch.

**Serves:** Grotesk ("handles … placed where they make the most sense in-context", in Ben's sketch): the view styles and places them, the Dialect computes where.

### Generated views and readouts

The host generates these views from the declarations, as the M4 UI decision ruled: `editor`, `diagnostics`, `controls` (a form per declared Control, on native inputs), `params`, `readouts`, `traces`, `state`, `text`. Each has a name a layout can place.

**Readouts** are what remains of the tile DSL: `stat`, `check`, `table`, `plot`, `runs`, `text`, each a labeled value from a checked lambda. One line gives a package a live readout with no web code, which is the cheapest path for a small model. What retires from tiles: `row`, `col` and `place` (layout is the layout's, below), and the component kinds `control`, `param`, `action` and `view`, which `defineUI` accepts and nothing renders (the inventory's probe). The 220×44 canvas chart becomes an inline SVG.

**A package replaces a generated view by not placing it**: a synth whose plugin face sends every Control's record leaves `controls` out of its layout.

### Layout

One mechanism for where views go, replacing `stage`, tiles' `place`, compose's `layer` and the unused `layoutOf` tree's current callers (none): a tree of three shapes over view names.

```js
// in a package's UI: its layout when it is shown alone
layout: split("row", [<fraction>, <fraction>], tabs("<view>", "<view>"), "readouts"),

// in a glue: the composition's layout, over the parts' view handles
compose("<name>").part(<part>).part(<part>)
  .frame(<part>.frame.<frame>, <part>.frame.<frame>, { scale: <n>, offset: [<x>, <y>] })
  .show(split("row", [<fraction>, <fraction>],
    stack(<part>.view.<view>, <part>.view.<view>),     // one box; the first view at the bottom
    tabs(<part>.view.<view>, "controls")));
```

- **`tabs(...)`** and **`split(direction, fractions, ...)`** are CSS on the host's side (kit/page/host/layout.js's tree, 80 lines, finally used). The selected tab and a dragged gutter are the page's own state: not logged, not restored by a scrub.
- **`stack(...)`** is the maze-plus-HUD case. Its box is the bottom view's frame extent. Every other view in it must declare a frame the frame graph joins to the bottom one's (S251 otherwise, as a layer's input today); the host places that element with a CSS transform from the planned edge, anchors included. A stack is layout, not a part: it has no output and cannot be wired, which is what "the kit keeps no picture" means.
- **`<part>.view.<view>`** is a new read-only handle beside `.out`, `.in`, `.frame` and `.param`.
- **No layout given**: the shown part's views in tabs beside the generated panels, so a package with one view and no layout works.
- **Zoom and pan** are a view's own (an SVG `viewBox`, CSS). The host's navigator (kit/page/host/viewport.js) retires. A view-local zoom is not in the replay, as today's is not.
- **Serves:** Lens Bench's performance tab (`tabs`), the reduced Virtual Camera of the dogfood (a lens view beside a film view, `split`), the Sequencer studio's shapes over a stage (`stack`).

## The host page

A frame, and nothing a package's picture depends on:

- **Kept as built:** loading packages and a glue, the editor and its panel, run control and the scrubber, presets, package tests and sweeps, write-back with its rounding and history, the lock and its one gesture, keys, gamepad and MIDI adapters, the generated `controls` view, diagnostics. About 3,000 lines the inventory marks *workbench*.
- **Changes:** the stage canvas, its bezel, `fit()` and the stage wiring go; in their place the host mounts each placed view's element, sets `snapshot` after each frame's draw would have run, and listens for the four events. The session's `element(type, detail)` route already exists.
- **Wired at last:** `runAction` (a view or a generated button calls an action; `gives: "file"` saves through a download link), since an export is the end of Grotesk's and Lens Bench's flows.

## The seam rules

The inventory's seam table, as rules a view and the host follow.

1. **Numbers go out as f64 and come back only as checked input.** The snapshot's numbers are JS doubles. Any narrowing a view does (f32 for a GPU buffer, bytes for a color) is its own and one-way. A number re-enters the run only as a Control's record, a param or an edit, each checked by its declaration and logged.
2. **A view's measurement is an input or it is nothing.** A hit, a text width, a layout box, a font's metrics as the browser shaped it: none may reach the run except inside a Control's record, where it is a logged input like a key press. A replay replays the log, so it stays exact; a second machine's live run may differ, as its keys would. A run that depends on font metrics reads them as a data file.
3. **Strings are JS strings; the run counts code points.** A text Control's `max` is checked on the run's side in code points when the record arrives (N012). Today only the form's `maxlength` holds it, in UTF-16 units (the inventory's table (c), unverified beyond its greps); the build adds the check.

   > **Corrected 2026-11-29** (issue `lLKfZP`): the prototype did not build this check; it is built now, in kit/run's `control-input.js`, with a number Control's `min` and `max` beside it. A text Control that declares no `max` holds the kind's 256. A log recorded earlier that holds a record outside its Control's range no longer replays (N012 when it is handed to `createRun`).
4. **The host stamps; the view passes the DOM time.** Mapping a device time onto the run's exact time is kit/page's (kept). A view never reads the clock to decide anything.
5. **The log's kinds are `control`, `param`, `rebuild`, `frame` and `in`.** `pointer` retires. Rendering, snapshots, a view's own state (zoom, hover, the selected tab) and anything a GPU or an audio device produced are never in it.
6. **GPU code is derived and unchecked at run time.** A Kernel emitted for a view is f32 (R001 refuses an f64 it computes, as today); its pixels are in no check and no replay; the JS twin is the oracle.
7. **A view module is trusted code**, as a runtime module is: same page, no isolation, the artifact's CSP as its only fence. A package that ships a view is trusted as one that ships a runtime is.

## Devices (designed, not built)

Ben's question: does a DSL need device capabilities in the loop, so a person designs within them and sees the limits? His follow-up: a DMG has no buffer to fill at will, only capped background and sprite tiles.

**A device is a package, and its input seam is the hardware's own interface.** The app never gets a framebuffer. A Game Boy package's inputs are the tables the machine has (tile data, a background map of tile indices with scroll, at most 40 sprite records, palettes); its part is a pure model of the picture unit; its output is the native framebuffer, for its view only. An e-ink package declares a different interface (regions to refresh, 16 grays, a refresh rate), which is why the vocabulary cannot be the kit's.

| Limit | Checked by | Seen |
|---|---|---|
| Fixed counts (40 sprites, 4 shades) | the seam's types: `list<…, 40>`, an enum; S204 at composition | at build |
| Counts a Program determines (tiles declared) | a Grammar check in the app's language, at the span; the seam is the backstop | at build |
| Limits that depend on the run (10 sprites a scanline, e-ink ghosting) | the device model does what the hardware does and emits a diagnostic stamped with the run's time | while running, listed, reached by a scrub |

**What the kit would add, and no more:** a derived output that holds a buffer (the backlog's "derived outputs beside run state": state cannot hold one), and a part's own stamped run-time diagnostics. Whether a seam needs a bounded integer (a tile index) is open: I found none in kit/seam's README and did not probe.

**What this stage does about it:** the contract above already fits (a device's view is a view; its framebuffer arrives in the snapshot's `outputs`). The Game Boy renderer profile retires with Draw, so its limit checks are gone until a device package is built; that goes in the backlog, un-parked when a device workbench is scheduled.

## Clocks (display and none are built; audio is designed only)

> **Corrected 2026-11-29, leaf `y0oBwd`.** This section's title said "designed, not built", its second paragraph said "Only display exists, and this stage builds no other", and ruling 4 below said display stays the one clock source. All three are overturned for **none**, by Ben's later ruling the same day ([the workbench-as-a-Dialect spike](2026-11-29-workbench-as-a-dialect-spike.md), Rulings 1: the clock source goes into the composed record now). A glue declares `.clock("display")` or `.clock("none")`, the composed record carries it as `clock` (display when the glue declares none), and kit/run and the page read it there: with none, no frame is logged and the run steps only at its instant at 0 and at each input. A part that must tick beside `.clock("none")` is S123 (N016 in kit/run). **Audio is still designed only**: `.clock("audio")` is refused by name (S122). The record: [kit/compose](../kit/compose/README.md), "The clock source".

A workbench's run has one clock source, declared in the glue: **display** (today's: `requestAnimationFrame`, frames logged), **audio** (the audio device's clock drives block steps; samples are a derived output and never in the replay; the backlog's audio runner), or **none** (the run steps only when an input arrives; Lens Bench, Grotesk and Page Layout have nothing to animate).

Only display exists, and this stage builds no other: Lens runs correctly on a frame loop. The contract leaves room because a view never reads a clock (rule 4) and is updated when the shown instant changes, whatever advanced it. Web MIDI in is already Controls through the host's adapters and is unchanged.

## What retires

> **Done 2026-11-29** (container `8ShKwD`; noted at its close, leaf `XEmBZJ`). The list below was deleted, with more. The commits: `aaa2f8e` (the canvas stage, the pointer, the navigator), `932a60a` (draw lists, layers, the `pointer` input), `907449e` (Draw ports, the Draw seam, `kit/draw`), `4b2546d` (a UI's `stage`) and `c215da3` (tiles' `place`, `row`, `col` and the four kinds), after `c15edb1`, `ef00520`, `63f58f7` and `c5d994b` taught, froze and ported.
>
> - **Code, predicted 2,287.** Every file in the table was deleted whole, at those 2,287 lines. Three more went with them: kit/page/host/layout.js (80), kit/draw/fixtures/draw-dialects.js (65) and kit/package/png.js (19), so 23 files, 2,451 lines.
> - **Tests, predicted 1,957.** 35 test files (helpers under `test/` among them), 2,986 lines, were deleted whole from `kit/`. The figure differs because the draft's command named no page or host test, and review probes were added to kit/draw after it was counted. Another 10 test files, 1,357 lines, left the frozen trial harnesses.
> - Both: `git show --no-renames --diff-filter=D --numstat --format= aaa2f8e 932a60a 907449e -- kit | awk '$3 ~ /\/test\// {tn++; t+=$2; next} $3 ~ /\.js$/ {cn++; c+=$2} END {print cn, c, tn, t}'`; the harnesses', the same with `ef00520 4b2546d -- scripts`.
> - **In all, in `kit/`, over the five cuts** (whole files included, Markdown not): code 3,653 lines out and 502 in; tests 3,671 out and 1,144 in (`git show --no-renames --numstat --format= aaa2f8e 932a60a 907449e 4b2546d c215da3 -- kit | awk '$3 ~ /\.md$/ {next} $3 ~ /\/test\// {ta+=$1; td+=$2; next} {a+=$1; d+=$2} END {print a, d, ta, td}'`).
> - **Of "Retires in part", one thing did not:** the host's canvas chart is still there (`chart`, kit/page/host/views.js, drawing the `plot` and `runs` readouts and the traces). It is a chart of the page's own, not part of a package's picture.
> - kit/page/host/layout.js is not "finally used", as "Layout" below has it: it was deleted, and the host places the layout tree with its own view code.
> - The vector-as-list rule stayed (kit/define/test/vector-as-list.test.js). The playable demo's replacement is `examples/survey`.

Counted with `wc -l` on main at `6a33336`.

| Retires whole | Lines |
|---|---|
| kit/draw (ops, builders, types, hit, canvas, profiles, order, codes, index) | 1,014 |
| kit/define/draw-lower.js, draw-ports.js | 263 |
| kit/run/draw.js, layers.js | 311 |
| kit/compose/draw.js, layer.js | 332 |
| kit/page/pointer.js, sources.js | 119 |
| kit/page/host/viewport.js, stage-wiring.js, stage-scale.js | 248 |
| **Code** | **2,287** |
| Their tests (`cat kit/draw/test/*.js kit/define/test/draw*.js kit/compose/test/draw*.js kit/compose/test/layer*.js kit/run/test/draw*.js kit/run/test/layer*.js \| wc -l`; the page and host tests are not in this figure) | 1,957 |

**Retires in part** (not counted; the build's plan sizes them): kit/page/page.js's `draw()`, pointer and `setView`/`toStage`/`fromStage`; the `Draw<max>@<frame>` seam kind in kit/seam and its conversions; the `pointer` log kind and kit/run/outside.js's pointer half; `stage` and tiles' `place`, `row`, `col` and the four unrendered kinds in kit/define/ui/validate.js; the host's stage canvas, bezel and canvas chart; codes S401, S402, S404, J040 to J042 and the Draw `L`/`D` codes.

**Added** (an estimate, not a count): `views`, `reads` as a result shape and `layout` in kit/define/ui; `.view` handles and `tabs`/`split`/`stack` in kit/compose; mounting, `snapshot` and `wb-grip` in the host; the run-side text check. A few hundred lines.

**Follows from the retirement:**
- The 2026-11-29 rule that a vector is assignable to a read-only list of its components (`5e0de5a`, `0AGJwU`) was made for Draw points. It is general and harmless; the build decides whether it stays.
- The playable demo (the draw trial's maze, particles and HUD) is rewritten with a view per package and a `stack`. Example workbenches are sketches, not oracles.
- Frozen trial records that build Draw lists (scripts/draw-trial, scripts/m4-trial, scripts/lens-trial's runs) stay as records; the tests among them that run in `npm test` against the live kit are retired with a dated note in each harness README.

## The dogfood

Leaf `AQdd7m`, revised by this draft. Blind legs are Sonnet and Haiku.

**The prototype the legs need:** `views` with `reads`, mounting and `snapshot`, the four events, `.view` handles and the three layout shapes. Draw stays in the kit, untouched, until the legs are read; deleting comes after.

1. **Lens Bench again, with a web view.** The same sketch, bar and harness (scripts/lens-trial) as the 2026-11-29 run, so the two compare directly: time, cost, massage, and whether the picture is legible this time.
2. **A reduced Virtual Camera, glued to a Lens Bench package.** A small scene language and a camera glue: the scene's points and shapes are traced through a lens that arrives over a typed wire from a frozen Lens package, to a film image computed on the CPU. The bar: two packages' views on one page, and a change to a radius in the lens view changes the film image. This is the stage's proof (a new application made by gluing two DSLs) and the dogfood's non-game leg.

Each leg's report says how hard the view was, what the docs made it guess, and what it had to put in the element that the rule says belongs in state.

## The next iteration: a view as a pure function (proposed)

*Added 2026-11-29 at Ben's word ("We can add it to the draft"), after his question: interaction-heavy UI has gone best with the whole program state as one object, each interaction a pure function on it, and tests (then fuzzing) against those functions; an agent faking interactions with `sleepy` is a slow and fragile loop. Not built. [The dogfood](2026-11-29-view-contract-dogfood-findings.md) is its evidence: two of four blind pages were visibly broken while their checkers passed.*

The run is already that pattern: a part's state is one checked object, a step is pure, and every interaction that matters is a logged input. The custom element is the one imperative piece, and it holds two mappings nothing can test without a browser: snapshot to pixels, and DOM gesture to event.

- **A view module exports `render(snapshot)`**, a pure function that returns SVG or HTML markup. Gestures are declared in the markup as attributes: this element is the handle of Grip `<grip>` (and its index); this one sends Control `<input>` with this record.
- **One kit shell element does the rest**: sets the markup, sizes the box from the frame's extent, keeps text and strokes in screen pixels, captures the pointer off the handle, converts to frame coordinates and dispatches the four events. The traps the first views met (a drag cut by its own previews, an unsized box, text scaled with the frame) are solved once.
- **`check` runs the view**: it calls `render` on the snapshots of a real run in Node and fails on a throw, on malformed markup, and on an enabled Grip with no handle. An agent can read its own markup as text.
- **A generated fuzzer**: the kit knows every Control's record seam and every Grip's range, so it can generate valid interactions for any workbench and assert that nothing traps, state checks hold, the replay matches and `render` never throws. Worth building whatever becomes of the rest.
- **The custom element stays** as the escape hatch for Canvas and WebGL views; the shell is built on the same protocol, so this is a layer, not a second mechanism.
- **Open:** `render` is trusted JS checked by running it, not by lowering (Bench cannot build strings); view-only state (hover, zoom, a selected tab) has no home in a pure `render`, and is a Control when it matters; the shell's size is a guess (about 100 lines).

**Serves:** Lens Bench and Grotesk (SVG with handles), an FM synth's plugin face (HTML whose knobs are declared Controls), Page Layout (pages as markup).

> **Corrected 2026-11-29 by the build** (leaf `X7ckxu`: kit/view, kit/page/host's `view-check.js` and `view-fuzz.js`, `examples/render`; the blind legs are not run yet, so whether `render` stays the first choice is still open). Built as proposed, and checked in WebKit on a fixture. Where this section was wrong or silent:
> - **"About 100 lines" was the shell alone, and low.** `wc -l`: the shell element 179, the in-place patch 66, the frame rule 69, the gesture attributes 165, the markup parser 150, the render check 152; the fuzzer 299 and its headless session 102.
> - **Setting markup is not enough: the page is patched in place.** This section did not say how the page is kept current. Replacing the markup on every snapshot destroys focus, a caret, typed text and a handle mid-drag, so the shell walks the page and the new tree together by position (no keys, no moves). Measured with a snapshot a frame: typing kept focus and the caret on every frame, a dragged range input was never overwritten, a handle stayed the same node through 40 previews (kit/view's README, "The update in place"). **Where "don't reimplement the browser" falls:** at keys. A list that changes in its middle under an input a person is typing in is wrong without them, and no view has needed that yet; the README says to make such a view a custom element rather than grow the patch.
> - **"The focused input" is the wrong test in Safari**: a range input, a checkbox and a button do not take focus on a click there. The shell keeps the value of the focused control and of a control between its first `input` event and its `change`.
> - **The shell does not size the box.** The host does (leaf `WWgEfw`), so "sizes the box from the frame's extent" is dropped.
> - **`render` must be pure text, so the kit needs its own markup rules**: XML-style well-formed markup, parsed by a small parser that both the check and the shell use. An author escapes text from the state by hand (one line); the fuzzer sends `<` and `&` to find a view that forgot.
> - **The check has six more failures than the three listed**: a non-string, a gesture attribute naming what the part does not declare, a `render` that is not pure, attributes and framed markup the shell cannot use, a missing export, and a bound input wider than its Control (the host refuses a value outside a Control's range and never clamps, since `03c35f1`, so the input must hold the range). Codes W001 to W009.
> - **The check needs a run to have snapshots**, so at load the host plays four frames in a session with no page behind it. It runs on a load and a preset, not on each write-back.
> - **A framed view is one `<svg>`**, so a native input cannot sit in it except through a `<foreignObject>`, which was not tried. The fixtures put inputs in a second view with no frame. An FM synth's face (HTML, no frame) is served directly; a slider drawn over a cross-section is not.
> - **Two declarations were added**: `render: "./<file>.js"` on a view, and `fit: "width"` for a framed view that fills its cell's width and scrolls (Page Layout). The mirrored edge is settled for render views: the host marks the mirrored axes and the shell flips what is marked `wb-at` back.
> - **Not served:** view-only state (as this section said); keyed lists; Canvas and WebGL; a Grip gesture beyond the four kinds; a `pick`, a `points` list and a keyed Control in the fuzzer; pixels, in both the check and the fuzzer.
> - **Not verified in a browser:** `fit: "width"`, Escape and a lost capture cancelling a drag, and a drag by a real captured pointer (the probe's pointer was synthetic, which cannot be captured).

## Rulings (Ben, 2026-11-29)

The integrator put the recommendations to Ben in session as one message: no kit picture vocabulary, built now; devices and clocks designed only; Grips drawn by the view, the tile DSL shrunk to readouts and one layout of named views, built now; the reduced Virtual Camera as the proof. Ben: "Yep, that makes sense." Read as accepting each (the integrator's reading; he had not yet read this draft's text):

1. **No kit picture vocabulary.** Draw, layers, profiles and hit tests retire. This supersedes the draw-list ruling (2026-11-26) and the layer ruling (2026-11-27).
2. **The M4 UI decision changes**: a web view is a package's primary view, `text(state)` stays required, and the tile DSL shrinks to readouts with one layout for placement. [The decision](2026-11-25-m4-ui-decision.md) carries a marked correction.
3. **Devices are designed only.** The Game Boy limit checks are lost until a device package is built (backlog).
4. **Clocks are designed only**: display stays the one clock source.
   > **Corrected 2026-11-29, leaf `y0oBwd`:** superseded for the clock source **none**, which is built (the spike's Rulings 1; "Clocks", above). Audio stays designed only.
5. **The proof application is the reduced Virtual Camera**, glued to a Lens Bench package.
6. **Zoom and pan are a view's own**, and the host's navigator retires. Asked separately; Ben: "That sounds good."

## Questions for Ben

None open. The Lens findings' four waiting items were ruled the same day ([the leg findings](2026-11-29-lens-bench-leg-findings.md), Rulings 2): among them, a value that should outlive a rebuild is a param, so a view keeps nothing it cannot lose in Event-fed state.

## What I did not verify

- Every claim about what exists rests on the inventory's readings and my own reading of kit/define/ui/elements.js, kit/page/host/element-events.js, main.js's `textStage`, kit/seam's README and kit/compose's README. I ran nothing but `wc -l`.
- That UI lambdas can return a bounded list or a struct as a read needs: today's result shapes are a tile's (a number, a string, a bool). The prototype finds out.
- That a CSS transform from a frame edge places a stacked element correctly at every device pixel ratio is a design claim, untested.
- The "few hundred lines" added is an estimate.
- Whether kit/seam has a bounded integer, and whether a part can emit its own run-time diagnostics, are unprobed (the Devices section says so).

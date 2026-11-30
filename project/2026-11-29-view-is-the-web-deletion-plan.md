# Plan: deleting the older picture path (Draw, layers, the canvas stage)

*2026-11-29, session 16, leaf `lkhMRx` (container `gZjozD`, stage 3 of [the workbench language plan](2026-11-29-workbench-language-plan.md)). Written by a subagent (`deletion`) on Fable, from main at `aac1c0c`. Inputs: [the view contract draft](2026-11-29-view-contract-draft.md), [the view inventory](2026-11-29-view-inventory.md), [the host inventory](2026-11-29-host-inventory.md), [the render legs' findings](2026-11-29-render-legs-findings.md), [the session 13 handoff](2026-11-29-handoff-views-have-the-page-and-render.md), [the delivery decisions](2026-11-23-delivery-decisions.md), [the overfit finding](2026-11-27-founding-example-overfit.md), [the backlog](backlog.md), and a sweep of the code ([what was swept](#what-i-swept-and-what-i-did-not)). A plan: nothing here is built and no kit code was changed; the counting tools in `scripts/picture-path` are new.*

> **Imported 2026-11-29 under `gZjozD`, as container `8ShKwD`.** From here the tracker is the plan: a leaf is changed with `job edit`, not in this file. `G6DvDO` is blocked by `gZxU8R` ("Delete Draw ports, the Draw seam and kit/draw").

## The answer

1. **What goes.** A Dialect's Draw output and Draw input, the `Draw<max>@<frame>` seam, `colors` and `images`, the whole of `kit/draw`, the glue's `layer(…)` and `.show(<output>, <output>)`, the renderer profiles, the `pointer` input kind, and the host's canvas stage with its zoom and pan. 22 code files retire whole (2,432 lines) with 28 test files (2,568 lines, 152 tests); the rest is cut out of files that stay (`node scripts/picture-path/sweep.js`; [the figures](#the-figures)).
2. **The order is: teach, port, freeze, then cut from the screen down to the seam.** First the docs stop teaching the old path and everything living moves onto views, while both paths still work, so the suite stays green by construction. Then the trial harnesses whose subject is the old path are frozen. Then four cuts, each from the consumer's end: the page and its host, then kit/run with kit/compose, then kit/define with kit/seam and `kit/draw` itself, then the two leftovers the same ruling retires (a UI's custom element `stage`, and the tiles' layout words).
3. **A package that offers a picture declares a view.** A `render` function that returns SVG or HTML markup, or a custom element for Canvas and WebGL. Several packages' pictures become one with `stack(…)` in the glue. What crosses a wire between packages is data, never a picture ([the table](#what-a-package-that-offers-a-picture-does-instead)).
4. **One capability is deleted with nothing in its place: a package's image file reaching the screen.** Draw's `images` is the only route today, and a view cannot read its package's files. No living workbench uses it. Whether the deletion waits for a replacement is Ben's ([decision 2](#decisions-that-are-bens)).
5. **Two decisions are Ben's**: whether the deletion raises `KIT_VERSION` (a bump alone breaks 39 test files holding 372 tests, and 42 of the 70 manifests it would outdate are frozen records), and the image question above.
6. **`compose()` can retire once the third cut lands** (the leaf with ref `cut-define`). The workbench Dialect leaf, `G6DvDO`, waits on that leaf and on nothing after it.

## The rulings this plan stands on

Each was opened and checked against every later dated document in `project/` (the newest is [the session 15 handoff](2026-11-29-handoff-fork-ruled-and-stage-1.md)). None is superseded unless the row says so.

| # | Ruling | Source | Still in force? |
|---|---|---|---|
| 1 | The view is the web: the kit owns the run, the checks and the workbench, not the view; delete what the web already does | [delivery decisions](2026-11-23-delivery-decisions.md), the 2026-11-29 block; [the view-is-the-web plan](2026-11-29-view-is-the-web-plan.md) | Yes. [The direction note](2026-11-29-workbench-in-workbench-direction.md) restates it ("Views are the web") |
| 2 | No kit picture vocabulary: Draw, layers, profiles and hit tests retire. Supersedes the draw-list ruling (2026-11-26) and the layer ruling (2026-11-27) | [the draft](2026-11-29-view-contract-draft.md), Rulings 1 | Yes |
| 3 | A web view is a package's primary view, `text(state)` stays required, and the tile DSL shrinks to readouts with one layout for placement. `views` replaces `stage` | the draft, Rulings 2 and "Declaring views"; [the M4 UI decision](2026-11-25-m4-ui-decision.md) carries the correction | Yes. Ben accepted the direction in one message and "had not yet read this draft's text" (the draft's own words), so the reach of this row past Draw is the integrator's reading |
| 4 | Devices are designed only; the Game Boy profile's limit checks are lost until a device package is built | the draft, Rulings 3; [backlog](backlog.md), 2026-11-29 "a device package" | Yes |
| 5 | Zoom and pan are a view's own; the host's navigator retires | the draft, Rulings 6 ("That sounds good") | Yes |
| 6 | The `pointer` input kind retires: a pick and the pointer are Controls, and the log's kinds are `control`, `param`, `rebuild`, `frame` and `in` | the draft, "What a view sends" and seam rule 5 | Yes (part of the accepted direction; the integrator's reading, as row 3) |
| 7 | `render` is taught first; the custom element is the escape hatch | [the session 13 handoff](2026-11-29-handoff-views-have-the-page-and-render.md), item 1 and its "Ruled after" block; [the render legs](2026-11-29-render-legs-findings.md) | Yes |
| 8 | The frame rule fixes where a point lands and nothing else; the host sizes a view | the draft's correction of leaf `WWgEfw`; the handoff, "Decisions made by the integrator" | Yes ("I'll trust you and let's see how it goes") |
| 9 | `compose()` retires outright when the workbench Dialect lands, after this deletion, with frozen trial records left as records | [the spike](2026-11-29-workbench-as-a-dialect-spike.md), Rulings 7 and 8 | Yes (8 put 7 into effect) |
| 10 | Frozen trial records stay as records; their tests that run against the live kit retire with a dated note in the harness README | the draft, "Follows from the retirement"; row 9; this leaf's brief | Yes. **It departs from what was done on 2026-11-27**, when declared Controls retired the kit's pad and "every fixture and run record a test loads was massaged to the new API" (`scripts/m4-trial/README.md`, "Massage for declared Controls"). This plan follows the newer rule |
| 11 | Example workbenches are sketches, not oracles: their code is rewritten to fit the kit's rules | the draft, "Follows from the retirement"; this leaf's brief | Yes |
| 12 | Serve more than the founding examples; never state a founding example's set as a floor | `AGENTS.md`, Local rulings; [the overfit finding](2026-11-27-founding-example-overfit.md) | Yes |
| 13 | Dogfood a design before it is locked, with a leg that is not a game; blind legs are Sonnet and Haiku | `AGENTS.md`, Local rulings | Yes |
| 14 | Every check runs in the page; `kit/` imports no Node built-in | the delivery decisions | Yes |

**Superseded, and not relied on:** [the draw-list draft](2026-11-26-draw-list-draft.md) and [the layer plan](2026-11-27-layer-and-package-tests-plan.md) (by row 2); the backlog's "Draw's vocabulary past DMG" (2026-11-27), which row 2 dissolves; and the host inventory's first judgment, "the renderer profile, into the record, by a glue verb": the profile retires, so there is nothing to move.

## What is deleted, and in what order

Every step leaves `npm test` and `npm run typecheck` green. The reason for the order is one fact: **the tests of nearly every layer stand on fixtures that draw.** kit/page's bench is a maze under a HUD (`kit/page/fixtures/bench.js`), and kit/define's, kit/run's and the host's tests reach it or a fixture like it. Refusing the Draw seam alone breaks 60 test files holding 459 tests, of which only 18 files are tests *of* the picture path (`scripts/picture-path`, fault 1). So the fixtures move first, and after that each cut removes a module together with the tests that are about it.

| Step | Leaf (ref) | What it does | Why here |
|---|---|---|---|
| 0a | `teach` | kit/START.md, kit/API.md and the glossary teach views as the one way to show a picture | A blind agent reads these; they should stop sending it down a path that is being deleted, at once |
| 0b | `port-lower`, `port-page`, `port-examples` | Fixtures, incidental tests, `examples/lens` and the host's demo move onto views. Both paths still work | So each later cut deletes only what is about the old path |
| 0c | `freeze-harnesses` | The trial harnesses whose subject is the old path lose their live-kit tests and checker legs; their records stay | Their tests would fail at the first cut, and they are evidence, not a suite |
| 1 | `cut-page` | The canvas stage, the pointer, the navigator, image decoding and the profile check leave kit/page and its host | The consumer's end: nothing below it changes, so nothing below it breaks |
| 2 | `cut-run` | Draw lists, layers and the `pointer` input leave kit/run; layers, the shown Draw output and profiles leave kit/compose | The composed record loses its picture fields in one change, with one owner |
| 3 | `cut-define` | Draw ports, `colors`, `images`, the Draw seam and `kit/draw` | The producer's end; needs both decisions |
| 4 | `cut-stage` | A UI's custom element `stage`: `views` is the one way to show an element | Ruling 3. Apart from Draw, and it reaches older harness fixtures |
| 5 | `cut-tiles` | Tiles' `place`, `row`, `col` and the four kinds nothing renders | Ruling 3. Apart from Draw; same file as step 4 |
| 6 | `close` | The sweep is clean, a blind leg shows a picture from the docs alone, the dated docs and the backlog are corrected | The stage's definition of done |

Steps 4 and 5 are not the picture path. They are here because the same ruling retires them, nothing else in the tracker plans them, and step 3 leaves `place: { splitLeft: "stage" }` naming a view that no longer exists. `G6DvDO` does not wait on them.

**What is not deleted:** frames, frame edges and anchors (kit/seam, kit/compose's `edges.js`: a `stack` and every point, vector and quantity on a wire use them); Grips (the view draws the handle; the value math, range, preview and write-back stay the host's); declared Controls; `text(state)`; readouts (`stat`, `check`, `table`, `plot`, `runs`, `text`); `.show(<part>)` and `.show(<layout>)`; the fields debugger page (`kit/debugger/page`) and kit/emit/glsl, which never went through this path.

## What a package that offers a picture does instead

| The picture | What the package writes | State |
|---|---|---|
| Shapes, text and handles: a cross-section, a chart, a plugin face, a page, a piano roll | A view with `render: "./<file>.js"`: a pure function from the snapshot to SVG or HTML markup, run in the kit's shell element. Gestures are attributes in the markup. Geometry worth testing is in state or a checked `read` | Built (kit/view; `examples/render`). Two blind legs built Lens Bench this way and both pages work by eye ([findings](2026-11-29-render-legs-findings.md)) |
| Pixels the run computed: a film image, a device's framebuffer, a waveform | A view with `element` and `module`: a custom element that owns a `<canvas>` and paints from `snapshot.state`, `outputs` or `reads` | Built. The camera trial's film view does it (`scripts/camera-trial/fixtures/leg/camera/camera-film.js`, read). Limit: the buffer must be state, which is bounded and hashed (the backlog's "derived outputs", parked) |
| Pixels a GPU computes from a Kernel: a fields shader, a path tracer | A custom element with WebGL, handed the slot's emitted GLSL as `snapshot.kernels` | **Designed, not built** (the draft, "What a view receives"). The deletion takes nothing away: kit/page never showed a shader (the view inventory, table (b): "The kit's workbench page cannot show it"). Until it is built, a shader is shown by `kit/debugger/page`, as today |
| Several packages' pictures as one: a HUD over a board, shapes over a stage | The glue's `.show(stack(<part>.view.<view>, …))`, each view with a frame, the frames joined by `.frame` edges or anchors | Built (`examples/views`, `examples/render`) |
| A picture for another package to use: a lens, a font, a diagram | Data on a typed wire (a prescription, outlines and metrics, a list of boxes). The consumer's own view draws it | Built for the lens (the camera trial's wire). Outlines and boxes are ordinary seams |
| A picture stored in the package: a sprite sheet, a photograph, a font file | Nothing today | **The gap.** A view module is loaded from a blob URL and its snapshot holds no files (`kit/page/host/main.js`, `makeUrl`; the host inventory, F16: "a step gets them as `ctx.files`, a view does not"; both read, not run). Decision 2 |
| What a person points at | The element's own listeners. A pick, a point or a press is a declared Control's record sent as `wb-control`; a handle drag is `wb-grip`; a literal is `wb-edit` | Built. Lost with the `pointer` kind: one record holding a position, a phase, the wheel and the modifiers together. No Control kind is that record |
| Zoom and pan | The view's own (an SVG `viewBox`, CSS, `fit: "width"` to scroll) | Built for `fit: "width"`; the rest is web code |

**Two workbenches that are not founding examples**, as the overfit ruling asks:

- **A sequencer's piano roll.** A view with a frame whose extent is beats by pitches. `render` returns one `<rect>` per note from a state list, a playhead from the state's position, and the grid from the record. A click on a cell sends a `triggers` Control's record (the cell's index) or a `wb-edit` of the Program's note list; a note's right edge is a `length` Grip, sent as `wb-grip`. `fit: "width"` scrolls a long pattern. Stacked under a second package's view (the shapes of Ben's Sequencer studio) with `stack`.
- **A page-layout page.** A view with a frame in points and `fit: "width"`. `render` returns each page as SVG: boxes from state, text as glyph outlines that arrive as data over a wire from a font package (so no measurement by the browser feeds the run), margins and columns as Grips. A placed photograph needs the gap above.

**Neither has been built.** Lens Bench (twice, blind) and the camera trial are the evidence that the path serves a non-game; the piano roll is the `close` leaf's blind leg.

## What each example and each record becomes

**Examples** (sketches: rewritten, no exception kept):

| Example | Today | Becomes |
|---|---|---|
| `examples/lens` (88 lines, `wc -l examples/lens/*.js`) | A Draw stage that takes the pointer, with two Grips a lens | A framed `render` view; the Grips drawn by the view; the pointer count replaced by a declared Control or dropped. Leaf `port-examples` |
| `examples/views`, `examples/render` | Views already | Unchanged. They become the host tests' packages and the README's first URL |
| The playable demo (`scripts/draw-trial/massaged/2026-11-26-compose/playable.js`) | A record's glue plus a pad wire; the host README's first URL; five host test files load its packages | The record stays where it is. A new example under `examples/` shows three packages' views as one `stack`, played with keys. Leaf `port-examples` |
| `examples/rings.js`, `kit/dialects/{dmg,fields,data}` | Never used the path (`sweep.js --refs` lists none of them for `draw`) | Unchanged |

**Kit fixtures** are not records and are rewritten: `kit/page/fixtures/{bench,controls-bench,lens-program}.js`, `kit/define/fixtures/controls-dialects.js`, and `kit/draw/fixtures/draw-dialects.js` (deleted with `kit/draw`).

**Trial harnesses and their records.** A record is a hand-in, its report, its log, its transcript and its metrics: `scripts/<tool>/runs/` and `massaged/`. None is edited. A harness's fixtures, checker and tests are tools, and they follow the kit or stop:

| Harness | Its subject | Becomes |
|---|---|---|
| `scripts/draw-trial` | Draw itself | **Frozen.** `test/accept.test.js` and the cases of `test/legs.test.js` that load a package through the live kit retire; the tests of its own emulation (`builders`, `ops`, `render`) run nothing of the kit's picture path and stay. README: frozen at `<commit>` |
| `scripts/m4-trial` | Composing a game with a layer and a HUD | **Frozen**: `test/check.test.js`, `test/layer.test.js`, `tests-dogfood/`, `checker/layer-leg.js` |
| `scripts/lens-trial` | Lens Bench, in three modes | The `draw` mode and its fixture (`fixtures/leg`) are frozen; the `view` and `render` modes stay live, since today's render records are rechecked with them |
| `scripts/pkg-trial`, `scripts/seams-trial` | Packages; seams | **Live.** Their fixtures lose the custom element `stage` at `cut-stage`. A test that loads a recorded run the kit now refuses retires, with a note |
| `scripts/ui-trial`, `scripts/controls-dogfood` | The tile and stage UI draft; the Controls draft, on paper | **Frozen** at `cut-stage` and `cut-tiles`: their subject is what retires |
| `scripts/camera-trial`, `scripts/workbench-trial`, `scripts/workbench-design-probe` | Views, glue, design | **Live.** They use views. `run.sh` in camera-trial and lens-trial copies `draw/README.md` into a leg's docs and must stop |
| `scripts/override-bench` | The cost of a rebuild | Its bench list names the playable demo and a Draw-era Lens run; it moves to living examples, and its recorded figures stay as records |
| `scripts/workbench-dialect-spike` | A spike record | Untouched until `G6DvDO` replaces it; `run.js` passes a canvas context the page will ignore |

A frozen harness keeps its README, with one dated line: the last commit at which it ran, and that `git checkout <commit>` is how to run it again. Its checker legs that import a deleted module are removed, because `npm run typecheck` covers `scripts/**/*.js` (tsconfig.json, `include`).

## Which tests go, and which are rewritten

- **Go with their module: 28 files, 152 tests, 2,568 lines** (`node scripts/picture-path/sweep.js`; `scripts/picture-path/lists.js` is the list). kit/draw's 9; kit/define's `draw-lower`, `draw-ports`, `ui-draw-stage`; kit/run's `draw`, `draw-chain`, `draw-restore`, `layer`, `layers-max`, `pointer`; kit/compose's `draw`, `layer`; kit/page's `pointer`, `layer`, `resize`; the host's `viewport`, `stage-scale`, `layout`, `session-stage`; kit/seam's `draw`.
- **Two of those hold cases that are not about the path**, to move before the file goes: `session-stage.test.js` ("Apply of a text that changes the composition's parts reloads it", and `yJU9zy`, a second and third Grip release) and `kit/run/test/pointer.test.js`'s demand cases if any are not covered by `demand-only.test.js`.
- **Rewritten: up to 54 files holding 556 tests** have at least one failure when the Draw seam or a UI's `stage` is refused (`scripts/picture-path/broken.js`, faults 1 and 2). In the kit: kit/define 14 files (127 tests), kit/page 9 (75), kit/page/host 7 (59), kit/compose 4 (39), kit/package 3 (29), kit/run 2 (17). Under `scripts/`: 15 files (210 tests), which the harness table above sorts into frozen and live. This is the count of files that need a look, not of tests that change: most fail only because a shared fixture draws.
- **`kit/define/test/draw-vector-points.test.js`** (4 tests) tests a general rule through Draw points: a vector is assignable to a read-only list of its components (`0AGJwU`). The draft left "whether it stays" to the build. This plan keeps the rule (it is general, and removing a typing rule is a separate risk) and rewrites the test on a state list with no Draw in it.
- **Reconciled with the draft.** The draft counted 2,287 code lines and 1,957 test lines. Its code list plus `kit/draw/fixtures/draw-dialects.js` (65) and the host's dead `layout.js` (80) is this plan's 2,432. Its test command still prints 1,957; this plan's 2,568 is that, less `draw-vector-points.test.js` (50, rewritten, not deleted), plus ten test files its command did not name (661: `cat kit/define/test/ui-draw-stage.test.js kit/run/test/pointer.test.js kit/page/test/{pointer,layer,resize}.test.js kit/page/host/test/{viewport,stage-scale,layout,session-stage}.test.js kit/seam/test/draw.test.js | wc -l`).

## What the documentation says afterward

| Document | Change | Leaf |
|---|---|---|
| `kit/START.md` | The line "If your Dialect offers a picture (a `Draw` output), your UI's stage can show it" becomes: declare a view | `teach` |
| `kit/API.md` | `defineUI`'s snippet and "The stage is one of three" lose `stage`; "Views" loses "A prototype, built beside the stage, the tiles and Draw" and becomes the way; "A picture on the wire" (Seams) is replaced by "what crosses a wire is data"; the Controls paragraph loses `stage.pointer` and `pointerSeam` | `teach`; the tile snippet at `cut-tiles` |
| `kit/glossary.md` | **Grip** is "a draggable object on the stage": it becomes a handle a view draws. **View** stays. No entry is added for Draw | `teach` |
| `kit/draw/README.md` | Deleted with the folder | `cut-define` |
| `kit/page/README.md` ("a composed run on a canvas"), `kit/page/host/README.md` | The canvas, the pointer, image sources, H001 to H003 and H010, zoom and pan, the Profile menu go; the first URL becomes a living example | `cut-page` |
| `kit/run/README.md`, `kit/compose/README.md` | Draw lists, `pageView`, the `pointer` kind; the whole "Layers" section, S401 to S404, the profile; the anchor section's examples move from a HUD layer to a stack. The Trap about the Layers heading goes with the M4 harness's test | `cut-run` |
| `kit/define/README.md`, `kit/seam/README.md`, `kit/package/README.md` | Draw ports, `colors`, `images`; the Draw seam; the image kind of a data file and K019 | `cut-define` |
| `kit/view/README.md` | No change expected; it never names Draw | |
| `README.md`, `AGENTS.md` | The README names no Draw. The `AGENTS.md` head has a fact to keep true (the test count) and no doc row to change | `close` |
| Dated docs | The draft's "What retires" and the backlog's two entries get a marked note with what was deleted and the commit; the host inventory's first judgment gets a marked note | `close` |

## Decisions that are Ben's

**1. Does this deletion raise `KIT_VERSION`?** A package's manifest must name the kit's exact version (K003). Deleting Draw ports, `images` and `stage` changes what a package may declare, and the last such change did raise it (0.4 to 0.5, declared Controls). But a bump alone, with no other change, breaks 39 test files holding 372 tests (`scripts/picture-path`, fault 3), because 70 manifests say 0.5. 28 of them are living examples and fixtures, which a bump would edit and rehash. 42 are records under a `runs/` or `massaged/` folder (`grep -rlE '"kit": *"0.5"' --include=wb-package.json examples scripts kit | grep -cE '/(runs|massaged)/'`), which ruling 10 says are not edited: the hand-ins of today's two render legs, the camera trial and the workbench trial among them, so a recheck of one with its harness's checker would answer K003. Options: **(a)** no bump now; a package that declares a retired thing is refused by that thing's own diagnostic, which says more than K003 does, and the version is raised once, when `compose()` retires and the workbench Dialect lands; **(b)** bump to 0.6 and let a live harness's checker load a record at the version the record names; **(c)** bump and edit each loaded record's manifest, as on 2026-11-27, which overturns ruling 10. The plan recommends (a).

> **Ruled, Ben, 2026-11-29, session 17**, on decision 1: "We're in build mode with no consumers; we can delete compose() with no consequence." The integrator reads that as option (a) with less ceremony than the plan gave it: the deletion does not raise `KIT_VERSION`, and nothing is kept, versioned or migrated for the sake of a consumer, because there is none. The version is raised, if at all, when `compose()` retires (leaf `WSHyIN`).

> **Ruled, Ben, 2026-11-29, session 17**, on decision 2: "Yes, we can hold it for now and build it later, but obviously we'll need it eventually, so if it's preferable for any reason to do it early, we can do it now." The integrator takes option (a): the deletion goes ahead, and the seam is in [the backlog](backlog.md) ("A view reads its package's files"), since no living package needs it and its first client would shape it (leaf `7bLHDe`).

**2. Does the deletion wait for a view to reach its package's files?** Draw's `images` is the only way a package's PNG reaches the screen, and it goes at `cut-define`. No example and no living fixture outside the kit's own tests uses it; the records that do are frozen. Options: **(a)** delete now and park "a view reads its package's files" in the backlog, un-parked when Page Layout, Grotesk or a sprite-drawn workbench is scheduled; **(b)** design and build that seam first (small: the snapshot or the element gains the declared data files as URLs or bytes; it needs a draft and a dogfood, as any contract an agent uses), then delete; **(c)** as (b), and build `snapshot.kernels` too, so a shader has a view before anything retires. The plan recommends (a): nothing living loses a picture, stage 3 is waiting, and a seam designed with no client is the overfit ruling's warning in reverse.

## The figures

> **What happened, 2026-11-29** (leaf `XEmBZJ`, at the close; the table below is the plan's prediction at `aac1c0c`).
>
> | Predicted | Happened |
> |---|---|
> | 22 code files retire whole, 2,432 lines | 23 files, 2,451 lines: the one more is kit/package/png.js (19) |
> | 28 test files retire whole, 2,568 lines, 152 tests | 35 files under kit's `test/` folders, 2,986 lines (review probes and helpers written after the count, and files `lists.js` never named). Their tests were not recounted |
> | Frozen harnesses lose their live-kit tests | 10 test files, 1,357 lines, and one checker leg (121) |
> | The suite, 3,913 tests | 4,015 at `c215da3`, 0 failures, 9 skipped (`npm test`). Stage 2 work landed between, so the difference is not the deletion's |
> | 195 files name the path outside records | 33 (`node scripts/picture-path/sweep.js --refs`), none of which teaches it as live: below |
>
> The first two rows: `git show --no-renames --diff-filter=D --numstat --format= aaa2f8e 932a60a 907449e -- kit | awk '$3 ~ /\/test\// {tn++; t+=$2; next} $3 ~ /\.js$/ {cn++; c+=$2} END {print cn, c, tn, t}'`; the harnesses', the same with `ef00520 4b2546d -- scripts`. The order held: teach, port, freeze, then the five cuts (`aaa2f8e`, `932a60a`, `907449e`, `4b2546d`, `c215da3`). `KIT_VERSION` stayed `"0.5"` (Ben's ruling above). The draft's own estimates are reconciled in [the draft](2026-11-29-view-contract-draft.md), "What retires".

All at `aac1c0c`, Node 26; the tools and their records are in [scripts/picture-path](../scripts/picture-path/README.md).

| Figure | Value | Command |
|---|---|---|
| Code files that retire whole | 22 files, 2,432 lines | `node scripts/picture-path/sweep.js` |
| Test files that retire whole | 28 files, 2,568 lines, 152 tests | the same; tests from `broken.js` |
| The suite | 3,913 tests in 455 files, about 20 s | `node --import ./kit/test/verify-lowering.js --test --test-reporter=./scripts/picture-path/tests-by-file.js` |
| Files that still name the path, outside records | 195 | `node scripts/picture-path/sweep.js --refs`, the lines after "Each file" |
| Test files that break when the Draw seam is refused | 60 files, 459 tests | `broken.js`, fault 1 alone |
| Test files that break when a UI's `stage` is refused | 36 files, 391 tests | `broken.js`, fault 2 alone |
| Test files that break under either, outside the whole-file list | 54 files, 556 tests | `broken.js`, faults 1 and 2 |
| Test files that break on a version bump alone | 39 files, 372 tests | `broken.js`, fault 3 |
| Logs in the repo that hold a `pointer` input | none outside kit/run's own tests and README | `grep -rlE '"kind": *"pointer"\|kind: *"pointer"' kit examples scripts` |
| Prerelease tests that name the path | none of 5 | `find . -name '*.prerelease.js' -not -path './node_modules/*' \| xargs grep -lE 'Draw<\|draw\|layer\|pointer\|canvas\|profile'` |

The `AGENTS.md` head says 3,786 tests on 2026-11-29; the suite has 3,913 now.

"Retire in part" is not sized. `sweep.js` counts matching lines (238 in code for `draw`), which says where the work is and not how many lines go. The largest files to cut into are `kit/page/page.js` (482 lines), `kit/page/host/main.js` (433), `kit/page/host/session.js` (595), `kit/run/scheduler.js` (728), `kit/compose/analyze.js` (571) and `kit/define/ui/validate.js` (555) (`wc -l`).

## What the sweep still lists

*Added 2026-11-29 at the close (leaf `XEmBZJ`).* `node scripts/picture-path/sweep.js` shows 0 files retiring whole. `--check` exits 1, because the patterns also match these; none is a living use of the older path. The patterns were left as they are, so the plan's figures still reproduce. `scripts/picture-path` is kept, with a dated line in its README, as the way to recheck this.

| Files | Why each is listed |
|---|---|
| kit/define/ui/validate.js | the tip for a refused `stage` still reads one that named a Draw output, since frozen records show it |
| kit/define/codes.js, kit/define/README.md, kit/define/test/define-ui.test.js | say that U014, which judged a stage, is retired and its number not reused |
| kit/define/test/{cut3-review,no-picture,ui-no-stage,ui-tiles}.test.js, kit/seam/test/{cut3-review,no-picture}.test.js, kit/package/test/view-modules.test.js | pin the refusals of the retired words, or that those words are free as ordinary names |
| kit/compose/test/{cut2-review,cut3-review}.test.js, kit/run/test/cut2-review.test.js | parts, params and state fields named `layer`, `pointer` or `stage` on purpose, and an old record or log refused |
| kit/compose/layout.js, kit/compose/README.md, kit/compose/test/layout.test.js, kit/define/port-lower.js, kit/define/test/dialect.test.js, kit/page/host/test/{view-layout,view-stage-events}.test.js, scripts/workbench-trial/docs/dialect/semantics.md | another thing in the same words: a layout tree's view leaf (`kind: "view"`), a lambda's slot kind, a data Dialect's row slot |
| kit/run/test/{apply-review-3,apply-verify-4}.test.js | a random stream draws |
| scripts/compose-trial/docs/tiles.md, scripts/lens-trial/docs/view/task.md, scripts/feasibility/K4CaKm-growth.bench.js | the English verb, and an envelope's `stage` |
| scripts/camera-trial/{README.md,lens/README.md,test/setup.test.js} | how the frozen Lens package was ported from a Draw stage, and a test that it has neither |
| scripts/lens-trial/README.md, scripts/workbench-trial/README.md | dated history of the harnesses, with what was removed |
| scripts/holder-dogfood/draft-api.md | the draft a paper dogfood was handed, as it was |
| scripts/roll-trial/{checker/retired.js,test/check.test.js,README.md} | *added 2026-11-29 with the blind legs' harness:* its checker finds a hand-in that declares a retired thing, and its tests plant each |

`RECORD` in sweep.js names every frozen harness: draw-trial, m4-trial, ui-trial, controls-dogfood and lens-trial's `fixtures/leg`, besides every `runs/` and `massaged/` folder. The Lens Bench draw mode's code, which this plan froze inside a live checker, was removed at the close; its task, rules and fixture stay.

## What I swept, and what I did not

- **Read whole:** the eight start documents and the spike's Rulings; `kit/draw/README.md`; `kit/page/pointer.js`; `kit/page/fixtures/bench.js`; `kit/draw/fixtures/draw-dialects.js`; `kit/page/host/main.js` lines 125 to 350; `kit/define/ui/controls.js` lines 1 to 80.
- **Read by every matching line** (a grep for the path's words, each line read, the file not): the other files of kit/page, kit/page/host, kit/compose, kit/run, kit/define, kit/seam and kit/package that the sweep lists; `kit/API.md`, `kit/START.md`, the glossary.
- **Outlined only** (headings, file names, test titles, or a count): every module README but kit/draw's; every test file (ten by their titles, the rest by name and by whether a planted fault breaks them); the trial harnesses' checkers; `kit/define/draw-lower.js`, `draw-ports.js`, `kit/run/draw.js`, `layers.js`, `kit/compose/layer.js`, `draw.js`.
- **Not opened:** any file under a `runs/` or `massaged/` folder.
- **Measured by planting a fault and running the suite:** which test files stand on the Draw seam, on a UI's `stage`, and on the kit's version. Not planted: the tile layout words, the `pointer` kind alone, the canvas context.
- **Not verified:** nothing was opened in a browser. That a view cannot reach a package file is read from `makeUrl` and the snapshot's fields, not tried. That the piano roll and the page are served is design, not a leg. That each cut can be made with the suite green at its end is this plan's claim, tested by nothing but the two faults.
- **Likely wrong somewhere:** the split of "retires whole" from "rewritten" was made from file names and ten files' titles. A leaf that finds a general case in a file listed to go should move the case, and say so.

```yaml
tasks:
  - title: "The view-is-the-web deletion: Draw, layers and the canvas stage"
    desc: |
      The kit's older picture path is deleted: a Dialect's Draw output, the glue's layers, the host's canvas stage. Ben ruled on 2026-11-29 that the view is the web: a package's picture is a view (a pure render function or a custom element) and the layout that places views is in the glue. `compose()` retires after this, when the workbench Dialect lands (leaf G6DvDO, which waits on the leaf "Delete Draw ports, the Draw seam and kit/draw" and on nothing after it).

      Plan, order, rulings and figures: project/2026-11-29-view-is-the-web-deletion-plan.md. Counting tools: scripts/picture-path/README.md.
    children:
      - title: "Decide: does deleting Draw ports and a UI's stage raise KIT_VERSION?"
        ref: rule-version
        labels: [decision]
        desc: |
          The question, for Ben: when the kit stops accepting a Draw port, `colors`, `images` and a UI's `stage`, does `KIT_VERSION` (kit/define/version.js, "0.5" today) go up?

          Why it is a question: a package's manifest must name the kit's exact version, or it is refused with K003 (kit/package/README.md, `checkPackage`). The last change of this kind did raise it (0.4 to 0.5 on 2026-11-27, declared Controls), and every record a test loaded was edited to the new version then (scripts/m4-trial/README.md, "Massage for declared Controls"). The rule now is that frozen trial records are not edited (the view contract draft, "Follows from the retirement"; the spike's ruling 7).

          What is measured: with `KIT_VERSION` set to "0.6" and nothing else changed, 39 test files holding 372 tests have a failure (scripts/picture-path/README.md, the third fault). 70 manifests say "0.5": 28 are living examples and fixtures, which a bump would edit and rehash, and 42 are records under a `runs/` or `massaged/` folder, which are not edited. Among the 42 are the hand-ins of the two blind render legs of 2026-11-29, the camera trial and the workbench trial: a recheck of one with its harness's checker (as was done twice on 2026-11-29 when a checker was tightened) would answer K003.

          The options:
          (a) No bump now. A package that declares a retired thing is refused by that thing's own diagnostic, which says what to write instead; K003 would only say "another version". The version is raised once, when `compose()` retires and the workbench Dialect lands, and what a record's test becomes is decided then with the whole change in view. The plan recommends this.
          (b) Bump to "0.6", and let a live harness's checker load a record at the version the record itself names (`loadPackage` takes `kitVersion`). Records stay unedited; the version check stops meaning anything inside a checker.
          (c) Bump, and edit each loaded record's manifest and hashes as on 2026-11-27. This overturns the records rule.

          What waits on it: the leaf that deletes Draw ports, and the two after it.
        criteria:
          - "Ben's ruling is recorded in project/2026-11-29-view-is-the-web-deletion-plan.md, under 'Decisions that are Ben's'"
      - title: "Decide: does the deletion wait for a view to reach its package's files?"
        ref: rule-files
        labels: [decision]
        desc: |
          The question, for Ben: Draw's `images` declaration is the only way a package's picture file (a PNG) reaches the screen today. The host decodes it and the Canvas renderer draws it. It is deleted with Draw. A view cannot take its place: a view's module is loaded from a blob URL, so it cannot fetch a file beside itself, and the snapshot it is handed holds state, params, outputs, reads and Grips, and no files (kit/page/host/main.js, `makeUrl`; project/2026-11-29-host-inventory.md, row F16). Both facts are read from the code, not tried in a browser: try them first if the answer turns on them.

          Does the deletion go ahead with that gap open?

          What is known: no example and no living fixture outside the kit's own tests declares an image with a file; the trial records that do (the draw trial's maze, the M4 game's sprites) are frozen by this plan. A workbench that will need it: Page Layout (a placed photograph, a font file), Grotesk (a `FontFace` preview), anything drawn from a sprite sheet.

          The options:
          (a) Delete now. File "a view reads its package's files" in project/backlog.md, un-parked when Page Layout, Grotesk or a sprite-drawn workbench is scheduled. The plan recommends this: nothing living loses a picture, the workbench Dialect is waiting on the deletion, and a seam designed with no client is shaped by a guess.
          (b) Design and build the seam first, then delete. It is small (a view is handed its package's declared data files, as URLs or bytes), and it is a contract an agent uses, so it needs a short draft and a blind dogfood with a leg that is not a game before it is frozen.
          (c) As (b), and also build `snapshot.kernels` (a slot's Kernel as GLSL, designed in the view contract draft and not built), so a shader language has a view on the workbench page before anything retires. Nothing regresses without it: the workbench page never showed a shader.

          What waits on it: the leaf that deletes Draw ports, where `images` goes.
        criteria:
          - "Ben's ruling is recorded in project/2026-11-29-view-is-the-web-deletion-plan.md, under 'Decisions that are Ben's'"
          - "Its consequence is filed: a dated entry in project/backlog.md with what would un-park it, or a new leaf for the draft, placed to block the leaf that deletes Draw ports"
      - title: "Stop teaching the older picture path: START.md, API.md and the glossary teach views as the one way to show a picture"
        ref: teach
        desc: |
          Why: Ben ruled on 2026-11-29 that the view is the web, and the kit's Draw lists, layers and canvas stage are being deleted (project/2026-11-29-view-is-the-web-deletion-plan.md). The pages a package author reads still teach that path first: kit/START.md says "If your Dialect offers a picture (a `Draw` output), your UI's stage can show it", and kit/API.md calls Views "a prototype, built beside the stage, the tiles and Draw". A blind agent building a language today is sent down a path that will be gone. This leaf runs first so that stops at once, before any code is deleted.

          What: kit/START.md, kit/API.md and kit/glossary.md changed so that a reader finds one way to show a picture, and never meets the old one.

          1. kit/API.md, `defineUI`: the snippet and the paragraph "The stage is one of three" lose `stage`. With no views a part is shown by its Dialect's `text(state)`.
          2. kit/API.md, "Views": the prototype sentence goes, and the section is the way a package shows a picture. `render` is taught first and the custom element is the escape hatch for Canvas, WebGL and keyed lists (Ben's ruling; the two blind render legs, project/2026-11-29-render-legs-findings.md).
          3. kit/API.md, Seams, "A picture on the wire": replaced by a short statement of what a package does instead. What crosses a wire is data (a list of boxes, outlines, a prescription), and the consumer's view draws it; several packages' pictures become one with `stack(…)` in the glue.
          4. kit/API.md, Controls: `stage.pointer` and `pointerSeam` go. What a person points at is the view's own listener, sent as a declared Control's record.
          5. kit/API.md, "Not built": say what a view cannot be handed yet (its package's files; a Kernel's GLSL), so an author does not hunt for it.
          6. kit/START.md: the one line about a Draw output. kit/glossary.md: Grip is "a draggable object on the stage" and becomes a handle a view draws.

          Already decided: placeholders, not examples (kit/START.md, "Reading the snippets"): teach syntax with `<field>`-style snippets, since made-up names get copied. kit/API.md is long: change or remove a sentence before adding a section. The tile snippet (`tiles: { … place … }`) stays as it is here, because `place` is still a required key until the leaf that shrinks tiles; do not teach a form the kit refuses.

          It must serve more than the founding examples (the DMG game, the fields shader, the data table). Read the result as the author of a sequencer's piano roll and of a page-layout page: each must find how to draw a grid of notes or a page of boxes, how a click reaches the run, and how a handle is dragged, from these pages alone.

          Seams: kit/START.md; kit/API.md lines 145 to 335 (`grep -nE "[Dd]raw|pointer|\bstage\b" kit/API.md` lists them); kit/glossary.md lines 36 and 37. Several trial harnesses copy these pages into a leg's docs and test the copy: `scripts/lens-trial/test/setup.test.js` and `scripts/camera-trial/test/setup.test.js` assert which pages a leg gets and what they link. Run `npm test` and fix a living harness's list; do not edit a recorded run.

          Out of scope: module READMEs (each cut leaf owns its own); any code; `node scripts/picture-path/sweep.js` will still list these pages for `tile layout`.

          Open, and yours: where the "what a package does instead" statement sits (Views or Seams). The blind check below is run by the integrator, not by a subagent: hand back the pages and the question.

          Risk: removing `stage` from the pages while the kit still accepts it is deliberate: unlisted, still working, until its cut. If a kit test asserts that a doc names every U code (kit/define/test/define-ui.test.js checks codes against tests, and some harness tests check codes against docs), keep the code's row and reword it.
        criteria:
          - "kit/START.md, kit/API.md and kit/glossary.md name no Draw output, no draw list, no `stage` key and no `pointerSeam`: `grep -nE 'Draw|draw list|stage:|pointerSeam' kit/START.md kit/API.md kit/glossary.md` prints only lines the report explains"
          - "A fresh Haiku agent, given only kit/START.md, kit/API.md and the pages they link, and asked 'my language draws a grid of notes a person clicks; how does my package show it and hear the click?', answers with a view and a declared Control and names no Draw output (run by the integrator; the answer is quoted in the leaf's note)"
          - "npm test and npm run typecheck pass"
      - title: "Move the fixtures and tests below the page off Draw: kit/define, kit/compose, kit/run, kit/package"
        ref: port-lower
        desc: |
          Why: the kit's older picture path (a Dialect's Draw output, the glue's layers) is being deleted (project/2026-11-29-view-is-the-web-deletion-plan.md). The deletion cannot start while tests that are not about pictures stand on fixtures that draw. Refusing the Draw seam alone breaks 60 test files, and only 18 of them are tests of the picture path (scripts/picture-path/README.md, the first fault). This leaf moves the others in kit/define, kit/compose, kit/run and kit/package, while Draw still works, so the suite is green before and after and each later cut deletes only what is about the old path.

          What: every test in those four folders that is not about Draw, layers, the pointer or a renderer profile passes with the Draw seam refused. The fixtures they share declare no Draw port, no `colors`, no `images`, no `stage: { draw }`.

          The files, from the planted faults (`node scripts/picture-path/broken.js`, in the README's records): kit/define 14 files, kit/compose 4, kit/package 3, kit/run 2. By name: kit/define's `arg-override-checks`, `arg-override-property`, `arg-override-root`, `arg-overrides`, `ref-ids-per-slot`, `ui-actions`, `ui-controls`, `ui-grips`, `ui-lower`, `ui-render-views`, `ui-views`, `define-ui`, `data-files`, `draw-vector-points`; kit/compose's `anchor`, `layout`, `page-controls`, `replan`; kit/package's `data`, `load`, `modules`; kit/run's `demand-only`, `replan`. Most fail only because a fixture they import draws: `kit/define/fixtures/controls-dialects.js` (its `synth` and `lens` Dialects each have Draw outputs), `kit/page/fixtures/lens-program.js` and `synth-program.js`. You own those three fixture files; `kit/page/fixtures/bench.js` and `controls-bench.js` are the next leaf's.

          What each kind of test becomes:
          - A test of something general that used a Draw wire as its vehicle keeps its claim on another seam. kit/compose's `anchor.test.js` (13 tests) places "a panel on a picture" through a Draw wire: an anchored edge is still used by a `stack` of views and by any point on a wire, so rewrite it on those. kit/compose's and kit/run's `replan.test.js` re-plan a wire's conversion after a rebuild: use a point or a vector.
          - A test that needs a Grip needs a view with a frame in place of `stage: { draw }` (kit/define/ui/validate.js says so today: a Grip needs a Draw stage or a framed view).
          - `kit/define/test/draw-vector-points.test.js` tests a general rule through Draw points: a vector is assignable to a read-only list of its components (issue 0AGJwU, kit/ir/types.js line 104). The rule stays. Rewrite its four tests on a state list with no Draw in them, and rename the file.
          - A case that is about the picture path itself (an image file's K019, a Draw stage's U014, a pointer's U015 and U016, a pointer waking a demand part) is left where it is and listed in your report: its cut leaf deletes it.

          Already decided: fixtures in the kit are not founding examples. The kit hardcodes no workbench's vocabulary, and a fixture declares only what its tests need. Suitable subjects that are neither the DMG game, the fields shader nor the data table: the synth and the lens already in these fixtures, a sequencer's pattern, a page of boxes. Do not write "at least what the old fixture had" into a fixture: write what each test reads.

          How to check your work: plant the first fault from scripts/picture-path/README.md (one line in kit/seam/seam.js), run the suite through the reporter, restore the file with `git checkout`. Never commit the fault.

          Seams: kit/define/fixtures/, kit/page/fixtures/lens-program.js and synth-program.js (also imported by kit/page's tests: keep their exports' names, or change the importers in the same change and tell the integrator, since the next leaf's agent edits those tests); kit/run/test/helpers.js (its `mazeStep` serves the Draw fixtures and kit/page's bench).

          Out of scope: deleting any kit code; kit/page and kit/page/host (the next two leaves); anything under scripts/.

          Open, and yours: which subject each fixture takes. Risk: a test may assert something only a Draw list could show (the order of ops, a list's max). That is a test of the picture path under another name: list it, do not port it.
        criteria:
          - "With the Draw seam refused (scripts/picture-path/README.md, fault 1), no test file under kit/define, kit/compose, kit/run or kit/package fails except those the report lists as tests of the picture path, each with the leaf that deletes it"
          - "kit/define/fixtures/ and kit/page/fixtures/lens-program.js declare no Draw port, colors, images or stage: `node scripts/picture-path/sweep.js --refs` lists none of them for the group `draw`"
          - "The vector-as-list rule (0AGJwU) has a test that names no Draw, and the report quotes its title"
          - "npm test and npm run typecheck pass with no fault planted; the test count before and after is in the report (node --test with scripts/picture-path/tests-by-file.js)"
      - title: "Move kit/page's fixtures and tests off Draw and the pointer"
        ref: port-page
        desc: |
          Why: the kit's older picture path is being deleted (project/2026-11-29-view-is-the-web-deletion-plan.md), and the first cut is the page's canvas. kit/page's tests cannot survive that cut as they are: nearly all of them build `bench()`, a composition whose shown part layers a maze's Draw list under a HUD (kit/page/fixtures/bench.js), or `lensPage()`, a lens shown as a layer whose stage takes the pointer (kit/page/fixtures/controls-bench.js). Most of those tests are about something else: keys and Controls, stamping, write-back, Grips, presets, the clock. This leaf moves them onto a composition that draws nothing through the kit, while Draw still works.

          What: `bench()` and the controls bench build compositions with no Draw port, no layer and no pointer input. Every kit/page test that is not about drawing, the pointer, an image source, a profile or a layer passes on them. `createPage` still takes a canvas context here; the next cut removes it.

          The files (`node scripts/picture-path/broken.js`, in scripts/picture-path/README.md): `actions`, `control-commit`, `controls-scoped`, `controls-to`, `grip-cancel`, `grips`, `page`, `tail-call-site`, `writeback` under kit/page/test, 75 tests. `page.test.js` mixes both kinds: its 16 titles include keys, frames, H004 and status (keep, on the new bench) and the draw-time profile check, image decoding, H002 and H003 and a shown layer (leave, list in your report; the cut deletes them).

          Grips are the part with a design in it. Today `page.grips()` gives each Grip's point "in the shown frame", reached through a layer's edge (kit/page/grip-desk.js, `edgeOf`), and `page.grab(ref, point)` takes a point of the shown frame. With views there is no shown frame: a view is handed its part's Grips in the view's own frame and sends `wb-grip` with a point in that frame (kit/page/host/session.js, `viewGrip` and `gripEdge`). Port the Grip tests onto a part whose UI declares a framed view, and keep kit/page's functions as they are: the cut after this one simplifies them.

          Already decided: a pointer is a Control (the view contract draft, "What a view sends"): where a test logs a `pointer` input to say "a person did something here", it logs a declared Control's record. A fixture is not a founding example: the bench's walker with its own declared D-pad is fine as one part, and beside it use a subject that is not a game (a sequencer's pattern with a triggers Control and a number Control; the controls bench already has a board of marks). The kit hardcodes no workbench's vocabulary, so nothing in kit/page may come to depend on the fixture's shape.

          Seams: kit/page/fixtures/bench.js and controls-bench.js are yours. `bench()` is also called by kit/compose/test/clock.test.js, kit/define/test/arg-override-checks.test.js and arg-override-root.test.js, kit/run/test/clock.test.js, draw-restore, draw, files, layer, layers-max, pointer, kit/page/host/test/editor.test.js and scripts/feasibility/K4CaKm-rate.bench.js (`grep -rlE "\bbench\(" --include='*.js' kit scripts`). The kit/run tests among them that are about Draw lists and layers must keep working until their cut: give them the old composition under another name in the fixture (it is deleted at that cut), or leave `bench({ layered })` alone and add the new bench beside it. Say which in your report.

          Out of scope: `createPage`'s signature and any kit code; kit/page/host's tests (the next leaf); the three test files that go whole (`pointer`, `layer`, `resize`).

          Risk: `fakeContext()` records canvas calls and some general tests assert on them as a way to see that a frame ran. Assert on the run's time or the log instead.
        criteria:
          - "With the Draw seam refused (scripts/picture-path/README.md, fault 1), the only failing test files under kit/page/test are pointer, layer and resize, plus the cases of page.test.js the report lists as the picture path's"
          - "The new bench and controls bench declare no Draw port, layer or pointer input, and the report says what each part is and why it is not a founding example"
          - "A Grip's preview, commit, cancel and write-back are each tested on a part whose UI declares a framed view and no stage (the report names the tests)"
          - "npm test and npm run typecheck pass with no fault planted"
      - title: "Rewrite the example workbenches and the host's demo on views, and move the host's tests onto them"
        ref: port-examples
        desc: |
          Why: the kit's older picture path is being deleted (project/2026-11-29-view-is-the-web-deletion-plan.md). Two things a newcomer meets first still use it: `examples/lens` (a Draw stage that takes the pointer) and the host README's first URL, the "playable demo", which is the draw trial's recorded hand-in plus a pad wire (scripts/draw-trial/massaged/2026-11-26-compose/playable.js). Seven of the host's test files load one or the other. Example workbenches are sketches, not oracles: their code is rewritten to fit the kit's rules, with no exception kept for them. A trial's record is the opposite: it is evidence and is not edited. So the examples are rewritten, the record is left alone, and the host stops depending on it.

          What:
          1. `examples/lens` is a package whose picture is a view. Its bench is a `render` view with a frame; its Grips (a rim drags the radius, a center the position) are handles in the markup; the pointer count it kept as a demonstration becomes a declared Control or goes. It loads on the host page and its Grips write back into the Program's text, as now.
          2. A new example under `examples/` replaces the playable demo: three packages whose views are shown as one `stack`, played with keys through declared Controls. It is a sketch of "several packages' pictures as one", the case layers existed for. Write it fresh for views; do not port the record's Draw builders op by op. It may be a game. It must not be the only stacked example a reader finds: `examples/views` and `examples/render` (neither a founding example) stay, and kit/page/host/README.md's first URL becomes one of those two, with the new example named after it.
          3. The host's tests load living examples and fixtures, never a trial's record. Today: `load.test.js`, `session.test.js`, `sources.test.js`, `tests.test.js` and `ui-eval.test.js` read `scripts/draw-trial/massaged/2026-11-26-compose`; `session-text.test.js` and `session-stage.test.js` read `examples/lens`; `editor.test.js` builds kit/page's bench (`grep -rnE "draw-trial|examples/lens" kit/page/host/test`). Outside the files that go whole, 7 host test files holding 59 tests break when the Draw seam or a UI's stage is refused (scripts/picture-path/README.md): those six and `editor.test.js`, less `session-stage.test.js`.
          4. `session-stage.test.js` goes at the next cut, and three of its six tests are about Grips over the canvas. Two are general and must be kept on a view first: "Apply of a text that changes the composition's parts reloads it as a new run" and `yJU9zy` (a second and a third Grip release each write back). Its custom element stage test stays until the leaf that retires `stage`.
          5. `scripts/override-bench/bench.js` times rebuilds on the playable demo and on a Draw-era Lens run. Point its list at living examples; its README's recorded figures stay as records, with a dated line saying which workbenches they were measured on.

          Already decided: `render` first, a custom element only for what markup cannot say (Ben, 2026-11-29). The frame rule: a frame fixes where a point lands and nothing else; text, strokes and handles are CSS pixels (kit/API.md, "The frame rule, by hand"). A view decides nothing: geometry worth testing is in state or a checked read. kit/page/host's render check and generated fuzzer run on any workbench with a render view (kit/page/host/README.md, "The render check at load", "The generated fuzzer"): the new examples must pass both.

          Seams: examples/; kit/page/host/test/ and kit/page/host/fixtures/render-fixture.js; kit/page/host/README.md's opening; scripts/override-bench. tsconfig.json excludes `examples/lens`, `examples/views` and `examples/render` from the typecheck: add a new example's folder there if its files are package files. A package's manifest lists its files' hashes: `node scripts/pkg/hash.js <dir>` after every edit.

          Out of scope: any kit code. If an example cannot be written because a view lacks something (its package's image file is the known case: project/2026-11-29-view-is-the-web-deletion-plan.md, "The gap"), draw without it and report the lack; do not add to the kit.

          Open, and yours: the new example's name and subject. Risk: nobody has dragged a real held pointer on a render view's Grip in a browser (the session 13 handoff, "Never checked in a browser by anyone"). Look at each example in a browser and say what you saw; a clean render check proves the markup, not the picture.
        criteria:
          - "examples/lens declares no Draw port, pointer input or stage, loads clean on the host page, and a Grip's release writes the literal back (a host test, named in the report)"
          - "A new example shows three packages' views as one stack, played with keys; the render check and a seeded run of the generated fuzzer are clean on it (a host test)"
          - "No file under kit/page/host/test reads scripts/draw-trial: `grep -rn 'draw-trial' kit/page/host/test` prints nothing"
          - "With the Draw seam refused (scripts/picture-path/README.md, fault 1), the only failing files under kit/page/host/test are those the report lists as the canvas stage's own"
          - "Each rewritten or new example was opened in a browser, and the report has a screenshot's path and what was dragged or pressed"
          - "npm test and npm run typecheck pass"
      - title: "Freeze the trial harnesses whose subject is the older picture path"
        ref: freeze-harnesses
        desc: |
          Why: the kit's Draw lists, layers and canvas stage are being deleted (project/2026-11-29-view-is-the-web-deletion-plan.md). Three trial harnesses under scripts/ exist to test agents on exactly that: the draw trial, the M4 trial (a game with a layer and a HUD) and the Lens trial's first mode. Their recorded runs are point-in-time evidence and are not edited. But their tests run in `npm test` against the live kit and their checkers are typechecked (tsconfig.json includes `scripts/**/*.js`), so the first cut would turn them red. This leaf stops them cleanly first.

          What: after it, no test and no checker under scripts/ needs the kit's picture path, every record is byte for byte what it was, and each frozen harness says in its README how to run it again.

          Already decided (the view contract draft, "Follows from the retirement"; the spike's ruling 7): records stay records, and the tests among them that run against the live kit are retired with a dated note in each harness README. This departs from 2026-11-27, when records a test loaded were edited for declared Controls (scripts/m4-trial/README.md, "Massage for declared Controls"): do not do that here. A record is everything under a harness's `runs/` and `massaged/` folders. A harness's fixtures, checker and tests are tools, not records.

          Per harness (the files that break are measured: scripts/picture-path/README.md, faults 1 and 2):
          - scripts/draw-trial: frozen. `test/accept.test.js` (it imports kit/draw and kit/run's `pageView`) retires, and so do the cases of `test/legs.test.js` that load a package through the live kit. Its checker emulates draw lists itself (`checker/ops.js`, `builders.js`, `render.js`) and imports nothing of kit/draw: those tests pass today with the Draw seam refused, and may stay as tests of the frozen tool, or go with the rest. Your call; say which.
          - scripts/m4-trial: frozen. `test/check.test.js`, `test/layer.test.js`, `tests-dogfood/test/`, and `checker/layer-leg.js` (it calls `pageView`). `test/layer.test.js` also asserts that a leg's copy of kit/compose's README lacks the Layers heading; kit/compose/README.md's Traps names that test, and the Trap goes when the test does.
          - scripts/lens-trial: three modes. The first (`fixtures/leg`, a Draw stage) is frozen: retire its cases in `test/check.test.js` and `test/view.test.js`. The `view` and `render` modes stay live: `node scripts/lens-trial/check.js --mode render <run>` is how today's render records were rechecked twice (project/2026-11-29-render-legs-findings.md).
          - scripts/pkg-trial: `test/tests-leg.test.js` (4 tests) copies the draw trial's massaged maze (a record with a Draw output) and gives it tests. Retire it, or give it a living package to copy; yours. The rest of the harness stays live until the leaf that retires a UI's `stage`.

          A frozen harness's README gets one dated block at its top: frozen on this date, by this plan; the last commit at which its tests passed; `git checkout <that commit>` to run it again; which tests and checker files were removed. Its `run.sh` and docs are left as they are. Add each frozen harness's folder to `RECORD` in scripts/picture-path/sweep.js in the same change, so the sweep stops counting it.

          Seams: scripts/draw-trial, scripts/m4-trial, scripts/lens-trial, scripts/pkg-trial; kit/compose/README.md's Traps (one line); scripts/picture-path/sweep.js. Do not touch scripts/seams-trial, scripts/ui-trial or scripts/controls-dogfood: they fail only when a UI's `stage` is refused, and their leaf comes later.

          Out of scope: any kit code; editing any file under a `runs/` or `massaged/` folder (check with `git status --porcelain scripts/*/runs scripts/*/massaged` before you hand back: it must print nothing).

          Risk: a harness whose test is retired is no longer checked by anything. That is the ruling's price; make the README's commit exact, since it is the only way back. Open, and yours: whether a frozen harness's remaining tests are worth their seconds in the suite (the budget is 30 s).
        criteria:
          - "With the Draw seam refused (scripts/picture-path/README.md, fault 1), no test file under scripts/ fails"
          - "`git status --porcelain scripts/*/runs scripts/*/massaged` prints nothing, and the report quotes it"
          - "Each frozen harness's README opens with a dated block naming the last passing commit and what was removed; the report lists the retired tests by file with their count (scripts/picture-path/tests-by-file.js, before and after)"
          - "node scripts/lens-trial/check.js --mode render scripts/lens-trial/runs/2026-11-29-render-sonnet still prints no violations"
          - "npm test and npm run typecheck pass"
      - title: "Delete the canvas stage, the pointer and the navigator from kit/page and its host"
        ref: cut-page
        blockedBy: [port-page, port-examples, freeze-harnesses]
        desc: |
          Why: Ben ruled on 2026-11-29 that the view is the web, and that the kit's picture vocabulary retires (project/2026-11-29-view-contract-draft.md, Rulings 1 and 6). This is the first of three cuts that delete it (project/2026-11-29-view-is-the-web-deletion-plan.md), and it starts at the consumer's end: the page that draws. Nothing below the page changes here, so nothing below it can break. The fixtures, the examples and the host's tests were moved off Draw by the three leaves before this one, so what is left to delete is code and the tests that are about that code.

          What: a workbench page with no canvas of the kit's own. `createPage` takes no canvas context and no image decoder, draws nothing, routes no pointer and has no zoom or pan. The host has no stage canvas, no bezel sized for one, no Fit button, no Profile menu and no `profile` query key. A part with views is shown by its layout of views; a part with none by its Dialect's `text(state)` (and, until the leaf that retires it, by a UI's custom element `stage`).

          Retire whole (`node scripts/picture-path/sweep.js` gives the lines): kit/page/pointer.js and sources.js with kit/page/test's `pointer`, `layer` and `resize`; kit/page/host's viewport.js, stage-wiring.js, stage-scale.js and layout.js (`layoutOf`, which the page never called: project/2026-11-29-host-inventory.md, "Not on the page") with the host tests `viewport`, `stage-scale`, `layout`, and the canvas cases of `session-stage`.

          Cut out of files that stay:
          - kit/page/page.js: `draw()`, the viewport, `pageView`, the box and `size`, the profile check and H001, H002, H003 and H010, the pointer block and `hits`, `toStage`, `fromStage`, `setView`, the `pointer` cancel on blur, the decoder. The frame loop keeps the run's half.
          - kit/page/grip-desk.js: the edge through a shown layer. A Grip's point is in its part's frame, and `grab` takes a point of that frame.
          - kit/page/host/session.js: `grips()`, `grab()` in canvas pixels, `setView`, `fit`, the `context` option, `gripEdge`; `shapeOf` and `userParts` stop reading `layer`. main.js: `fit()`, the canvas, `wireStage`, the navigator, the profile through `input`; `textStage` loses its canvas branch. load.js: the `profile` parameter that six functions pass along. view-check.js and view-fuzz.js: the do-nothing canvas context of `headless`. index.html and host.css: the canvas, the bezel's canvas rules, the Grip layer, the Fit button, the Profile menu.
          - The status line's "<part>.<port>: <n> ops".

          Already decided: zoom and pan are a view's own, and the navigator retires (Ben: "That sounds good"). Hit tests are the browser's. The Game Boy profile's draw-time check is lost until a device package is built (project/backlog.md, 2026-11-29, "a device package"). The host draws no Grip handle: the view does, from its snapshot's `grips`, and sends `wb-grip`. The value math, the range, the preview and the write-back stay the host's (kit/page/grips.js and writeback.js are kept).

          Tests first, as the repo's rule is: before deleting, write the tests that say what must still work with no canvas (a session with no `context` plays frames, takes a key, previews and commits a view's Grip, scrubs) and watch them fail on `createPage`'s missing context. A test that was green before the cut tests nothing new: say so in your report rather than counting it.

          Seams: kit/page and kit/page/host only. About 18 test files pass `context: fakeContext()` to `createPage` or `createSession` (`grep -rlE "fakeContext|context:" --include='*.js' kit scripts`): remove the argument and the helper. scripts/lens-trial/checker/env.js, scripts/m4-trial/checker/env.js and scripts/workbench-dialect-spike/run.js pass one too: an option the page no longer reads is harmless there, so leave frozen tools alone and fix a live one only if the typecheck asks. kit/run still exports `pageView` and still builds lists after this leaf: do not reach into kit/run.

          Docs: kit/page/README.md (its title is "a composed run on a canvas") and kit/page/host/README.md lose the canvas, the pointer, image sources, the H codes above, zoom and pan and the Profile menu; say in "Known limits" what a view cannot be handed. Keep kit/page/codes.js's key list and the test that pins it (kit/page/test/page.test.js line 37) in step: a retired code's number is not reused.

          It must serve more than the founding examples: after this cut, check by eye that `examples/views` and `examples/render` (neither is one) look and play as before, and that a part with no view shows its text.

          Out of scope: kit/run, kit/compose, kit/define, kit/seam, kit/draw; a UI's custom element `stage` (kept until its own leaf); making the generated views `params`, `readouts`, `traces` and `state` real (they show a note today: kit/page/host/README.md, "Views"; that is the environment's work, stage 5 of the workbench language plan).

          Risk: `createSession` throws when a workbench did not build, and `createPage` throws without a frame source; neither changes here. `session.install` compares two compositions by a list of fields that includes each part's `layer` (the host inventory's D40, a known bug in that list): removing `layer` from it must not widen the bug. Open, and yours: whether `page.status()` keeps a `view` key at all.
        criteria:
          - "`node scripts/picture-path/sweep.js --refs` lists no file under kit/page for the groups `canvas stage`, `pointer` and `profile`, and its 'Retire whole' rows for kit/page and kit/page/host read 0 files"
          - "A session made with no canvas context plays frames, takes a key, previews and commits a view's Grip and scrubs: tests in kit/page/host/test, each seen red before the cut (the report says which were)"
          - "kit/page/host/index.html holds no canvas, Fit button or Profile menu, and the page was opened in a browser on examples/views, examples/render and a part with no view (screenshots' paths in the report)"
          - "kit/page/README.md and kit/page/host/README.md describe the page with no canvas; `grep -n -iE 'canvas|pointer|profile' kit/page/README.md kit/page/host/README.md` prints only lines the report explains"
          - "npm test and npm run typecheck pass; the tests removed, by file, are in the report (scripts/picture-path/tests-by-file.js before and after)"
      - title: "Delete draw lists, layers and the pointer input from kit/run and kit/compose"
        ref: cut-run
        blockedBy: [cut-page, port-lower]
        desc: |
          Why: the second of three cuts that delete the kit's older picture path (project/2026-11-29-view-is-the-web-deletion-plan.md; Ben's ruling of 2026-11-29: no kit picture vocabulary, so Draw, layers, profiles and hit tests retire). The page stopped drawing in the cut before this one. Now the run stops building draw lists nobody shows, and the glue stops offering layers. The two modules go together because they share one thing, the composed record: kit/compose writes its picture fields and kit/run reads them, and one owner should change both ends.

          What:
          - kit/run builds no draw list. A part's committed state has no `draws` beside it; a rewind rebuilds nothing; a wire carries values and Events only. The input log's kinds are `control`, `param`, `rebuild`, `frame` and `in`: `pointer` is gone (the view contract draft, seam rule 5). `pageView` is no longer exported.
          - kit/compose has no `layer(…)`, no `.show(<output>, <output>, …)` shorthand, no shown Draw output, no renderer profile. `.show(<part>)` and `.show(<layout>)` stay. The composed record has no part entry with a `layer` field, no `pointer` on a part, no `view` and no `profile`.

          Retire whole (`node scripts/picture-path/sweep.js`): kit/run/draw.js and layers.js with kit/run/test's `draw`, `draw-chain`, `draw-restore`, `layer`, `layers-max` and `pointer`; kit/compose/draw.js and layer.js with kit/compose/test's `draw` and `layer`.

          Cut out of files that stay (the sweep's `--refs` lists every line): in kit/run, scheduler.js (the `pointers` map, `checkedPointer`, `commitState`'s draws, `layerNow`, the layer branches of `snapshot` and `state`), part.js (`drawAfter`, `redraw`, the `draws`, `drawValues` and `drawParams` fields, which a checkpoint copies), compile.js (`drawReader`, the compiled draw layers and their helpers), wires.js, carry.js (`convertDraw`), replan.js, param-wires.js, outside.js and delivery.js (a pointer queue's coalescing of moves), log.js, codes.js (N011 and N013's wording). In kit/compose, analyze.js (`withDrawMaxes`, `shownDraw`, the layer registration and planning, `pointerOf`, the layer branch of the record's parts), compose.js (`.show`'s shorthand, the `profile` option and the record's typedef), codes.js (S401 to S404, and S101 and S111's layer wording), index.js (`layer`), replan.js and edges.js (a `draw` conversion kind, and `noPathFix`'s advice for "a picture onto a picture", which a stack still needs in other words).

          Already decided: what crosses a seam between packages is data, never a picture; several packages' pictures become one as stacked views, placed by the frame graph kit/compose already has (kit/compose/layout.js, `stackPlan`, kept). Frames, edges and anchors stay: a stack and every point, vector and quantity on a wire use them. A log recorded earlier that holds a `pointer` input no longer replays, with no compatibility switch: the repo holds none outside kit/run's own tests (`grep -rlE '"kind": *"pointer"|kind: *"pointer"' kit examples scripts`), which is the precedent of 2026-11-29 for old demand-only logs.

          Tests first: write the refusals before the cut and watch them fail. A hand-edited record with a `layer` part or a `pointer` input in its log is refused with a code and a sentence (N007 is the run's code for a record kit/compose would not have built; choose the input's code from kit/run/codes.js and say which); `layer` is not exported; `.show` given two outputs is S102 with a fix that says `stack(…)` of views. Each of those also asserts what must still work beside it.

          Seams: kit/run and kit/compose. kit/define still lowers Draw ports after this leaf and hands them over as `seams.draws`: ignore the field, do not reach into kit/define. kit/page/host/session.js reads a snapshot's outputs and skips a `draw` seam: leave that line for the next cut. scripts/workbench-dialect-spike elaborates onto kit/compose's builder: run `node scripts/workbench-dialect-spike/run.js` and report what it says; it is a spike's record, not yours to repair.

          Docs: kit/run/README.md (the API table, "What a step is handed", Invariants, the `in` input section, Codes) and kit/compose/README.md. The compose README's "Layers" section goes whole; "An anchored edge" keeps its rules and loses its HUD-over-a-layer examples for a stack of views; "The composed record" loses the fields above. kit/docs/codes.md if it names a retired code.

          It must serve more than the founding examples: the anchored edge's worked example becomes a label stacked on a chart or a playhead on a piano roll, not a HUD on a game, and the README's snippets use placeholders, not example names.

          Out of scope: kit/define, kit/seam, kit/draw (the next cut: a Dialect may still declare a Draw port after this leaf, and nothing will build or show it); `compose()` itself, which retires with the workbench Dialect (leaf G6DvDO).

          Risk: `draws` is threaded through the checkpoint and the rewind (part.js, `PART_FIELDS`), which is the replay's core: run kit/run's whole suite and the prerelease file that replays long seeded runs if one names kit/run. A `demand` part is woken by a changed value input; a Draw input was one such, and its removal must not change when a value wakes a part. Open, and yours: whether N013 keeps its number for the Control half alone.
        criteria:
          - "`node scripts/picture-path/sweep.js --refs` lists no file under kit/run or kit/compose for the groups `draw`, `layers`, `pointer` and `profile` (READMEs included), and its 'Retire whole' rows for kit/run and kit/compose read 0 files"
          - "A record with a layer part, a log with a pointer input, an import of `layer`, and `.show` of two outputs are each refused with a code and a fix: tests seen red before the cut"
          - "The input log's kinds are exactly control, param, rebuild, frame and in (a test on kit/run/log.js's INPUT_KINDS)"
          - "examples/views and examples/render compose records equal to those before the cut, the picture fields aside (a test, or a diff in the report)"
          - "npm test and npm run typecheck pass; the tests removed, by file, are in the report"
      - title: "Delete Draw ports, the Draw seam and kit/draw"
        ref: cut-define
        blockedBy: [cut-run, rule-version, rule-files]
        desc: |
          Why: the last of three cuts that delete the kit's older picture path (project/2026-11-29-view-is-the-web-deletion-plan.md; Ben's ruling of 2026-11-29: no kit picture vocabulary). The page no longer draws and the run no longer builds lists. What is left is the producer's end: a Dialect can still declare a Draw output, and `kit/draw` still holds the op table, the builders, the Canvas renderer, the hit tests and the Game Boy profile. When this leaf lands, the path is gone, and the workbench Dialect (leaf G6DvDO, where `compose()` retires) may start.

          What: a Dialect declares no picture. `ports.out.<port>` and `ports.in.<port>` take value and Event seams; `colors` and `images` are not Dialect keys; a UI's `stage: { draw, pointer }` and a tile's `{ kind: "view", draw }` are refused; `Draw<max>@<frame>` is not a seam; `kit/draw` does not exist.

          Retire whole (`node scripts/picture-path/sweep.js`): the folder kit/draw (10 code files, 9 test files, its README and fixture); kit/define/draw-lower.js and draw-ports.js with kit/define/test's `draw-lower`, `draw-ports` and `ui-draw-stage`; kit/seam/test/draw.test.js.

          Cut out of files that stay:
          - kit/define: ports.js (`SEAM_KEYS`' `colors` and `images`, the Draw branches of an output and an input), port-lower.js and lower.js (`lowerDraws`, `seams.draws`, `drawHelpers`), data-files.js (an image's `file`), define.d.ts, ui.js (an output's `draw` flag), ui/validate.js (`drawStage`, `pointer`, the `view` tile kind, a Grip's "needs a Draw stage": a Grip needs a view with a frame), ui/controls.js and index.js (`pointerSeam`), codes.js (U014, U015, U016 and U018's wording, D034's).
          - kit/seam: seam.js (the `draw` kind: its parse, print, `frameOf`, the local-type pairing, the comparison and its S204 half) and frames.js's typedef.
          - kit/package: data.js (the `image` kind of a data file, K019, and the PNG halves of K017 and K018), tests.js (`isValue`), the README's "Data files".
          - kit/run/compile.js and kit/page/host/session.js: the last lines that skip a `draw` seam.
          - Four comment lines that explain a general rule by a draw list: kit/ir/types.js line 104, kit/ir/verify.js line 617, kit/lower/expr.js lines 770 and 935. Reword them; the rules stay.

          Already decided:
          - The two decisions this leaf waits on. Whether `KIT_VERSION` rises is Ben's (the leaf "Decide: does deleting Draw ports and a UI's stage raise KIT_VERSION?"): read the ruling in project/2026-11-29-view-is-the-web-deletion-plan.md before touching kit/define/version.js, and do exactly what it says. Whether `images` may go before a view can read its package's files is Ben's too (the leaf "Decide: does the deletion wait for a view to reach its package's files?"): if the ruling is to wait, `images`, kit/page's decoding and K019 are not yours until that work lands, and you say so in your report.
          - The rule that a vector is assignable to a read-only list of its components (issue 0AGJwU) was made for Draw points and stays: it is general. Its test was rewritten without Draw by an earlier leaf.
          - The Game Boy profile's checks (S401, J040 to J044) are lost until a device package is built: project/backlog.md, 2026-11-29, "a device package", already says so.
          - J is a letter reserved for the kit's codes (kit/define's `RESERVED_LETTERS`). A retired code's number is not reused; whether the letter stays reserved is yours to settle, and say which.

          A retired word should teach. Frozen records in this repo still show Draw ports and stages, and an agent that copies one will write them. Tests first, each seen red: a port whose seam is `Draw<…>@…`, a Dialect with `colors` or `images`, and `stage: { draw }` are each refused with a code and a tip that says what to write instead (a view: `views: { <view>: { render: "./<file>.js" } }`), in the kit's placeholder style, and each test also builds the same Dialect or UI without the retired key. Keep the tips to one sentence: the kit keeps no vocabulary for what it deleted.

          Seams: kit/define, kit/seam, kit/package, kit/draw. Two living harnesses copy `draw/README.md` into a leg's docs: scripts/lens-trial/run.sh line 49 and scripts/camera-trial/run.sh line 41; drop it from their lists (and from the lists their `test/setup.test.js` assert). scripts/m4-trial's run scripts name it too and are frozen: leave them. kit/test/layering.test.js and kit/test/browser-safe.test.js walk the kit's folders: run them. tsconfig.json needs no change for a deleted folder.

          Docs: kit/define/README.md (Seams; `defineUI`; "Where the build departs from the draft"; "Not built"), kit/seam/README.md ("Seam types"), kit/package/README.md ("Data files", Codes), kit/docs/codes.md (the J row, if it has one). kit/API.md and kit/START.md were changed by an earlier leaf: check that no link to `draw/README.md` is left anywhere (`grep -rn "draw/README" kit README.md AGENTS.md`).

          It must serve more than the founding examples: the refusals' tips and every README snippet are written for an author of any language (a sequencer, a page-layout tool), in placeholders, and name no game.

          Out of scope: a UI's custom element `stage` and the tiles' `place`, `row` and `col` (the two leaves after this one); `compose()`.

          Risk: `images` also feeds kit/package's check that a declared file exists and is the declared size; a package's other data files (`files: { <name>: { kind: "text" | "json" | "csv" } }`) must load exactly as before. kit/define's lowering of a port's `from` lambda shares code with the Draw builders' lowering (port-lower.js): a value output must lower to the same Kernel before and after (compare `printKernel` on one fixture).
        criteria:
          - "The folder kit/draw does not exist, and `node scripts/picture-path/sweep.js` reads 0 files in every 'Retire whole' row"
          - "`node scripts/picture-path/sweep.js --refs` lists no file for the groups `draw`, `layers`, `profile`, `canvas stage` and `pointer` except those the report explains one by one (a refusal's tip, a frozen harness not yet in RECORD)"
          - "A Draw seam, a Dialect's colors or images, and stage: { draw } are each refused with a code and a tip that names a view: tests seen red before the cut, each also building the declaration without the retired key"
          - "A value output's Kernel prints the same before and after on one fixture (the report shows both, or a test pins it)"
          - "kit/define/version.js is what the version ruling says, and the report quotes the ruling"
          - "node scripts/lens-trial/check.js --mode render scripts/lens-trial/runs/2026-11-29-render-sonnet prints no violations, or the report says which ruling made it stop loading"
          - "npm test and npm run typecheck pass; the tests removed, by file, are in the report"
      - title: "Retire a UI's custom element stage: views are the one way to show an element"
        ref: cut-stage
        blockedBy: [cut-define]
        desc: |
          Why: the kit has two ways for a package to show a web element. The older one is `stage: { element, module }` in `defineUI`: one custom element a page, handed `state`, `params` and `text` as properties ten times a second, with three events. The newer one is `views`: any number of them, each handed a frozen snapshot when the shown instant changes, with four events, placed by a layout, checked and fuzzed. The view contract says "`views` replaces `stage`" (project/2026-11-29-view-contract-draft.md, "Declaring views"; Rulings 2), and the repo's standing preference is to retire a mechanism when a new one covers it rather than keep both. The Draw form of `stage` went with Draw; this leaf retires what is left of the key. It is not part of the picture path, and the workbench Dialect (leaf G6DvDO) does not wait on it.

          What: `defineUI` refuses `stage` with a code and a tip that says how to declare the same element as a view (`views: { <view>: { element: "<package>-<tag>", module: "./<file>.js" } }`). The host has one feed and one event route: `textStage` in kit/page/host/main.js shrinks to the text view, and the session's `element(type, detail)` route and element-events.js's "a stage's event is the shown part's" branch go (project/2026-11-29-host-inventory.md, rows D35, D49 and D50, describe them).

          What changes for an author, to say in the tip and in kit/define/README.md: a view's element gets one `snapshot` property, not three properties, and its `wb-control` reaches only its own part's Controls (kit/page/host/README.md, "The four events"). A stage could send any page Control.

          The reach is wide and mostly outside the kit, in fixtures of older harnesses (scripts/picture-path/README.md, fault 2: 36 test files fail when `stage` is refused, about half of them for this form alone):
          - Live harnesses, whose subject remains: scripts/pkg-trial and scripts/seams-trial. Their fixtures' `particles.ui.js` declares a custom element stage: make it a view (and rehash the manifest: `node scripts/pkg/hash.js <dir>`). A test that loads a recorded run which declares a stage retires, with a dated note in the harness README; a record is never edited (everything under `runs/` and `massaged/`).
          - Frozen by this leaf, because the stage and tile UI draft is their subject: scripts/ui-trial (53 tests in `test/check.test.js`) and scripts/controls-dogfood (a paper checker; its tests pass with `stage` refused, so only its README needs the note). Freeze them as the leaf "Freeze the trial harnesses whose subject is the older picture path" did the others: a dated block at the README's top with the last passing commit, and the folder added to `RECORD` in scripts/picture-path/sweep.js.
          - In the kit: kit/define/test's `define-ui`, `ui-lower`, `ui-controls`, `ui-views`, `ui-grips`; kit/package/test's `load`, `modules`, `paths`, `view-modules` (a package's `modules` must list "every custom element on its stage, in its tiles and of its views": kit/package/elements.js); kit/compose/test's `layout` and `page-controls`; the host's `session-stage.test.js`, whose last case this is; scripts/feasibility/K4CaKm-growth.bench.js.

          Already decided: the version question was ruled for the whole deletion (project/2026-11-29-view-is-the-web-deletion-plan.md, "Decisions that are Ben's", 1): follow it here too.

          It must serve more than the founding examples: the tip and the README are written for any package with a face of its own (an FM synth's plugin face is the view contract's case), in placeholders.

          Seams: kit/define/ui/validate.js (`TOP`, the stage block), kit/define/define.d.ts, kit/define/codes.js (U012 and U014's wording); kit/compose/layout.js (`partLayout` says "the part is shown as before" when a UI has no views); kit/page/host/main.js, session.js, element-events.js; kit/package/elements.js. kit/API.md stopped teaching `stage` in an earlier leaf.

          Out of scope: the tiles' `place`, `row` and `col` (the next leaf, in the same file: do not start it here).

          Risk: this is the leaf most likely to be bigger than it looks, because every old harness has a particles fixture with a stage. If a live harness's tests cannot be kept by changing a fixture alone, freeze that harness instead and say so; do not edit a record to keep a test.
        criteria:
          - "defineUI refuses `stage` with a code and a tip that writes the same element as a view: a test seen red first, which also builds the UI with the view"
          - "`node scripts/picture-path/sweep.js --refs` lists no file for the group `UI stage` except those the report explains"
          - "kit/page/host has one route for an element's events: `grep -n 'element(' kit/page/host/session.js kit/page/host/main.js` shows no stage route, and kit/page/host/README.md says so"
          - "`git status --porcelain scripts/*/runs scripts/*/massaged` prints nothing; each harness frozen or changed here has a dated README block"
          - "npm test and npm run typecheck pass; the tests removed, by file, are in the report"
      - title: "Shrink tiles to readouts: place, row, col and the kinds nothing renders retire"
        ref: cut-tiles
        blockedBy: [cut-stage]
        desc: |
          Why: Ben's ruling of 2026-11-29 on the view contract changed the M4 UI decision: "the tile DSL shrinks to readouts with one layout for placement" (project/2026-11-29-view-contract-draft.md, Rulings 2, and "Generated views and readouts"). A tile today must carry `place: { splitLeft: "stage" }` or the like: a position against a named view. Nothing has ever read it: the host's only consumer, `layoutOf`, was never called by the page (project/2026-11-29-host-inventory.md, "Not on the page") and was deleted with the canvas stage. And "stage", the view most tiles are placed against, no longer exists. Four component kinds (`control`, `param`, `action`, `view`) are accepted by `defineUI` and rendered by nothing (the view inventory's probe: "unknown component kind 'view'"). So an author must write a key that does nothing, naming a thing that is gone. It is not part of the picture path, and the workbench Dialect (leaf G6DvDO) does not wait on it.

          What: a tile is `{ title, body }`, and its body holds readouts: `stat`, `check`, `table`, `plot`, `runs`, `text`. `place` is refused with a tip that says where placement lives now (a `layout` of views: `tabs`, `split`, `stack`). `row` and `col` retire (layout is the layout's). `control`, `param` and `action` as component kinds retire: a Control is declared in `controls` and shown by the generated controls view or by a view. The `view` kind went with Draw.

          The page shows tiles exactly where it does today: in each part's panel. Making `readouts`, `params`, `traces` and `state` into generated views a layout can place is not this leaf: those four show a note when placed (kit/page/host/README.md, "Views"), and what they become is the environment's question (the workbench language plan's stage 5: tools as parts).

          The reach (`node scripts/picture-path/sweep.js --refs`, the group `tile layout`: 20 code files, 19 test files and 7 docs at aac1c0c, counting harness fixtures as code): kit/define/ui/validate.js (`VIEWS`, `DIRECTIONS`, `KINDS`, `place`, the cycle check, `local`), ui/compile.js, kit/page/host/views.js (`componentView`'s `row` and `col`) and ui-eval.js (`shownTiles`' `place`); every fixture and test that declares a tile, where the change is to delete a `place:` key; kit/API.md's `defineUI` snippet and kit/define/README.md's tile table. No fault was planted for this group, so the sweep's list is the only evidence of the reach: plant one first (refuse `place` in validate.js's `tile`) and run `node scripts/picture-path/broken.js` to see it.

          Already decided: annotations on the generated views (`annotate: { traces, params }`) stay. A 220 by 44 canvas chart "becomes an inline SVG" in the draft: that is a rendering change in kit/page/host/views.js, small, and yours to take or leave; say which. The version question was ruled for the whole deletion: follow it.

          It must serve more than the founding examples: kit/API.md's snippet is in placeholders, and the one worked readout in kit/define/README.md, if any, is not a game's score.

          Seams: as above. scripts/ui-trial was frozen by the leaf before this one, with its fixtures; scripts/pkg-trial's and scripts/seams-trial's fixtures have tiles with `place` and are live: delete the key and rehash. Never edit a record.

          Risk: `row` and `col` are rendered today, so a fixture that uses them changes what its panel shows; a test that reads the DOM of a tile may need its expectation changed, and the report must say why for each.
        criteria:
          - "defineUI refuses a tile's `place`, and the kinds row, col, control, param and action, each with a tip that says what to write: tests seen red first, each also building the tile without the retired part"
          - "`node scripts/picture-path/sweep.js --refs` lists no file for the group `tile layout` except those the report explains"
          - "kit/API.md's defineUI snippet and kit/define/README.md show a tile as { title, body } in placeholders"
          - "`git status --porcelain scripts/*/runs scripts/*/massaged` prints nothing"
          - "npm test and npm run typecheck pass; every test whose expectation changed is listed in the report with the reason"
      - title: "Close the deletion: the sweep is clean, a blind leg shows a picture from the docs alone, and the records are corrected"
        ref: close
        blockedBy: [teach, cut-define, cut-stage, cut-tiles]
        desc: |
          Why: this is the deletion's definition of done (project/2026-11-29-view-is-the-web-deletion-plan.md). The cuts each proved their own corner. Nobody has yet shown the whole claim: that the path is gone everywhere, that an agent who never saw it can still show a picture from the kit's pages alone, and that the dated documents which describe the old path say it was deleted. The repo's rule is to dogfood a design before it is locked, with a leg that is not a game, and the deletion changed what the docs teach.

          What, in four parts:

          1. The sweep. `node scripts/picture-path/sweep.js --check` exits 0, or every file it still lists is explained in the plan doc (a refusal's tip that names the retired word is the expected kind). `RECORD` in sweep.js names every frozen harness. Then decide what becomes of scripts/picture-path itself: it has done its job; keep it with a dated line in its README, or delete it and say so in the plan doc. Yours.

          2. A blind leg, run by the integrator (a subagent never runs one). A fresh Sonnet and a fresh Haiku each get kit/START.md, kit/API.md and the pages they link, a task, a rule set and a check script, as the earlier trial arms did. The task is a workbench that is not a founding example and not Lens Bench, which two legs have already built: a step sequencer's piano roll. A grid of beats by pitches, notes a person adds and removes with a click, a note's length dragged by a handle, a playhead that moves, a long pattern that scrolls. The check is the kit's own, with no new harness if one can be reused (scripts/lens-trial's and scripts/workbench-trial's checker environments load a workbench headless): the package loads clean, the render check at load is clean, a seeded run of the generated fuzzer is clean. Then look at each page in a browser. Read each report for what the docs made the leg guess. A leg that reaches for a Draw output, a layer, a stage or `place` found a page that still teaches it: that is a defect of the docs leaf, fix the page and say so.

          3. The records. Each gets a marked, dated block quote in place, never a silent edit: project/2026-11-29-view-contract-draft.md, "What retires" (what was deleted, the commits, and the counts beside its estimates: 2,287 code lines and 1,957 test lines predicted); project/backlog.md, "Draw's vocabulary past DMG" (2026-11-27: dissolved by the ruling, not parked) and "a device package" (the checks it names are now gone); project/2026-11-29-host-inventory.md, Judgments, 1 (the renderer profile retired, so there is nothing to move into the record); project/2026-11-29-view-is-the-web-deletion-plan.md, its figures against what happened. Add to project/backlog.md, each with what would un-park it, whatever the cuts gave up and nobody filed: one record holding a pointer's position, phase, wheel and modifiers (a Control is one of those at a time); a picture as data an agent can read in Node; the result of the files decision if it was to park.

          4. The facts in `AGENTS.md`'s head: the fast suite's test count and time, measured (`npm test`), and the milestone line if stage 3 has moved. The README's Quick Start is checked by test/readme.test.js; it names no Draw.

          Then tell the integrator the deletion is closed, so leaf G6DvDO (the workbench Dialect, where `compose()` retires) is detailed. G6DvDO needed only the leaf "Delete Draw ports, the Draw seam and kit/draw"; if it was started before this leaf, say what it found.

          Already decided: blind legs are Sonnet and Haiku, never Opus. A leg's difficulty is feedback on the design and the docs, not on the agent; massaging a hand-in to make it comply is fine, and the size of the massage is a finding. Placeholders, not examples, in anything a leg reads.

          Out of scope: building what a leg asks for. File it.

          Risk: the piano roll may need something no view has (a click that reports which cell without one element per cell; a list that changes in its middle, which the shell's patch does not key). That is a finding about the view contract, to write down, not a reason to hold the deletion open: close with the finding filed.
        criteria:
          - "`node scripts/picture-path/sweep.js --check` exits 0, or the plan doc lists each remaining file with its reason"
          - "Two blind legs (Sonnet, Haiku) are recorded with their reports and metrics; each hand-in loads clean, passes the render check and a seeded fuzz run, or its violations are listed; a dated findings doc in project/ says what the docs made each guess and shows each page by eye"
          - "Neither leg's hand-in declares a Draw port, a layer, a stage or a tile's place (grep of the hand-ins, quoted in the findings)"
          - "The view contract draft, the backlog's two entries and the host inventory's judgment each carry a marked, dated correction; the lines deleted are reconciled with the draft's 2,287 and 1,957, each figure with its command"
          - "The prerelease suite ran once on the main thread after the last cut, and its result is in the handoff"
          - "AGENTS.md's test count and time match a run of npm test"
```

# Handoff: the view contract, drafted, prototyped and dogfooded

*2026-11-29, end of session 12 (the main thread ran on Fable). Picks up after [the Lens leg handoff](2026-11-29-handoff-lens-leg-and-view-is-the-web.md). This session's commits are `b53876f..` HEAD. Ben was present all session.*

## Needs Ben's eyes

1. **The lens diagram is still tiny** (his words, looking at a page). The view contract removed the low-resolution canvas, but the prototype mounts the layout inside the old stage column and a split divides it again. The leaf "give views the page" under `uskwCu` is next; nothing is decided there, it is a build.
2. **A view as a pure `render` function** is in [the draft](2026-11-29-view-contract-draft.md#the-next-iteration-a-view-as-a-pure-function-proposed) at his word, as a proposal. Whether it replaces the custom element as the primary view is his call after one blind leg is rerun on it.
3. **`EVZck1`: a demand part wired to a value output never steps when that value changes.** Both camera legs lost time to it. The integrator recommends that such a part steps when a wired value changes; not ruled.
4. **The reviewer rule's new wording** (finish the review first; fix only what is fast, inside the reviewed change and needs no decision; name the riskiest fix; a fix over about 40 lines or in fail-closed code gets a verifier) was proposed in session and is **not applied**. If accepted: replace the local ruling in AGENTS.md's head and add a `rule:` entry to gotchas.
5. **`BpoRVB`** (medium, fail-open): an argument override reruns only its own call's check. The root fix (apply overrides at the call) changes how overrides are handed in: a decision.

## What happened

1. **The draft** ([the view contract](2026-11-29-view-contract-draft.md), `b53876f`): the view model is checked and the view is the web. A package declares views (custom elements) with checked reads; the host hands each a snapshot and takes `wb-control`, `wb-param`, `wb-edit` and `wb-grip`; layout is `tabs`, `split` and `stack`; the kit keeps no picture vocabulary; about 2,290 code lines retire. Ben accepted the direction and ruled: no kit picture; the M4 UI decision changes (marked there); devices and clocks designed only (the device package is in the backlog); zoom and pan are a view's own; the proof is a reduced Virtual Camera.
2. **Ben's rulings on the Lens findings** ([the leg findings](2026-11-29-lens-bench-leg-findings.md), Rulings 2): steer values that must outlive a rebuild to params; a Grammar check may read declared data files; a Control's starting value comes from the Program (one leaf, `WzYBi5`, not started); CPU tier stages 2 to 4 and `wCaxl0` stay on hold.
3. **The overdue review** (`0ed3107`, reviewer-lens-94 on `5e0de5a` and `a40e44f`'s seconds.js): nothing serious; three fixed by the reviewer (write-back of a lone tail call in WebKit, an overridden ref, mutable list item types), two filed (`BpoRVB`, `APhChl`).
4. **The prototype** (`aa8a6e2`, view-proto-95): the contract built beside Draw, the stage and tiles, which are untouched; `examples/views` is its two-package fixture, checked in a browser. The draft carries its corrections (a read cannot compute a list; the frame rule; a Grip's index).
5. **The camera trial** (`9b898a3`, `54223d8`; scripts/camera-trial): a frozen Lens package with a `lens` value output (surfaces with index and Abbe number) and a web view, a brief, and a checker with its own 3-D trace. **A lens crosses a wire with today's seams and no kit change.** Wavelengths were added at Ben's word: one stated Cauchy formula, and a blue and red pair through an uncorrected singlet (the Double Gauss is too well corrected to show color on 0.75 mm cells).
6. **The dogfood** ([the findings](2026-11-29-view-contract-dogfood-findings.md), `eba7b98`): four blind legs, all clean at their checkers with no massage. Lens with a web view: Sonnet 291 s and $1.45, Haiku 525 s and $0.73. Reduced Virtual Camera: Sonnet 193 s and $0.91, Haiku 616 s and $0.82. **Two of the four pages are visibly broken in a browser** (a view in a slot 0 pixels high; a blank photograph, not diagnosed), which no checker sees.
7. **Ben's rulings on the GPU path tracer** (the backlog's GPU image pipeline entry): it is GPU, not CPU-first, and deferred; its kernels are written in Bench, so the Lens trace moves to Bench with it (CPU tier stage 4 un-parks then); WebGL2 or WebGPU is open; the GPU tier may later need vertex buffers and vertex programs.

## Decisions made by the integrator

- "Yep, that makes sense" was read as accepting each of five recommendations put in one message; the draft says so and that Ben had not yet read its text.
- The reviewer's list-rule fix (a mutable list needs the same item type) was integrated though it tightens a rule older than the reviewed commits; the prerelease suite passes on it.
- Only a view's reads are listed at load, not every UI lambda (listing all newly flags the playable demo's `annotate.params.rate.badge`, L002).
- The chromatic check uses its own singlet and 430 and 680 nm, not the Double Gauss at the F and C lines.
- The four legs ran as two chains in parallel (Sonnet then Haiku in each).

## Review

- **Reviewed:** `5e0de5a` and `a40e44f`'s seconds.js (reviewer-lens-94; fixes in `0ed3107`, read by the integrator only).
- **Unreviewed:** `aa8a6e2` (the prototype: kit/define/ui, kit/compose/layout.js, kit/page/host's session and view-*.js), `54223d8` (kit/page/host/load.js's `uiDiagnostics`, the frozen view, both trials' checkers), `9b898a3` (scripts only). The integrator read the changes to existing kit files in the first, the kit changes in the second, and the brief, rules and checker of the third. **Review `aa8a6e2` and `54223d8` before the deletion plan builds on them.**

## Prerelease

`npm run test:prerelease` at `eba7b98`: 19 tests, 19 pass, 39 s. The planted-fault counts were not re-read this session. The fast suite is 3,604 tests in about 18 s (the budget is 30 s; it grew by about 4 s with the trials' tests).

## Open

- Under `uskwCu`: "give views the page" (layout in the main area, slots from extents, column splits, legible text, the blank photograph) and "a view as a pure render function" (shell, render check, generated fuzzer, a rerun leg). The deletion plan (Draw, layers, the canvas stage) is not written: it follows the review and those two.
- Issues: `BpoRVB`, `APhChl`, `EVZck1`, and from before `6GxilM`, `9PZnsI`. `WzYBi5` (the three Lens rulings' kit work) waits for the page work, which edits the same files.
- From the legs, not filed: a frame's extent refuses a y-up frame (D030, Haiku's camera leg); a consumer silently drops a producer's field it does not take (the `abbe` case).
- The dev server on port 8765 was already running and was used for the screenshots; the screenshots are in the session scratchpad and will not outlive it.

## Next

1. "Give views the page", with screenshots of all four recorded runs as its evidence.
2. Review `aa8a6e2` and `54223d8`.
3. Ben's answers on the items above; then the pure-render prototype and its rerun leg.
4. The deletion plan.

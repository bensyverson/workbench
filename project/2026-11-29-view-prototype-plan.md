# Plan: prototype the view contract for its dogfood

*2026-11-29, under container `uskwCu`. Follows [the view contract draft](2026-11-29-view-contract-draft.md), whose direction Ben accepted the same day. Imported into job on 2026-11-29 under `uskwCu`; the tracker is the plan from then on.*

## Goal

Ben's goal for the stage: "an end-to-end working workbench environment which proves we can easily glue DSLs together to create new applications." The draft's dogfood is that proof: blind Sonnet and Haiku legs build Lens Bench with a web view, then a reduced Virtual Camera glued to a Lens Bench package. The legs need the contract to exist, so this plan builds it as an **additive prototype**: Draw, layers and the stage stay untouched and working, and the deletion is its own plan, written from what the legs find.

## Order

1. **The prototype** (one agent, kit code): views, reads, the snapshot, the four events, `.view` handles, `tabs`/`split`/`stack`, and the docs an author reads.
2. **The camera leg's harness** (one agent, scripts only, in parallel with 1): the frozen Lens package with a prescription output, the leg's brief and bar, an independent checker.
3. **The dogfood** (`AQdd7m`, the main thread runs the legs and reviews by hand): after 1 and 2.

```yaml
tasks:
  - title: 'View contract: build the additive prototype (views, reads, snapshot, events, layout)'
    ref: prototype
    desc: |
      Why: the view contract draft (project/2026-11-29-view-contract-draft.md) is accepted in direction by Ben (its Rulings) and must be used by blind agents before it freezes (the AGENTS.md dogfood ruling). They cannot use what does not exist. Ben's goal for the stage is an end-to-end workbench that proves DSLs glue together easily; the dogfood (AQdd7m) waits on this leaf.

      What: the draft's contract working in the host page, added beside what exists. (1) kit/define's defineUI accepts `views: { <view>: { element, module, label?, frame?, reads? } }` with the draft's checks (the tag rule U008 as today; a frame the Dialect declares; each read checked and lowered as a UI lambda, returning a number, string, bool, vector, struct or bounded list of those, typed against the Program), and `layout`. (2) Every builder gains read-only `.view.<view>` handles; kit/compose exports `tabs`, `split` and `stack` and `.show(<layout>)` takes a layout over view handles and generated view names; a `stack` checks that each upper view's frame joins the bottom one's through the frame graph (S251 as a layer's input today). (3) The host page mounts each placed view's custom element, sets its `snapshot` property (the draft's shape: T, state, params, outputs, reads, grips, frame, status) whenever the shown instant changes, at most once a display frame, and handles `wb-control`, `wb-param`, `wb-edit` (existing: kit/page/host/element-events.js) and the new `wb-grip` ({ grip, at, phase }: the host computes the Grip's value with kit/page/grips.js and previews or commits as wb-edit does); `time` in a detail is the DOM timestamp the host stamps from. A stack places upper elements by a CSS transform from the planned frame edge. A throw from an element is listed once and the part falls back to its text view. (4) The docs an author reads (kit/API.md's defineUI section, kit/define/README.md, kit/compose/README.md, kit/page/host/README.md) describe views with placeholder snippets, never invented example names (memory: placeholders, not examples), and say the rule "a view decides nothing": what is worth testing is in state, an output or a read.

      Already decided (the draft's Rulings, Ben 2026-11-29): no kit picture vocabulary; a web view is a package's primary view and text(state) stays required; Grips stay declared and the view draws the handles; layout is tabs, split and stack; zoom and pan are a view's own. Additive: do not delete or change Draw, layers, the stage, tiles or the pointer path in this leaf; old packages and the playable demo must keep working, and `stage: { element, module }` may stay as it is.

      Seams: kit/define/ui.js and ui/ (validate.js, lambda.js, lower.js, compile.js); kit/define handles (handles.js); kit/compose (the builder, layer.js as the model for stack's frame checks, edges.js); kit/page/host (main.js's textStage is today's element mount; session.js; layout.js's unused layoutOf; element-events.js); kit/page/grips.js and grip-desk.js. Code in kit/ imports no Node built-ins. The contract must serve workbenches other than the founding ones (AGENTS.md, "Serve more than the founding examples"): Lens Bench (an SVG cross-section and a second tab), an FM synth's plugin face (a view that sends every Control's record), Grotesk (handles the view styles). Hardcode no workbench's vocabulary.

      Out of scope: deleting anything; devices, derived buffers, the audio and demand clocks, `kernels` in the snapshot (the draft marks each "designed, not built"); wiring runAction; rewriting the playable demo.

      Open, the agent's call: the names of new diagnostic codes; how layoutOf is reused; whether the snapshot is set in the frame callback or a microtask after it. Open, bring back as a question: anything in the draft that cannot be built as written, or that a non-founding workbench above would be badly served by. Say so in the report; that pushback is wanted.

      Risks: reads returning lists and structs may not fit the UI lambda result typing as built (the draft's "What I did not verify"); the host's main.js is long and mixes the canvas stage through its frame loop.

      How: TDD, red then green. Prove it end to end with a small fixture workbench of two packages, each with a view, stacked and tabbed, driven in a real browser through `sleepy` (scripts/serve serves the repo; see project/gotchas.md on sleepy in a worktree), with a screenshot.
    criteria:
      - 'defineUI accepts and checks views, reads and layout, with tests for each refusal'
      - 'A glue shows a layout of tabs, split and stack over .view handles, with a refused stack whose frames do not join, under test'
      - 'In a real browser a two-package fixture shows both views, updates them from snapshots as the run steps, and a wb-control, a wb-edit and a wb-grip from a view each reach the run or the text (a screenshot and the page-driven check named in the report)'
      - 'kit/API.md and the three READMEs document views with placeholder snippets, and npm test and npm run typecheck pass with every existing test unchanged'
  - title: 'View contract dogfood: the reduced Virtual Camera leg''s harness (frozen Lens package, brief, checker)'
    ref: camera-harness
    desc: |
      Why: the stage's proof (Ben, 2026-11-29) is a new application made by gluing two DSLs: a reduced Virtual Camera built by a blind agent against an existing Lens Bench package. The leg needs a frozen Lens package to glue to, a brief with a bar, and a checker that does not trust the leg. See the draft's "The dogfood" (project/2026-11-29-view-contract-draft.md).

      What: under scripts/ (a new scripts/camera-trial, modeled on scripts/lens-trial, whose README records how a leg is run blind with `claude -p` from a folder outside the repo): (1) a frozen Lens Bench package the leg composes with and may not edit, made from the Sonnet hand-in of 2026-11-29 (scripts/lens-trial/runs/) and given what gluing needs: an output port carrying the lens as data (its surfaces: radius, thickness, glass or index, semi-diameter, in a declared frame of millimeters) in seam types (kit/seam/README.md); (2) the leg's brief: Ben's Virtual Camera sketch (project/2026-11-27-workbench-sketches.md) reduced to this bar: a small scene language (point lights and simple shapes at distances from the lens), a camera glue that wires the Lens package's lens output into the camera part, the scene traced through that lens on the CPU to a film image, two packages' views on one page, and a change to a radius in the Lens package's Program changing the film image; the strict rule set, checkable by a program where possible; and the report the leg owes (difficulty, where docs misled, what it guessed); (3) a checker with its own independent trace of a known scene through a known lens, comparing the leg's film image statistics (where a point's image lands and how wide its blur is, within a stated tolerance), and checking that the leg did not edit the frozen package and that the lens reaches the camera over a wire, not an import; (4) the docs layer the leg may read, as lens-trial's does.

      Already decided: blind legs are Sonnet and Haiku, never Opus (memory: dogfood tiers); the Lens package's trace is trusted runtime JS and stays so; placeholders, not examples, in anything that teaches syntax; the leg's views use the view contract the prototype leaf builds, so the brief points at the kit's docs for views rather than restating them.

      Seams: scripts/lens-trial (harness, check.js, metrics.js, fixtures, runs); kit/compose's README for wires; project/gotchas.md (a blind run cannot write under ~/.claude; candidate code needs excluding from tsconfig.json and must not sit under a test/ folder). Another agent is building the view prototype in kit/define, kit/compose and kit/page/host: change no file under kit/.

      Out of scope: running the legs (the main thread does); GPU, spectral light, HDR.

      Open, bring back: whether today's seams can carry a lens (a bounded list of surface records) from the frozen package's state without kit changes; if not, say exactly what refuses, with the diagnostic. That is a finding about gluing, and the most valuable thing this leaf can return.

      Risks: the hand-in may hold its lens in a shape that pairs badly with a seam; a film image is large for state, so the brief should let the leg keep it small (a coarse grid) or compute it in a read.
    criteria:
      - 'scripts/camera-trial holds the frozen Lens package with a lens output port that builds and checks, the brief and rule set, and a README saying how to run and check a leg'
      - 'The checker passes a reference camera the agent wrote to test it and fails a deliberately wrong one (a test under scripts/camera-trial, in npm test)'
      - 'The report says whether a lens crossed a wire with today''s seams, with the diagnostic if anything refused'
```

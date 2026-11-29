# Plan: the view is the web

*2026-11-29. Ben's ruling, the same day, after the Lens Bench leg showed two founding-example overfits in the page (one 8-unit font, a stage backed at one unit per pixel and upscaled pixelated): see [the leg findings](2026-11-29-lens-bench-leg-findings.md). Imported into job on 2026-11-29 under `uskwCu` (leaves `sNToAf`, `jb69Yh`, `AQdd7m`); the tracker is the plan from then on.*

## The ruling (Ben, 2026-11-29)

"I feel like I now need to question all the assumptions about the workbench runtime page. We have clearly overfit, and we need to zoom way out. The original workbenches are highly expressive native HTML, and can do anything the web can do. We need to support some reasonable subset of that, or we need to just say 'the runtime is always the web, so don't reimplement the browser'." Then, choosing the first of the integrator's three options: "Yes, we need to do 1. Any workbench host can be assumed to be web-based. Hopefully this allows us to simplify and delete code. However, we will need to be careful about the seams between our IR and WebGPU / WebGL / Canvas / JS Double64 & String / web audio / web midi / etc."

So:
- **The kit owns the run, not the view.** The run (pure steps, checked state, exact time, the input log, rebuilds, composition by typed wires), the checks (lowering, the IR, the verifier, diagnostics) and the workbench around them (editing, write-back, the agent, the book) are the kit's. A package's view is ordinary web code (DOM, CSS, canvas, SVG, WebGL, WebGPU, Web Audio, Web MIDI) that reads a part's snapshot and outputs and talks back through a small protocol: send an input, propose an edit, report a pick.
- **The kit keeps a vocabulary only where something crosses a seam between packages**, and prefers an existing web format to one of its own.
- **Deleting code is a goal.** What the web already does, the kit stops doing.
- **The seams between the IR and the web's APIs are where the care goes**: number formats (f64 in JS, f32 on the GPU), strings (UTF-16), clocks (the run's exact time against the audio clock and the display), what is in the replay and what is not.

## Order

1. **Inventory and measure** (one agent): every assumption in the page, the host, Draw and the UI declarations, classified; what the original workbenches and Ben's sketches need from a view.
2. **Draft** (one agent, after 1): the protocol, the seam table, what Draw and the Control kinds become, what retires and is deleted.
3. **Dogfood** (blind Sonnet and Haiku legs): the Lens leg again with a web view, and a leg of another medium, against the draft.
4. **Build and delete**: detailed from the dogfood, as its own plan.

```yaml
tasks:
  - title: 'View is the web: inventory the page''s assumptions and what views need'
    ref: inventory
    desc: |
      Why: Ben's ruling of 2026-11-29 (project/2026-11-29-view-is-the-web-plan.md): the kit owns the run, not the view; any host is web-based; don't reimplement the browser. The Lens Bench leg showed overfits from the DMG workbench in the page (project/2026-11-29-lens-bench-leg-findings.md: one 8-unit font, a canvas at one unit per pixel upscaled pixelated). Before drafting, know everything the page assumes and what views actually need.

      What: a dated findings doc. (a) An inventory of kit/page, kit/page/host, kit/draw, kit/define's UI declarations (defineUI: stage, controls, Grips, tiles, layout), kit/compose's page part and the seams it uses, and kit/run's display clock and frame inputs: each assumption or mechanism with file:line, classified as run or view, as needed to cross a seam between packages or not, and as a founding example's choice (name the example) or general. Include line counts per mechanism, so the draft can say what deletes. (b) What views need: the original DMG workbench (project/2026-11-23-dmg-workbench.html, read for capabilities only; never copy its code: the delivery decisions' ruling), the fields workbench, Ben's eight sketches (project/2026-11-27-workbench-sketches.md) and the Lens hand-ins (scripts/lens-trial/runs/): what each view draws, how a person interacts, and which web APIs it would use. (c) The seams between the IR and each web API the views need: WebGL and WebGPU (f32, no f64; kit/lir and kit/emit/glsl today), Canvas and SVG, JS numbers and strings (f64, UTF-16; kit/emit/js), Web Audio (its clock against the run's exact time; f32 buffers), Web MIDI (stamps into the input log), FontFace, file save and fetch: for each, what crosses, which way, its types, and whether it is in the replay.

      Out of scope: proposing the design (the next leaf), changing code.

      Seams: the AGENTS.md ruling "Serve more than the founding examples"; the feasibility findings (project/2026-11-27-sketch-feasibility-findings.md), whose gaps 4-6 are view and sink gaps; project/backlog.md.
    criteria:
      - 'A dated findings doc holds the classified inventory with file:line and line counts, the view needs of the original workbenches, the sketches and the Lens hand-ins, and a seam table for each web API'
  - title: 'View is the web: draft the view protocol, the seam table and what retires'
    ref: draft
    blockedBy: [inventory]
    desc: |
      Why: Ben's ruling (project/2026-11-29-view-is-the-web-plan.md). The inventory says what the page assumes and what views need; this leaf decides the design.

      What: a dated design draft with placeholder snippets (never invented example names): the view protocol (how a package's web view is declared and loaded, what it receives: snapshot, outputs, params, the part's frame; what it sends: inputs stamped into the log, proposed edits as write-back, picks); what the host page becomes (a frame: editor, run controls, diagnostics, slots for views, a default view when a package declares none); what stays a kit vocabulary because it crosses a seam between packages (a composable picture, preferably an existing format such as an SVG subset; declared Controls and Grips the host can render by default and a package can replace), and what retires; the seam table made into rules (number formats, strings, clocks, what is in the replay); and a deletion list with line counts. Settle the Game Boy profile, the maze-plus-HUD layering, Grips and hit-testing, tabs and layout, and the audio and MIDI routes. Each choice names a non-founding workbench it serves.

      Already decided: any host is web-based; the run stays pure and replayable, and rendering is never in the replay; a smaller API surface wins (memory: smaller-api-surface); no new dependencies.

      Open, Ben's: anything that changes a ruling recorded in project/2026-11-23-delivery-decisions.md or project/2026-11-25-m4-ui-decision.md; bring those as questions.
    criteria:
      - 'A dated draft specifies the view protocol, the host frame, the seam rules and the kit vocabulary that stays, with a deletion list and line counts, and lists the questions for Ben'
  - title: 'View is the web: dogfood the draft (Lens with a web view, and a leg of another medium)'
    ref: dogfood
    blockedBy: [draft]
    desc: |
      Why: the AGENTS.md dogfood ruling: fresh agents use the design before it freezes. Blind Sonnet and Haiku legs (memory: dogfood tiers).

      What: rerun the Lens Bench leg (scripts/lens-trial, the same bar) with the draft's web view in place of the Draw stage, so the two runs compare directly; and one leg of another medium from Ben's sketches (a synth's UI, or Page Layout's pages) whose view the draft says it serves. The draft's protocol may be a prototype for the legs; record what was prototyped. Findings doc as the Lens leg's: met the bar or not, misleads, guesses, tokens, massage.
    criteria:
      - 'A dated findings doc compares the web-view Lens leg with the 2026-11-29 run and reports the second leg, with metrics and the massage size'
```

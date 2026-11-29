# Plan: the Lens Bench leg, a whole workbench on today's kit

*2026-11-29. From [the drift review](2026-11-29-drift-review.md) and Ben's rulings there (2, 4, 5): test something small and working before building out every piece, so the feedback loop works as soon as possible. Imported into job on 2026-11-29 under `TidWSF` (leaves `hM86u4`, `8uxLw7`); the tracker is the plan from then on.*

## Goal

One blind agent builds a whole workbench with the kit as it is today (Grammar, Dialect, runtime, Library, UI with Controls and Grips, examples and tests), and plays it on the host page. Ben's bar: "a nontrivial Lens Bench that can model up to reasonably complex designs like Sonnar and Double Gauss." The leg is a measurement of the kit, not of the agent: where it struggles, what the docs got wrong, what it had to put in trusted runtime JS, how many tokens it read, and how much the integrator had to massage. Its findings choose the next kit work, including whether CPU tier stages 2 and later come next.

## Why the Lens Bench

[The feasibility findings](2026-11-27-sketch-feasibility-findings.md) say "most of it fits today": a Grammar of elements, a sequential trace on a demand clock, and the cross-section as Draw polylines. It is not a game, it is direct manipulation (Grips on a cross-section), and its computation (a ray trace through a dozen surfaces, a merit function) differs from the maze's. The FM synth needs an audio runner and Page Layout needs text and paths, so neither runs today.

## Known gaps the leg will meet

Recorded so that a leg hitting one is a confirmed finding, not a surprise; the brief does not warn the legs about them.
- Data files are loaded but never reach a runtime (`kit/run/part.js:128`; feasibility gap 2), so a glass table must live in the Dialect, the Program or the runtime's source.
- Draw has no x/y chart (gap 5), so ray fans and MTF are out of the bar; a cross-section and numbers are in.
- Heavy algorithms live in trusted runtime JS (the interim ruling, feasibility ruling 2).

> **Corrected 2026-11-29** (the integrator, checked against the code after Ben asked): the first two bullets were wrong. Data files do reach a runtime: a Dialect declares `files: { <name>: { kind: "text" | "json" | "csv", path, note } }` and the runtime reads each decoded as `ctx.files.<name>` (`kit/run/part.js:192-200`, ruling 5 of the declared Controls draft); the feasibility gap was closed after those findings. And Draw is not missing a chart: it is a closed table of six primitives (`rect`, `ellipse`, `line` with any number of points, `image`, `tiles`, `text`; [kit/draw](../kit/draw/README.md)), from which a package's own builder draws a chart, a ray fan or a cross-section. What the primitives lack is curves (a `path` op), a font that scales (one 8-unit mono font), and zoom. Charts are not out of the bar.

## Ben's direction on surfaces (2026-11-29)

"The lens DSL can start with spherical elements and flats, but eventually I think it should support a simple class of aspheres that would allow more complex designs via the optimizer." So the leg's bar is spherical and flat surfaces; aspheres come with the optimizer ([the backlog](backlog.md), "aspheric surfaces for the Lens Bench").

## Order

1. **Prepare and run** (one agent, in order): the harness in `scripts/lens-trial/`, then the Sonnet and Haiku legs.
2. **Review by hand** (the integrator): the findings doc, then the next work, put to Ben.

```yaml
tasks:
  - title: 'Lens Bench leg: build the harness and run a Sonnet and a Haiku leg'
    ref: run
    desc: |
      Why: Ben's ruling (project/2026-11-29-drift-review.md, rulings 2 and 5): test something small and working before building out every piece; "a nontrivial Lens Bench that can model up to reasonably complex designs like Sonnar and Double Gauss" is the bar. The leg measures the kit, so its findings choose the next kit work. Plan: project/2026-11-29-lens-bench-leg-plan.md.

      What: a trial harness in scripts/lens-trial/ (README, task text, checker, tests), following the existing trial harnesses (scripts/m4-trial is the closest: a whole package played and checked; scripts/define-trial for blind runs), then two blind legs run with it, one Sonnet and one Haiku (memory: dogfood tiers, never Opus). Each leg gets the kit's agent docs (kit/START.md, kit/API.md and the module READMEs they point to) and a task: build a Lens Bench package from Ben's sketch (project/2026-11-27-workbench-sketches.md, "Lens Bench"), compose it with a glue, and write two Programs: a Double Gauss and a Sonnar, from published prescriptions the harness supplies as data (radii, thicknesses, glasses, semi-diameters, with their source). The package traces rays through the surfaces, draws the cross-section with the rays reaching the image plane, reports effective focal length and back focal length, and lets a person drag a surface's radius on the stage (a Grip) and set the field and aperture (Controls). The task names outcomes, not kit mechanisms; snippets in it use placeholders, never invented names (memory: placeholders, not examples).

      The checker: the kit's own package checks and tests pass; both Programs build; the reported EFL and BFL match an independent paraxial trace in the checker within a stated tolerance (verify the checker's tracer against the prescriptions' published focal lengths in its own tests); a Grip and a Control are declared and wired; the page plays the glue (drive it with sleepy, /opt/homebrew/bin/sleepy, a headless WebKit: serve with node scripts/serve/serve.js; keep a screenshot per leg).

      Already decided: blind legs run outside the repo as separate `claude -p --model <tier>` runs from a fresh folder under /private/tmp/ named with the leaf id, with the allowed inputs copied in (project/gotchas.md: a subagent in the repo cannot be blind; blind runs cannot write under ~/.claude; read long docs with Read by offset, not cat; save a returned report yourself). Record per leg: wall time, tokens read and written, turns, what it read, each refusal it hit and how it got past, what it put in trusted runtime JS, and its own report of what was hard or misleading. Freeze each hand-in under scripts/lens-trial/runs/<date>-<tier>/ as evidence (exclude it from tsconfig and from node --test, per gotchas). Massage a hand-in only after recording it as handed in, and record the size of the massage.

      Out of scope: fixing the kit. A kit bug a leg hits is a finding; file it with --found-in this leaf, and fix it only if it blocks the run and is fast (then say so). No CPU tier code (cpu-tier-88 owns kit/lower, kit/ir, kit/interp, kit/emit, kit/define this session).

      Open, the builder's call: the prescriptions (a classic Double Gauss and a Sonnar from a patent or a textbook such as Kingslake, cited) and the glass data (nd and Vd, or Sellmeier, from a CC0 source, cited); the tolerance; how much of the task text says about the page.

      Risks: the glass table has no route to the runtime (feasibility gap 2), so legs will put it somewhere odd; that is a finding. A leg may take a long time; cap each at a stated budget and record where it stopped.
    criteria:
      - 'scripts/lens-trial/ has a README, the task text, the prescriptions and glass data with sources, and a checker whose tests pass (its paraxial tracer matches the published focal lengths)'
      - 'A Sonnet leg and a Haiku leg ran blind; each hand-in is frozen with its metrics (wall time, tokens, turns, refusals) and its checker result, and a screenshot of its page'
  - title: 'Lens Bench leg: review the hand-ins by hand and write the findings'
    ref: findings
    blockedBy: [run]
    desc: |
      Why: the dogfood ruling (AGENTS.md): review the agents' output by hand; their difficulty is feedback on the design. This is the integrator's leaf, not a subagent's.

      What: a dated findings doc: per leg, whether it met Ben's bar (both designs modeled, EFL right, cross-section drawn, a Grip that edits a radius, the page plays), where the docs misled, what it guessed, the trusted runtime JS it wrote, tokens read, the massage size; then the kit changes the findings call for, ranked, and what they say about CPU tier stages 2 and later. Bring Ben the ranking.
    criteria:
      - 'A dated findings doc reports each leg against the bar with evidence, and ranks the kit work it calls for; Ben has the ranking'
```

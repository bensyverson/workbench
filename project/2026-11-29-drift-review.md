# Drift review: the state and the plan against Ben's objectives

*2026-11-29, drift-review-90 (Fable, read-only), asked by Ben: "Should we have a Fable agent review the current state, our plan, and our objectives to make sure we haven't drifted off-course?" Saved by the integrator from the agent's returned report, condensed; the integrator spot-checked the 11-26 handoff's "form and book move down one" (line 57) and README.md's stale lines (13, 185). Rulings on its questions go below.*

**Verdict: on course in design, with three MEDIUM drifts in where effort goes and what gets tested. No HIGH.**

## The objectives, from Ben's words

1. The tightest feedback loop: "improving the domain language itself, and using it to try ideas quickly" ([delivery decisions](2026-11-23-delivery-decisions.md):7), through infrastructure, progressive disclosure, token efficiency, and small models that "use a finished workbench to make new apps quickly".
2. The delivery flow: "paste a link → create a DSL → fill the workbench's slots → start the workbench → iterate on programs and on the DSL itself", the same flow locally (line 14).
3. Generality: "I continually worry that we're baking too many assumptions based on DMG and other founding examples into our system" ([overfit](2026-11-27-founding-example-overfit.md):3).
4. Dogfood before freezing (AGENTS.md local ruling).
5. Composing strangers' packages ([package format draft](2026-11-25-package-format-draft.md):7).
6. The eight sketches as a stress set, with "what does a full library in Bench look like?" open ([sketches](2026-11-27-workbench-sketches.md):6).
7. Economy of surface and tokens: "A smaller and simpler API surface is always better"; "Reviews will keep finding holes … a misread in practice is" the trigger ([backlog](backlog.md):107).
8. Own the technology, no new dependencies.

## Findings

1. **MEDIUM: the stage 1 dogfood tests a proxy, and the order delays the experiment Ben wants.** Leaf `uogd7b` has legs write Knuth–Plass in a CPU slot, where the draft itself says heavy algorithms belong in package functions (stage 4, [draft](2026-11-27-cpu-tier-draft.md):118-119); it cannot answer the library question. Ben raised this today (note on `VRgX16`). Recommends: rewrite `uogd7b` now; run a whole-workbench leg *today* on the interim ruling (heavy algorithms in runtime JS) for the Lens Bench, which "mostly fits today" ([feasibility](2026-11-27-sketch-feasibility-findings.md):25), as a baseline; rerun after stage 4; settle question 2 from what that leg writes.
2. **MEDIUM: CPU tier stage 1 was promoted with no sketch scheduled**, while gaps 3–7 wait on "when … is scheduled" ([backlog](backlog.md):161-187). Two handoffs filed stage 1 under "when a sketch is scheduled"; the 11-28 handoff made it next with no ruling recorded (the draft's rulings scheduled only stage 0). After stages 1–4 (about 2,000 lines) no sketch is closer to running. The six S-sized platform probes ([feasibility](2026-11-27-sketch-feasibility-findings.md):139-148: AudioWorklet, MIDI, WebGPU, binary save, fetch, FontFace) were never filed. Recommends: let `lPtAgG` finish; before stage 2, Ben names the first sketch to build end to end and the stages and gaps are ordered by its needs; file the six probes.
3. **MEDIUM: review-fix chains on the demo host are out of proportion, and use found what review did not.** Five review rounds on the host, each finding a regression in the last; the whole 11-28 session was review and fixes; Ben's one sitting found four real bugs no round had. Of 390 commits since 11-23, 57 start "Fixes" and 83 "Records" (`git log --since=2026-11-23 --format='%s' | awk '{print $1}' | sort | uniq -c`). Cause: review.md's "dispatch the fix immediately" has no severity floor or stop rule. Recommends (overrides a shared rule, so Ben's call): lows on `kit/page/host`, `scripts/` and trial fixtures are filed, not fixed; a chain stops when a round yields only lows; a `spike` label on the host until its dogfood; spend the effort on agent-driven use with `sleepy`.
4. **MEDIUM: the built page was never dogfooded, and layout did not reach it.** The controls draft was dogfooded on paper; the page dogfood slid from next item 2 to item 4; `main.js` lays panels in fixed columns, not by `layoutOf`, though the Lens sketch asks for tabs. The browser blocker is gone (`sleepy`). Recommends folding a page dogfood into finding 1's whole-workbench leg.
5. **MEDIUM: the delivery flow has no plan.** No leaf or backlog entry for the README's agent paragraph, the prebuilt wrapper, the single-file download, the in-page agent or the book; the next milestone ("form and book move down one", [11-26 handoff](2026-11-26-handoff-page-and-m4-closed.md):57) was displaced by the sketches without a recorded deferral. No trial yet has a small model use a finished workbench to write Programs (unconfirmed). Recommends: a ruling that delivery waits, with an un-park trigger, or a thin end-to-end slice.
6. **LOW-MEDIUM: the agent's reading load grows unmeasured.** START.md and API.md were 7,994 tokens at M3 against an 8,000 budget; now 5,868 + 35,943 bytes (`wc -c kit/START.md kit/API.md`), estimated 10–11k tokens; module READMEs a leg is sent into are 43–83 KB. Recommends: record tokens read per whole-workbench leg and set a budget from it.
7. **LOW: README.md is stale** (suite time; latest handoff link). Fixed the same day by the integrator.

## On course

The overfit response was real (the kit knows no Control of its own; synth and lens legs); the CPU tier's design follows Ben's rulings (one language, one IR, no dependency); composition matches the strangers'-packages pattern and was trialed blind; dogfood tiers are followed; corrections are made in place.

## Questions for Ben

1. Are the eight sketches a build list or a generality test set? If a build list, which is first end to end?
2. Should the whole-workbench dogfood run now on the interim runtime-JS ruling, and again after stage 4?
3. Should review lows on the demo host, `scripts/` and trial fixtures be filed rather than fixed, with a stop rule? Is the delivery flow deliberately behind the sketches, or has it slipped?

## Rulings (Ben, 2026-11-29)

1. **The sketches are a test of generality and composition, not a build list.** "There is no implied order, other than the composition coming after the components. The goal here is just to ensure we cover different media, interaction modes, computational styles and output." So no sketch orders the CPU tier's stages; coverage does.
2. **Test something small and working before building out every piece.** Ben has no opinion on the order of the tier's stages, but "Fable is right that we should test something smaller and working before building out every piece. The goal is to get to a working feedback loop as quickly as possible." The stage 1 build in flight (`lPtAgG`) finishes; stages 2 and later wait on a whole-workbench leg run on today's kit.
3. **A reviewer fixes what is fast to fix.** "Any bugs which are fast to fix should be fixed by the reviewer and reported rather than filed and dispatched." Ben is changing the shared rules; until then it is a local ruling in AGENTS.md's head.
4. **The delivery flow waits for the core** (finding 5). "The flow should be agnostic of the exact details. The workbench host itself might have a dropdown list of DSLs to choose from. Or the user may upload a package with a full DSL. Or you may be in Claude.ai and say 'Use bensyverson/lensbench and dobbie79/pathtracer to make a lens simulation DSL' … none of that is necessary for designing and developing the core workbench itself. We need to make the code itself work and then we can figure out how to feed it. Keep in mind that it might be hosted on a server, or the HTML of the workbench might be pulled in by Claude to create or support an Artifact. Let's not overthink it." Parked in [the backlog](backlog.md).
5. **The whole-workbench leg is the Lens Bench**, and its bar: "If we can do a nontrivial Lens Bench that can model up to reasonably complex designs like Sonnar and Double Gauss, I think we're in good shape." Plan: [the Lens Bench leg](2026-11-29-lens-bench-leg-plan.md).

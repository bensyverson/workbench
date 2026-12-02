# How we dogfood: reading blind legs as design research

*A standing method, not a dated record. Ben's philosophy, 2026-12-02, with the batching ruling of the same day. The local ruling in AGENTS.md ("Dogfood our own designs") says when; this says how to read what comes back.*

## The philosophy

1. **We define the shape of the system in our instructions and API.** That is the context.
2. **The blind model does what is most obvious and natural within that context.**
3. **When it is "wrong", we are.** It does not mean we add the API it guessed, or take each of its suggestions. It means we introduced friction, or did not explain the system well enough in 1.
4. **Our job is to synthesize.** Take 1, 2 and 3 into actionable next steps. Three models may have wanted a way to do X and suggested four different ways. We hold the system-level context and the larger goals, so ask: how might we enable this behavior? What is most aligned with our goals, values and approach?
5. **Diverge, then converge.** Only after many choices exist do we pick one.

## How to apply it to a findings doc

1. **State the behavior each leg wanted, in plain words**, apart from anyone's syntax ("a part remembers something between steps", not `.next`).
2. **List every way to enable each behavior**, including options no leg named, and a documentation-only fix. Aim for five or more where the behavior matters.
3. **Look for the option that covers several behaviors.** A few mechanisms usually cover most of what the legs wanted.
4. **Weigh the options against our goals**, as written tests:
   - A program legal today keeps its meaning.
   - It adds API surface, or retires some (retire a redundant mechanism when a new one covers it).
   - It stays checkable, replayable and hashable.
   - How close it gets to the original workbench's freedom (arbitrary lambdas, free rein over the DSLs).
   - A blind agent finds it as the obvious thing.
5. **Then recommend**, staged by cost, naming the cheap pieces (a docs fix, an example edit).

Counting how many legs guessed the same name is evidence of friction, not of the right design. The size of any massage needed to make a leg's output compliant is itself a finding.

## Cadence

**Gang changes; do not blind-test every minor change.** Build several related changes first, then run one larger combined batch (Sonnet plus at least one Haiku; the kit's author documents; a task set that includes a non-game leg). Each leg reports per component: what helped, what misled, what it guessed. A solo blind leg is for a major design fork, a new mechanism with competing shapes. Small fixes and additive changes ride in the next batch.

## Example

[The glue findings](2026-12-02-composition-glue-findings.md) did steps 1 to 3 well (the real blockers were a site with one probe, a view reading one part, and a log with no strings) and converged too early on the glue part's state shape and on one extension shape. A redo as a divergent options doc follows it.

# Plan: CPU tier stage 1, the tier's core

*2026-11-29. Stage 1 of [the CPU tier draft](2026-11-27-cpu-tier-draft.md) ("What it costs, staged"), whose rulings Ben accepted on 2026-11-27 (the draft's last section). Stage 0 landed and was reviewed (leaf `o2RhFb`). Imported into job on 2026-11-29 under `VRgX16` (leaves `lPtAgG`, `uogd7b`, `wCaxl0`); the tracker is the plan from then on.*

> **Renamed 2026-11-29** (Ben): the Book workbench is now **Page Layout**; "Book" below and in the draft means it.

> **Superseded 2026-11-29** (Ben, [the drift review](2026-11-29-drift-review.md), rulings 2 and 5): the dogfood leaf `uogd7b` is canceled; the first dogfood is [the Lens Bench leg](2026-11-29-lens-bench-leg-plan.md), a whole workbench on today's kit. Stages 2 and later wait on its findings.

## Goal

Heavy algorithms (line breaking, pagination, parsers, optimizers) cannot be Kernels today, because Bench is total and statically sized. Stage 1 builds the tier that gives that up for run-time budgets: the needs model, a slot's `tier`, unbounded loops, recursion, and growable lists, through lowering, the IR verifier, the interpreter and the JS backend. Its test is Knuth–Plass's `breakLines` (the draft's Book sketch), a non-founding workbench by [the local ruling](../AGENTS.md).

## Order and why

1. **Build** (one agent; the draft sizes it M, about 950 production and 700 test lines). One agent, because needs, the list typing and the budgets cross lower, ir, interp and emit/js and must agree exactly; splitting them would split one contract across agents.
2. **Dogfood** (the local ruling: dogfood before freezing). Two blind legs, Sonnet and Haiku, write against a draft doc page for the tier and the built kit as checker.
3. **Revise and freeze**: change the design from the dogfood, then rule on the draft's open question 2 (a read that traps) with Ben.

## A deviation from the draft, by the integrator

The draft's dogfood row has each leg write KP's breaker "and one of the two others" (PEG or LM). Those need `text` (stage 2) and `fnref` (stage 3), which stage 1 does not build, so a leg could not check them. This plan's dogfood pairs the breaker with a second algorithm that uses only stage 1's needs and serves another non-founding workbench; the dogfood leaf names it. Ben may prefer to run the dogfood after stage 3 instead; that is a two-way door, recorded in the handoff.

```yaml
tasks:
  - title: 'CPU tier stage 1: the tier''s core (needs, slot tier, while, recursion, growable lists, budgets)'
    ref: build
    desc: |
      Why: heavy algorithms cannot be Kernels, because Bench is total and statically sized; stage 1 of project/2026-11-27-cpu-tier-draft.md builds the tier that trades that for run-time budgets. Every later stage (text, fnref, package functions, CPU-tier runtimes, wasm) builds on it. Its test is Knuth–Plass's breakLines from the draft's Book sketch (a non-founding workbench, per the AGENTS.md ruling "Serve more than the founding examples").

      What: a Dialect slot may declare tier: "cpu" (default Bench, so every Dialect today is unchanged). A Program lambda in such a slot may use three of the draft's five needs: loop (while, do…while, any for), recursion, heap (growable lists: [], push, pop, item store). Lowering records needs ({ need, span, via? }, first occurrence of each) on the Kernel, summed through calls as effects are, in the existing signature fixpoint. A Bench slot keeps today's codes with messages naming the tier (S101, L007, L012), plus L019 for reaching a CPU-only function through a call, naming the chain and the first need. L020 refuses changing a read-only list (one the slot or the host handed in), tip "copy it first: [...xs]". The interpreter and emitted JS count budgets (steps, depth, cells) in the language's units and trap identically, with the same kind and span; N013 when a trap stops a part. defineDialect refuses tier: "cpu" on a slot whose target cannot take it (GLSL), with a D code. The draft's sections 1, 2, 3, 5, "The tier's values" and "The IR, the interpreter and the JS backend" are the design; read them in full.

      Already decided (Ben, 2026-11-27, the draft's Rulings): tiers are named bench and cpu, the language stays Bench; closures that capture stay out; map and filter stay out; a read xs[i] stays possibly empty in both tiers (question 2 is decided after the dogfood, so do not build a trapping read). One IR with two verifier profiles (verify(kernel, { tier: "cpu" })), not two IRs. A function's tier is inferred, never written; only the slot declares one.

      Seams: kit/parse (checkSubset takes the tier profile: S101 becomes a recorded need in a CPU slot), kit/lower, kit/ir (ir.d.ts, verify.js, verify-rules.js, types.js join, walk.js), kit/interp (maxSteps and maxDepth exist; add cells), kit/emit/js (prelude: $trap, counters reset per entry call), kit/define (slot tier, the D code), kit/run only for N013 (no other kit/run change: route 1 of the draft's section 6). Every module README documents its new codes and invariants; kit/glossary.md gains the tier terms; kit/API.md and kit/START.md gain the slot's tier.

      Out of scope: text (stage 2: charCodeAt, slice, s.length; so the sketch's itemize is not this stage's test, breakLines is), fnref (stage 3), package functions and ctx.lib (stage 4), runtimes in the tier (stage 5), wasm (stage 6), generics by specialization, a trapping read.

      Open, the builder's call (report each): the exact list type for growable (the draft says { list, mut: true } with no max); how an empty list's item type comes from its first push; how a growable list crossing a Dialect boundary with a declared max is checked (statically where provable, else a capacity trap at copy-out). The depth budget's default needs a measurement: measure the interpreter's JS stack use per kernel call in V8 (node) and JavaScriptCore (sleepy, a headless WebKit at /opt/homebrew/bin/sleepy, can run a page), set the ceiling at half the smallest, and say SpiderMonkey was not measured if no engine is at hand. Record the figures with the tool that reproduces them.

      Risks: the list typing's join (growable vs max-sized vs read-only) runs through the whole-program fixpoint and can make a Bench helper CPU-only (the draft's "known cost of inference"); test that a Bench slot sharing a helper with a CPU slot gets L019, not a silent change. Bench must not regress: every existing test stays green unchanged, and a Bench Kernel's needs stay []. Differential tests compare outcome and step count across interp and emitted JS, including traps.
    criteria:
      - 'breakLines from the draft (with the at helper and demerits) lowers in a tier: "cpu" slot of a Definition API Dialect, and its result equals the plain-JS probe''s on several paragraphs, in both the interpreter and emitted JS (a test)'
      - 'Each of the three needs is recorded with its span and summed through calls, recursion marks the whole cycle, and printKernel shows needs (tests)'
      - 'A Bench slot keeps S101/L007/L012 with tier-naming messages, and gets L019 for a call chain into a CPU-only function; L020 refuses changing a read-only list (tests, one per code)'
      - 'Steps, depth and cells budgets trap at the same point with the same kind and span in the interpreter and emitted JS, and the step count agrees on success (differential tests); a trap in a run is N013'
      - 'The depth default is set from a recorded measurement, with the engines measured and the command that reproduces it'
      - 'All existing tests pass unchanged; module READMEs, the glossary, API.md and START.md document the tier'
  - title: 'CPU tier stage 1: dogfood the tier with blind agents (Sonnet and Haiku)'
    ref: dogfood
    blockedBy: [build]
    desc: |
      Why: the AGENTS.md ruling "Dogfood our own designs before locking them in": fresh agents use the tier from its docs before the design freezes. The draft's dogfood row (project/2026-11-27-cpu-tier-draft.md, "What it costs, staged") settles its open question 2, a read that traps, from what the legs write.

      What: two blind legs, one Sonnet and at least one Haiku (never Opus; memory: dogfood tiers), each given a draft doc page for the tier written with placeholders, not examples (<field>-style snippets), the kit as checker (lowering a CPU slot), and two tasks: Knuth–Plass's breaker (Book), and a second algorithm that uses only stage 1's needs (loop, recursion, heap; no text, no function values) and serves another non-founding workbench, for example a sequencer's voice allocator or a label-overlap remover. The plan doc explains why the draft's PEG or LM pairing moved (it needs stages 2 and 3). Review the output by hand; record how hard it was, where the docs misled, what they guessed, how many ?? and at() reads they wrote, and the size of any massage, in a dated findings doc. Use the trial harness pattern of scripts/define-trial and the blind-run rules in project/gotchas.md (run outside the repo; read long docs with Read by offset).

      Out of scope: changing the design (the next leaf).
    criteria:
      - 'A dated findings doc reports each leg''s result, the misleads and guesses, the read counts, and the massage, with the commands that reproduce each run'
  - title: 'CPU tier stage 1: revise the design from the dogfood, and rule on a read that traps'
    ref: revise
    blockedBy: [dogfood]
    labels: [decision]
    desc: |
      Why: the dogfood's findings change the design before stage 2 builds on it, and Ben deferred the draft's open question 2 (a CPU-tier read that traps vs the possibly-empty read with ?? in both tiers) to this point.

      What: the integrator brings Ben the findings and a recommendation on question 2; then the design changes land (docs and code), and a rerun of a leg confirms them if the change is large. The draft gets a dated, marked correction where the findings overturn it.
    criteria:
      - 'Ben''s ruling on question 2 is recorded in the draft''s Rulings, and the design changes the findings call for are built and tested'
```

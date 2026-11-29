# The workbench trial: today's glue against the one-file workbench Program

*2026-11-29 · leaf `wPQDbH` · four blind legs, run by the integrator with [scripts/workbench-trial](../scripts/workbench-trial/README.md). Asked by [the spike's](2026-11-29-workbench-as-a-dialect-spike.md) ruling 2: whether one shape for every level is easier for a small model than a second API, which decides whether the Definition API grows Programs as argument values (the spike's question 3, the fork). This document reports and recommends. Ben set no bar before the legs ran ("Let's talk about the bar after we have the results"), so the decision is his.*

## The answer

**The trial found no difference in ease between the two forms.** All four legs (Sonnet and Haiku, each form) handed in a workbench that passed every rule on its first build, with no massage, at a difficulty of 1 or 2 out of 5 by their own account. The two Haiku files are the same Program in two spellings. The differences that exist are small and all point the same way, toward the Dialect form, and each has a cheaper cause than the form: its reference lists the generated views' names and today's glue README did not, and its documents are half the size.

So the trial does not favor the Dialect, and by ruling 3 as written (the API grows "only if that leg favors the Dialect") the Definition API does not grow on this evidence. The trial also could not have shown a large difference: once a workbench is one file with parts as values and ports as handles, the two surfaces are nearly the same text, and the task sat at the ceiling for both models. What it does show is the other half of the question: **today's glue is not a burden to a small model.** Haiku composed five parts, eight wires, a rename, an anchored edge and a nested layout from the glue's README in under two minutes for four cents.

> **Superseded 2026-11-29, session 15.** The recommendation below was made against the bar ruling 3 set (ease for a small model) and it stands as what this trial showed. Ben ruled the fork on other grounds: "Okay, let's go ahead on it." The grounds are his own, quoted in [the direction note](2026-11-29-workbench-in-workbench-direction.md), and [the design probe](2026-11-29-workbench-design-probe-findings.md) bore them out. The plan is [the workbench language plan](2026-11-29-workbench-language-plan.md).

**Recommendation (superseded, above):** do not grow the Definition API for the workbench level now. The case for it is no longer ease; it is the kit-side gain the spike measured (a site, an Argument address, overrides and write-back for every glue literal), and nothing needs that yet. Park the fork in the backlog with that as its trigger: a workbench that needs a glue literal edited from the page (a draggable splitter, a Grip on a stacked view's offset).

## How to reproduce

```
scripts/workbench-trial/run.sh /private/tmp/wPQDbH-<form>-<model> <glue|dialect> <sonnet|haiku>

WORKBENCH_SETUP_ONLY=1 scripts/workbench-trial/run.sh /private/tmp/<fresh dir> <form> x
cp scripts/workbench-trial/runs/2026-11-29-<form>-<model>/{workbench.js,REPORT.md} /private/tmp/<fresh dir>/
/private/tmp/<fresh dir>/check.sh
```

The first runs a leg and records it under `scripts/workbench-trial/runs/`; a leg is a fresh `claude -p` and will not repeat exactly. The other three recheck a recorded leg: a record holds the leg's two files and not the packages, so they go into a freshly set-up folder (rechecked this way for the Haiku Dialect leg: no violations; the other three stand on the `check.txt` their own run recorded). Every figure in the table is from the leg's `metrics.json`, written by `record.js` from the transcript and `wall.txt`. The harness is at commit `25d7387`; the legs ran in parallel on 2026-11-29.

## What ran

One task for both forms (`docs/task.md`): an FM trio. Three voices of one package with independent cutoffs, a step sequencer that plays only the lead through a wire that renames two fields, a three-channel mixer, one shared depth Control, a declared clock, and a page of a stack in a column split in a row split beside tabs, with the mixer's meter anchored in a corner of the lead's face. The checker judges the composed record and a headless play of 120 frames, not the text; the rules are the same for both forms.

| | Sonnet, glue | Sonnet, Dialect | Haiku, glue | Haiku, Dialect |
|---|---|---|---|---|
| Finished, no violation | yes | yes | yes | yes |
| Massage | none | none | none | none |
| Own difficulty (of 5) | 2 | 1 | 2 | 2 |
| Wall time | 33 s | 37 s | 111 s | 98 s |
| Cost | $0.27 | $0.21 | $0.04 | $0.03 |
| Turns | 14 | 12 | 20 | 23 |
| Checker runs | 2 | 2 | 3 | 2 |
| Kit diagnostics met on the way | none | none | S405, in a probe it wrote on purpose | none |
| Lines of `workbench.js` | 46 | 40 | 34 | 34 |
| Gaps it reported | 1 | 0 | 3 | 1 |
| Documents it was given | 88 KB | 44 KB | 88 KB | 44 KB |

Every leg's first checker run failed only on the report it had not yet written (T360). The integrator read all four files; each is the reference solution in its form, give or take order and names.

## What each form made them guess

**Only the glue form:**

- **The generated views' names.** Both glue legs guessed `"controls"`: the glue's README showed `"<generated view>"` and listed no names. Sonnet reported it as its one gap; Haiku wrote a wrong name on purpose to make S405 print the list, which is its third checker run. The Dialect form's reference lists them, because its Grammar holds them as an enum. Fixed with this document: `kit/compose/README.md`'s Layout table now lists the names.

**Only the Dialect form:**

- **Node names** for the layout (`leadFace`, `left`, `right`, `cols`), which the form requires and the glue does not. Neither leg found it hard.
- **Two code families for what looks like one mistake:** Sonnet noticed that the semantics page gives S101 and S102 for a duplicate part where the reference gives B002 and G108. It did not hit either.

**Both forms, so findings about the kit and not the form:**

- **That a voice's cutoff needs no wire.** All four inferred it. The package's page says "the voice's own"; the kit's documents say "part-local" and `to`; nothing joins the two. A package's generated reference does not list its Controls at all (issue `nKloJ9`).
- **Which starting value the page shows** for a part-local Control whose declaration says 440 and whose param the Program sets to 1200. Both Haiku legs raised it; neither Sonnet leg did. No document says, and it was not checked here (issue `5ThcpK`).
- **Whether an Event input may be left unwired** (Haiku, glue). It may; the Seams section says so only for value inputs (issue `nKloJ9`).

## What the trial cannot say

- **It sat at the ceiling.** With every leg clean at difficulty 1 or 2, the task could not separate the forms. A harder composition (more parts, a cycle, a queue bound, a param wire) might; nothing here suggests which way.
- **One task, one run per cell.** A 13 s difference between two Haiku legs, or one checker run, is inside what a second run of the same cell would vary by. No cell was repeated.
- **The reading load differs by half**, and the Dialect legs' lower cost follows it. Part of that difference is the form (a reference in a package's shape against a README that grew with the kit) and part is the harness author's cut of which sections count as semantics.
- **The glue README holds worked glue** from M4; the Dialect documents have placeholder snippets only.
- **The same agent built the Dialect form, the task, both document sets and both references.** The Dialect reference is hand-written: by its author's estimate about a third is what a generator could emit from the Grammar.
- **Blindness was checked, not enforced.** `metrics.json`'s `outside` is empty for three legs; the Haiku glue leg wrote one backup of its own file to `/tmp`. All four legs read `check.sh`, and both Haiku legs read the packages' sources, against the brief's reading rule; by their reports and `outside`, none opened the checker, the references or the kit.
- **Two rules could not fail** on a real leg with these packages (the record's clock, and a cutoff reaching only its own voice in the record), so they tested nothing here.
- **Wall times are as recorded** by `run.sh`, with four legs running at once; they were not timed independently.

## What changed because of it

- `kit/compose/README.md` lists the generated views' names (this commit).
- Issues `5ThcpK` (a part-local Control's starting value) and `nKloJ9` (an Event input's requiredness; a package's generated reference omits its views and Controls).
- The spike's Rulings carry a pointer here. The fork itself is not ruled.

## For Ben

1. **The fork.** The recommendation is not to grow the API now, and to park the workbench Dialect in the backlog with its kit-side trigger. You would go ahead anyway if addresses and write-back for glue literals are wanted soon for their own sake; the spike's one-file section gives the measured cost (about 100 lines of workarounds, and the rule that a file holds one Program).
2. **A second, harder task** before deciding, if the ceiling makes this trial too weak to rule on. It costs about a dollar and one more task and reference; the harness takes it as it is.

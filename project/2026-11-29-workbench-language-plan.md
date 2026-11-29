# The workbench language: plan

*2026-11-29, session 15. Ben ruled the fork: "Okay, let's go ahead on it." This plan stages the work. It follows [the direction note](2026-11-29-workbench-in-workbench-direction.md)'s staging, changed by [the design probe's findings](2026-11-29-workbench-design-probe-findings.md).*

> **Imported into `job` on 2026-11-29.** The tracker is the plan from here: change a leaf with `job edit`, not this block. `job ls` shows the root, "The workbench language".

## The goal

The workbench level becomes a language built with the kit's own Definition API: a Dialect and a Grammar in `kit/`, with today's `kit/compose` analysis as its elaboration, and `compose()` retired. Ben's reasons, in his words: "the ability for us to iterate the Dialect itself and create a Workbench for Workbench, essentially dogfooding the DSL concept. It may suggest ways we need to make Grammar or Dialect stronger." Further out: a headless core, with the environment itself composed in the workbench language.

## What is ruled

All in [the spike's Rulings](2026-11-29-workbench-as-a-dialect-spike.md) unless said:

- The Definition API hosts a language whose values are Programs (ruling 8).
- One file per workbench (4). A part's name is a JavaScript identifier (5). Nesting stays parked (6).
- `compose()` retires outright when the workbench Dialect lands, after the view-is-the-web deletion (7).
- A layout tree is reopened: the API gains a recursive shape, and tree or flat is chosen for the workbench language after a dogfood with both available (9).

Still open with Ben, from the direction note: whether "defined entirely in the workbench DSL" means composing tools whose pixels are web views (the reading all twelve probe legs took) or a language for the tools' own interface; and whether a workbench for workbench designs plays the design live. Neither blocks stages 1 to 4.

## The order, and why

1. **Stage 1: the Definition API says what the probe and the spike could not.** Small gaps first (they help every Dialect and need no design), then a recursive shape (which needs one). It closes with a dogfood: the probe's `kit` arm rerun, and a leg that is not a workbench. The tree-or-flat decision waits on that dogfood.
2. **Stage 2: Programs and handles as argument values.** A design draft first, with two clients so the capability is not shaped by the workbench alone. The build is detailed from the draft.
3. **Stage 3: the workbench Dialect in the kit.** Waits on stage 2 and on the deletion plan.
4. **The host inventory** needs no ruling and runs beside stage 1.
5. **Stage 5** (a tool as a package, the default environment as a workbench Program) is named and not detailed: it waits on the inventory and on Ben's two open questions.

**Every contract names a workbench other than the founding ones** ([the overfit ruling](2026-11-27-founding-example-overfit.md)). For this plan: Page Layout (a document is a tree of boxes) for the recursive shape, and the Sequencer importing the synth, or Page Layout importing a font, for Programs as values. Both are in [the sketches](2026-11-27-workbench-sketches.md).

```yaml
tasks:
  - title: "The workbench language"
    desc: |
      The workbench level as a language built with the kit's own Definition API, then a headless core with the environment composed in that language. Ben ruled the fork on 2026-11-29. Plan: project/2026-11-29-workbench-language-plan.md. Direction: project/2026-11-29-workbench-in-workbench-direction.md.
    children:
      - title: "Stage 1: the Definition API says what the probe and the spike could not"
        children:
          - title: "Close the small Definition API gaps: a check that names a call, an exclusive bound, at least one in rest(), a data-only Dialect"
            ref: small-gaps
            desc: |
              Why: three blind agents building a workbench language with the kit, and the workbench-as-a-Dialect spike before them, each worked around the same small holes in kit/define. Each hole costs every language built with the kit, not only the workbench's. Closing them is the first step of the workbench language (plan: project/2026-11-29-workbench-language-plan.md).

              What: four additions to the Definition API, each with tests first, its diagnostics, and its lines in kit/API.md, kit/docs and kit/define/README.md.

              1. A construct's or root's check can place its error at a call. Today such an error lands on the Program's opening line, so "this pane is placed nowhere" points at line 2 and not at the pane. The spike's row 4 and the probe's Sonnet and Fable legs name it. The check needs a way to say which declaration is at fault.
              2. An exclusive bound on a number (`> 0`), where today `data("number", { min })` is inclusive only (the spike's row 9).
              3. `rest(spec)` can require at least one value (the Fable leg's gap 2).
              4. A Dialect for a language with no lambdas and no run need not declare `numberType`, `spaces`, `targets`, `slots` and `text(state)` (the spike's row 10; the Fable leg's gap 1). Decide what `text` is for such a language and say so.

              The evidence, to read before designing each: project/2026-11-29-workbench-as-a-dialect-spike.md ("What the Definition API could not express"), and the Gaps sections of scripts/workbench-design-probe/runs/2026-11-29-kit-{sonnet,fable,haiku}/REPORT.md.

              Already decided: the kit hardcodes no workbench's vocabulary, and each addition must serve a language that is not a workbench. Name one in each test (a document of boxes for Page Layout, a table's columns for the data tools).

              Out of scope: a recursive shape (its own leaf), a Program or a handle as an argument (stage 2), an option after a `rest()` (the Sonnet leg asked; say in your report whether it is cheap, and do not build it).

              Open, and yours to settle: the spelling of each addition. Keep the surface small: prefer an option on an existing helper to a new helper, and retire anything the addition makes redundant.

              Risk: the placement of a check's error touches how a call's site is recorded (kit/define/site.js, sites.js); the page's write-back depends on sites, so run the host's tests.
            criteria:
              - "A root or construct check can place an error at a named declaration's call, and a test shows the diagnostic's line is that call's"
              - "A number argument can be bounded exclusively, and rest() can require at least one value, each refused with a B code that says what to write"
              - "A Dialect with no lambdas builds without the five keys, and a test builds a Program in it"
              - "kit/API.md, the kit/docs pages and kit/define/README.md say each addition, with placeholders and no example names"
              - "npm test and npm run typecheck pass"
          - title: "Teach what three blind legs missed in the Definition API pages"
            ref: api-docs
            desc: |
              Why: three blind agents built a workbench language from kit/START.md, kit/API.md and kit/docs alone. All three wrote references as text ("lead.cutoff") resolved by hand-written checks, and two then had to require declare-before-use. The API did not force that: a `ref()` may sit inside a data shape and resolves forward there, with the kit's own B003 and did-you-mean. None of them found it, and the first spike did not either (its correction: project/2026-11-29-workbench-as-a-dialect-spike.md, "Corrected 2026-11-29", rows 2 and 5). The pages do not teach it where an author looks.

              What: the pages changed so a fresh agent finds each of these, then one blind check that it does.

              1. A `ref()` inside a shape, and that it resolves forward: taught where references are introduced, as the way to name "a thing, and something of it".
              2. What the record holds for a call with several arguments, and for a `rest()` after a `name()` (kit/docs/record.md; the Sonnet and Haiku legs logged to find out).
              3. `didYouMean`: exported, documented nowhere under kit/docs.
              4. `suggest`: the Fable leg reports that candidates are compared with the whole argument, so a suggestion for part of an address is never appended; the Sonnet leg reports the appended sentence needs the message's own full stop. Verify each with a probe first. Fix the page, or the behavior if the behavior is the surprise, and say which in your report.
              5. That an empty `slots: {}` is legal, if the data-only Dialect leaf has not removed the need to say so.

              The legs' own words: section 5 of each REPORT.md under scripts/workbench-design-probe/runs/2026-11-29-kit-*.

              Already decided: placeholders, not examples (kit/START.md, "Reading the snippets"): teach syntax with `<field>`-style snippets, since made-up names get copied. kit/API.md is long already: change a sentence before adding a section.

              Out of scope: new API.
            criteria:
              - "Each of the five is in the page an author reads for it, checked by quoting the sentence in the report"
              - "The two suggest reports are each confirmed or refuted by a probe, and the page or the behavior is fixed"
              - "A fresh Haiku agent, given only the pages and the question 'how do I let a Program name a part declared later, and one of its ports', answers with a ref inside a shape"
          - title: "Draft a recursive data shape for the Definition API"
            ref: shape-draft
            labels: [decision]
            desc: |
              Why: a Grammar cannot take a tree as an argument. A shape that names itself overflows the stack inside `defineGrammar` (a RangeError, not a D code), and a construct cannot be its own parent (D010). So every agent who has built a workbench language with the kit wrote the page as a flat list of named panes that refer to each other, while every agent designing without the kit (eight of nine) wrote a nested tree. Ben ruled that tree or flat should be a choice the language's designer makes, not one inherited from what the API cannot say (the spike's ruling 9). Findings: project/2026-11-29-workbench-design-probe-findings.md, "What the kit's shape cost".

              What: a dated draft in project/ of how a Grammar declares a shape that holds itself, short enough to dogfood before it is built. It must answer: how the shape is named and referred to; what a nested value's address and site are, since the page edits argument literals in place (kit/define/sites.js) and an override must reach a leaf five levels down; what `ref()` inside a nested value resolves against; what the record holds; the depth bound, if any, and its diagnostic; and the D code for a shape that recurses without a way to stop.

              It must serve a language that is not a workbench: Page Layout's document is a tree of boxes (project/2026-11-27-workbench-sketches.md). Write the draft's snippets for that reader as well as for a page of rows and columns.

              Already decided: placeholders in snippets, not examples. A smaller surface: if named nodes plus `ref()` already say everything a recursive shape would, say so plainly and recommend not building it; that is a legitimate outcome, and then the draft says what an author loses.

              Open, for Ben: the draft's recommendation. Bring it with the options passed over.

              Seams: kit/define/shapes.js, validate-grammar.js, sites.js, record.js; kit/docs/record.md.
            criteria:
              - "A dated draft in project/ answers each question above, with one snippet for a document of boxes and one for a page"
              - "Ben's ruling on the draft is recorded in it"
          - title: "Build the recursive data shape"
            ref: shape-build
            blockedBy: [shape-draft]
            desc: |
              Why and what: build what the recursive shape draft rules (the leaf before this one; its dated draft is in project/). Detail this leaf from the draft's Rulings before claiming it: the surface, the codes and the seams are the draft's to name.

              Known now: tests first; the self-referencing RangeError becomes a D code whichever way the draft goes; the page's write-back of a nested literal needs a test in the host.
            criteria:
              - "This leaf's description has been rewritten from the draft's rulings"
          - title: "Stage 1 dogfood: rerun the probe's kit arm, and a leg that is not a workbench"
            ref: stage1-dogfood
            blockedBy: [small-gaps, api-docs, shape-build]
            desc: |
              Why: the local ruling is to dogfood a design before it is locked, with a non-game leg. Stage 1 changed what a Grammar can say; the question is whether a fresh agent now says it.

              What: the design probe's kit arm run again on the kit as it now is (scripts/workbench-design-probe, `run.sh <dir> kit <model>`), Sonnet and Haiku, never Opus. Then one leg that is not a workbench: a blind agent builds a small language for a document of nested boxes (Page Layout's core) from the same pages. Read each hand-in by hand and write a dated findings doc.

              What to look for: does a leg write the page as a tree or as named panes, now that it may do either, and why; does it use a ref inside a shape or text addresses; do its whole-Program errors land on the call; which of the eight gaps of 2026-11-29 it still reports. Compare with the three records of that date under scripts/workbench-design-probe/runs.

              The integrator runs the legs; a subagent does not.
            criteria:
              - "Three legs are recorded under scripts/workbench-design-probe/runs, each checked clean or its violations listed"
              - "A findings doc in project/ compares them with the 2026-11-29 kit legs, gap by gap"
          - title: "Decide: the workbench language's page is a tree of values or a flat list of names"
            ref: tree-or-flat
            labels: [decision]
            blockedBy: [stage1-dogfood]
            desc: |
              The question: in the workbench language, is the page written as nested calls (rows holding columns holding views) or as named nodes that refer to each other, with one call choosing the root?

              For a tree: eight of nine blind designers without the kit wrote one; it reads top-down, as the page is described in words. For named nodes: each is addressable and gets a did-you-mean; one line can be altered alone; the spike's trial form used them and four blind legs composed a nested layout with them at difficulty 1 or 2. The Fable kit leg said it "would likely keep named panes anyway", at the cost that "a page reads bottom-up".

              What decides it: the stage 1 dogfood, where a leg may write either. Ben rules. Stage 3 waits on this.
            criteria:
              - "Ben's ruling is recorded in project/2026-11-29-workbench-as-a-dialect-spike.md's Rulings"
      - title: "Stage 2: Programs and handles as argument values"
        children:
          - title: "Draft Programs and handles as argument values, with two clients"
            ref: programs-draft
            labels: [decision]
            desc: |
              Why: a workbench language's arguments are other languages' Programs, and the Definition API has no argument that is one. The spike worked around it in about 100 lines (project/2026-11-29-workbench-as-a-dialect-spike.md, "The workarounds"), and all three blind kit legs of 2026-11-29 hit the same wall from the other side: none could read what a package declares, so each hand-copied or restated it. Ben ruled on 2026-11-29 that the API hosts such a language (the spike's ruling 8).

              What: a dated design draft in project/, to be dogfooded before it is built. It must settle:

              1. A Program as an argument value: the spec an author writes, what the kit keeps of the built part (its diagnostics, sites, handles), and how several Programs live in one file. Today `run` builds one Program per file and a second is B016 (the spike's W4).
              2. A handle as an argument value: `<part>.out.<port>` passed to a slot, typed by side, with its port checked against the part's Dialect by the kit.
              3. A check that can read the parts' declarations: today a check receives its own Program's record only (the spike's row 3), which is why kit/compose's analysis could not move into a Grammar.
              4. A reference to a member of a declared thing in general. Two kit legs asked for `ref` to reach "a knob of the package of program lead". Say whether handles as values dissolve this, or whether a language with no Programs in it (a table and its columns) needs a namespace computed from the record.
              5. A call's site when a surface wraps the generated builder (the spike's W3, V8 only): whether it goes away, and for whom it remains.
              6. A package's views, which have no handle today.

              Two clients, so the capability is not shaped by the workbench alone: the workbench language, and one combination from project/2026-11-27-workbench-sketches.md (the Sequencer importing the synth, or Page Layout importing a font). Write each client's Program in the draft as its author would.

              Already decided (the spike's Rulings): one file per workbench; a part's name is a JavaScript identifier; nesting a workbench in a workbench stays parked; `compose()` retires when the workbench Dialect lands, so the draft plans no second way to compose.

              Open, for Ben: the draft's recommendations. Out of scope: building any of it; the run and the scheduler, which stay beneath any language (the spike, part 3).
            criteria:
              - "A dated draft in project/ settles the six points, with each client's Program written out"
              - "A blind dogfood of the draft (Sonnet and Haiku, on paper or on a throwaway build) is recorded, and the draft is revised from it"
              - "Ben's rulings are recorded in the draft"
          - title: "Build Programs and handles as argument values"
            ref: programs-build
            blockedBy: [programs-draft]
            desc: |
              Build what the Programs-as-values draft rules (the leaf before this one; its dated draft is in project/). This is a placeholder: detail it, and split it by surface (kit/define, kit/package, the host's loader), from the draft's Rulings before anyone claims it.
            criteria:
              - "This leaf has been detailed or split from the draft's rulings"
      - title: "Stage 3: the workbench Dialect in the kit, and compose() retires"
        children:
          - title: "Write the view-is-the-web deletion plan: Draw, layers and the canvas stage"
            ref: deletion-plan
            desc: |
              Why: Ben ruled that views are the web: a view is a web element or a pure render function, and the layout that places views is in the glue. The older picture path (a Dialect's Draw output, the glue's layers, the host's canvas stage) is to be deleted, and `compose()` is timed to retire after that deletion. The deletion has been owed as a plan since session 13 and has no home in the tracker; its former parent closed itself.

              What: a dated plan in project/ with a tasks block: what is deleted and in what order, what each example and frozen trial record becomes (records stay records), which tests go and which are rewritten, and what a package that offers a picture does instead.

              Start from: project/2026-11-29-handoff-views-have-the-page-and-render.md, project/2026-11-29-view-contract-draft.md, project/2026-11-29-view-inventory.md and project/2026-11-29-render-legs-findings.md. Check each ruling you rely on has not been superseded.

              Out of scope: doing the deletion.
            criteria:
              - "A dated plan in project/ with a tasks block that imports with job import --dry-run"
          - title: "Move the workbench language into the kit as a Dialect, with kit/compose's analysis as its elaboration"
            ref: workbench-dialect
            blockedBy: [programs-build, tree-or-flat, deletion-plan]
            desc: |
              The spike's Grammar (scripts/workbench-dialect-spike) becomes the kit's own, on the API as stages 1 and 2 leave it, with none of the spike's workarounds; kit/compose's analysis becomes its elaboration; `compose()` and its builder retire outright, with the frozen trial records left as records and the tests migrated (the spike's ruling 7). Parts whose names are not identifiers are renamed (ruling 5).

              This is a placeholder. Detail it once stage 2 is built, the page's form is ruled, and the deletion is done: it will be several leaves.
            criteria:
              - "This leaf has been detailed or split"
      - title: "Inventory what kit/page/host decides that is in neither the composed record nor a package"
        ref: host-inventory
        desc: |
          Why: the direction Ben set on 2026-11-29 is a headless core, with the workbench's own environment (the editor, diagnostics, controls, the transport) composed in the workbench language like any other part. The cheap first step is knowing how much of today's host is decision and how much is wiring. Session 14 moved two decisions out of the host into the composed record (the clock source, which Controls a view may play); this finds the rest.

          What: a dated inventory in project/, in the manner of project/2026-11-29-view-inventory.md. For each thing `kit/page/host` decides (about 4,300 lines: `wc -l kit/page/host/*.js`), one row: what it decides, where (file and function), and where the decision would live if the host only wired: in the composed record, in a package, in a tool that is itself a part, or beneath any language (the run, the scheduler, the loader). Then: which facts about a run a tool-as-a-part would need as seams (the diagnostics, a Program's text and sites, the log, the status, the time) and which actions (pause, scrub, write back an edit), each marked as existing today or not.

          The twelve blind designers of 2026-11-29 each listed what a client needs from a core; their lists are a check on yours: project/2026-11-29-workbench-design-probe-findings.md, "What the core must offer".

          Already known, to test and not to assume: tools sit outside workbench time (an editor's text cannot be state the run rewinds), with the `page` part as precedent; a broken environment must not lock its author out (project/2026-11-29-workbench-in-workbench-direction.md, "What it would take").

          Out of scope: moving anything. Read-only.
        criteria:
          - "A dated inventory in project/ with a row per decision, each citing file and function"
          - "The seams and actions a tool-as-a-part needs are listed, each marked existing or missing with the evidence"
          - "Every count in it names the command that reproduces it"
      - title: "Stage 5: one tool moved out as a package, then the default environment as a workbench Program"
        ref: stage5
        blockedBy: [host-inventory, workbench-dialect]
        desc: |
          Named, not planned. The diagnostics view is the smallest tool that needs the run seen from inside. Waits on the host inventory, on stage 3, and on two questions open with Ben (project/2026-11-29-workbench-in-workbench-direction.md, "Open with Ben", 2 and 3): whether a tool's own interface is ever written in the workbench language, and whether a workbench for workbench designs plays the design live. Write its plan as a new dated doc when those are answered.
        criteria:
          - "A dated plan for this stage exists, or the stage is parked in project/backlog.md with what would un-park it"
```

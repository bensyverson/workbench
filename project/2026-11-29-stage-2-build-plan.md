# Stage 2 build: Programs and handles as arguments, port families, declared outputs

*2026-11-29, session 18, the integrator. This details leaf `4U1HUR` of [the workbench language plan](2026-11-29-workbench-language-plan.md) from the rulings in [the stage 2 draft](2026-11-29-programs-and-handles-as-values-draft.md) and [the holder outputs draft](2026-11-29-holder-outputs-draft.md). It decides nothing those drafts left to Ben.*

> **Imported into `job` on 2026-11-29 under `4U1HUR`.** The tracker is the plan from here: change a leaf with `job edit`, not this block.

## The goal

A language built with the kit can take another language's Program and its handles as arguments, read what that Program declares in a check, have ports that follow its own Program (`each`, `to`), and publish facts known at build (`declared`). A file that holds several Programs builds, and one that composes them runs. Stage 3 (the workbench Dialect, leaf `G6DvDO`) waits on this.

## The spec

**`scripts/holder-dogfood/draft-api.md`, parts 2 and 3**, is the API to build: the two drafts' "The draft API" sections as one page, cut by `scripts/holder-dogfood/cut.sh` after both were revised to the rulings (part 1 is built already). Where a leaf and that page disagree, the page wins and the builder says so. The drafts' Rulings sections say why; their "What I did not verify" sections list what no one has read in the code, and each leaf names the items it must settle.

## What binds every leaf

- **Holding is not composing** (Ben, 2026-11-29). Nothing is wired or stepped because a Program holds another. A holder's runtime pushes into its own outputs; a record crosses only on a wire the composing file states.
- **A holder never reads a held Program's record**: not in a check, not in its own record, not in its runtime.
- **A name that is not there is refused, never `undefined`**, with the names there are.
- **It must serve more than the founding examples** (DMG, fields, data) and more than the workbench language. Test fixtures are a routing language that holds instruments of two different languages (the Sequencer's shape) and a layout language that holds typefaces (Page Layout's shape). No fixture is a game, and none is named for an example package.
- **Docs teach with placeholders** (`<port>`, `<part>`), as the spec does. Each leaf writes its own lines in `kit/API.md`, `kit/docs/` and its module's README; `kit/API.md` is long, so change a sentence before adding a section.
- **Every new refusal's test also asserts what must still work beside it.** Codes "of its own" are the builder's to number; the report lists each.

## Decisions made here, by the integrator

1. **`.wireEach`, `.leave` and a member as a wire's end are built in `kit/compose` now**, though `compose()` retires at stage 3. The analysis (expansion, coverage, the plan's lines) is what stage 3 keeps as the workbench Grammar's root check; the two builder methods are thin. Passed over: waiting for the workbench Dialect, which would leave a family unrunnable and the built-kit dogfood without a file that runs Programs together. Ben would pick that if nothing new should land on `compose()`.
2. **One agent takes the `kit/define` leaves in order.** The seam map (session 18) shows the two halves share `grammar.js`, `handles.js`, `define.d.ts`, `codes.js` and `ports.js`; `handles.js` most of all.
3. **One agent takes `kit/compose` then `kit/run`**, because they share the composed record and one owner should change both ends.
4. **The port families leaf waits for the third deletion cut** (`gZxU8R`, Draw ports out of `kit/define/ports.js`), so a family is not threaded past code about to be deleted. The first two `kit/define` leaves do not touch `ports.js` and run beside that cut.
5. **In a composing file run by `callGlue`, a Program opened and never handed over is not judged yet.** `callGlue` does not go through `run`, so no run is current there. It becomes judged when the workbench language is a Grammar (stage 3). Passed over: teaching `callGlue` a second registry a stage before it retires.

```yaml
tasks:
  - title: "A Program and a handle as argument values, and ctx.programs"
    ref: values
    desc: |
      Why: a language built with the kit cannot take another language's Program or one of its handles as an argument, and a check cannot read what another Program declares. Every blind agent who built a workbench language worked around this, and stage 3 (the workbench Dialect) waits on it. Plan: project/2026-11-29-stage-2-build-plan.md.

      What: build part 2 of scripts/holder-dogfood/draft-api.md, sections "A Program as an argument", "A handle as an argument" and "Reading a held Program in a check". That page is the spec; read it whole first, and part 3 for where it is going. Two new argument specs exported from kit/define: `program("<ns>", { dialect? })` and `handle(<side or sides>, { of, kind? })`, each allowed at the top of `args` and inside any shape, with `ref("<ns>")` of a program() namespace taking the Program by value. Their record forms. The kit's checks at the call (B003, B004 as the page says, each with its fix). A Program keeps the Programs it was handed; `.check()` and `.build()` build and check each held Program once and report its diagnostics with the holder's, each at its own line; a holder is not built when a held Program is not. `ctx.programs` on every check: no `record`; a port as data (`seam`, `kind`, `fields` with `type`, `default`, `options`, `note`); strict on a name that is not there (a D code of its own, at the Grammar, listing the names there are); a slot's check sees the Programs handed over before that call, the construct's and root's see all.

      Already decided (the stage 2 draft's Rulings, Ben 2026-11-29): holding is not composing, so nothing here steps or wires a held Program; the holder's record keeps a held Program's name and Dialect, never its record; the `dialect` option; the call form of a nested value is parked and not built.

      Seams (verified by a read-only map, session 18): spec constructors in kit/define/tags.js; spec validation at the two `case "ref"`/`case "lambda"` sites in validate-grammar.js (`of` naming no program() namespace is D011 with a did-you-mean); matching in shapes.js (`matchShape`'s switch, `matchArg`) and record.js (`matchArgs`, `rematch`), with a new list on the found accumulator; `context()` in grammar.js builds `ctx`; a handle already carries `{ program, part, dialect, side, name, known, seam }` (handles.js). Fix on the way: an object shape whose keys are all optional accepts a builder or a handle as `{}`, because both are Proxies over `{}` that pass `isPlainObject` (shapes.js, the object branch): an object shape refuses both. lower.test.js holds a hard-coded list of B codes that a new code must join.

      Out of scope: a file with several Programs in `run`, and views (the next leaf, same agent); `each`, `to`, `declared`, member handles and families (a later leaf: do not touch kit/define/ports.js, which another agent is cutting Draw ports out of); kit/compose, kit/run.

      Open, and yours: the number of each new code; what a check that throws something other than the strict-read refusal does (today a throw escapes the builder call: say what you found and keep it unless the strict read needs otherwise); whether a seam judge is re-exported from kit/define for a check that compares a literal with a port's fields (the draft names the gap; build it only if `fields` and `options` do not already let a check do it, and say which).

      Risk: shapes.js's matcher memo is new (commit cd5ba90) and fail-closed. A Program or handle leaf must not be memoized by a key that ignores which Program holds it. Run kit/define's whole suite, and the host's write-back tests, since a handle leaf sits beside literal leaves the page edits.
    criteria:
      - "program() and handle() are taken at the top of args and inside a shape; each B003 and B004 of the spec has a test seen red first that also shows the fitting value accepted"
      - "A held Program's own diagnostic is reported once, at its own line, by the holder's check, and the holder is not built when a held Program is not (tests)"
      - "ctx.programs has no record; a read of a missing part, side member or key is refused with the names there are; a slot's check sees only Programs handed over before it (tests)"
      - "An all-optional object shape refuses a builder and a handle (a regression test seen red first)"
      - "The fixtures are a routing language holding instruments of two languages and a layout language holding typefaces; kit/API.md, kit/docs and kit/define/README.md teach it with placeholders"
      - "npm test and npm run typecheck pass"
  - title: "A file with several Programs, and a package's views known to its builder"
    ref: file
    blockedBy: [values]
    desc: |
      Why: with a Program as an argument, one file opens several Programs, and today `run` refuses the second (B016). And a `handle("view")` argument cannot be checked, because a builder does not know its package's views. Plan: project/2026-11-29-stage-2-build-plan.md.

      What: build part 2 of scripts/holder-dogfood/draft-api.md, section "A file with several Programs", and recommendation 9 of project/2026-11-29-programs-and-handles-as-values-draft.md (views known through defineUI). `run` (kit/define/params.js) accepts a file whose function opens several Programs and returns one: the returned Program is the file's; every other must have been handed to a program() argument of a Program of the file, judged when the function returns; one that was not is refused with a B code of its own that names it and the slots that take a Program. B016 keeps its one meaning (a second root where the first's Grammar takes none); B017 is unchanged. `$` answers the returned Program's params only, and build-time code that reads a held Program's param is refused with a code of its own. `run` returns the held Programs beside the record: `{ record, diagnostics, programs: { <name>: { dialect, record } } }`. A Program handed to two holders in one file is built once. An error the file's own code throws (a misspelled part is a ReferenceError) is placed at its first frame in the file. `defineUI(<builder>, …)` tells the builder's Grammar the views it declares, so `<part>.view.<view>` is `known` like a port, carries `label` and `frame`, and `handle("view")` checks it; with no UI defined for that Grammar the B003 says so and names `defineUI`.

      Already decided (Ben, 2026-11-29): `$` is the returned Program's; views are known through defineUI, not moved into the Dialect.

      Seams (verified, session 18): `noteRoot` in params.js is called by `Program.open` in grammar.js and holds one module-level run in `current`; B017 is judged at the end of `run`. defineUI (kit/define/ui.js) registers nothing on the builder today and returns a frozen UI with `views`; `viewSideOf` in handles.js makes every view handle `known: false`. kit/compose's `callGlue` does not go through `run`: leave it, a composing file's unheld Programs are judged at stage 3 (the plan's decision 5). kit/compose/glue.js's static scan for a handle tested as a condition (S301) belongs to any file that holds handles: move it to kit/define only if `run` can reach the file's text; otherwise report what it would take.

      Out of scope: the host's loader (a later leaf); kit/compose; port families.

      Open, and yours: two defineUI calls on one builder (the draft did not think it through: refuse the second, or say what you chose); how `run`'s override pass (`{ again }`) addresses an argument when a file holds several Programs (kit/define/sites.js): say what an address is and test one override into a held Program.

      Risk: `run` is the path every preset and test takes. A file with one Program must behave exactly as before, error text included.
    criteria:
      - "A file that opens three Programs and returns one builds, and run returns the held Programs; one opened and never handed over is refused with its own code, and B016 still fires where the first Grammar takes no Program (tests seen red first)"
      - "Reading a held Program's param at build time is refused; the returned Program's $ works as before (tests)"
      - "A view handle of a declared view is known and carries label and frame; an undeclared one is B003 with a did-you-mean; with no UI the message names defineUI (tests)"
      - "An override reaches an argument of a held Program in a file of several (a test), and the report says what the address is"
      - "kit/API.md, kit/docs and kit/define/README.md teach it with placeholders; npm test and npm run typecheck pass"
  - title: "Ports that follow the Program: each, to, declared, and member handles"
    ref: families
    blockedBy: [file]
    desc: |
      Why: a language whose outputs depend on what its Program declares or holds (a router with one output per input its marks name; a layout with one input per typeface) cannot declare them: a Dialect's ports are a fixed object. And a held Program has no way to publish a fact a holder's check may read, now that its record is closed. Plan: project/2026-11-29-stage-2-build-plan.md.

      What: build, in kit/define and kit/package, part 3 of scripts/holder-dogfood/draft-api.md: sections "A port per declared name", "An output per input your Program names", "An output known when the Program is built", the family rows of "Reading a held Program in a check", and the D and B rows of "What the kit checks". A port may take `each: "<ns>"` (one member per name the Program declares there) or, on an output, `to: "<ns>"` (one Event output per distinct input of a held Program that the holder names with a handle; the member is `<part>.<input>` and its seam is that input's). A value output may take `declared: (record) => <value>` in place of `from`, evaluated and checked against its seam when a Program lowers (D027). Handles: `<part>.out.<port>.<member>` exists once the Program has declared the name; a family where a port is taken, and a member where a family is taken, are B004; `handle(<side>, { of, family: true })`. `ctx.programs`: a family as `{ family, of, note, members }`, a `to` member's `to`, and `.value` of a declared output. What lowering hands on: the Program's members per family, so kit/compose and kit/run can read them without the record's meaning. kit/package/reference.js prints a family and marks a declared output "known when built".

      Already decided (the holder outputs draft's Rulings, Ben 2026-11-29): members, not fixed ports; a `to` family is for Event inputs, and every handle("in") place of its namespace takes kind "event" (D031 otherwise); a declared output, not a separate set of reads; in v0 a family is an Event output, an Event input or a value input, and a value output with members is not built.

      Seams (verified, session 18): ports are validated in kit/define/ports.js `declareSeams` (the key lists OUT_KEYS and IN_KEYS; an unknown key is D024 today); `dialect.seams.out.<port>` is `{ name, seam, seamText, from?, note }`; the handle Proxy's `get` throws S301 for any property it does not know, so a member must be let through, and `.param` already follows the Program (`paramSideOf` reads `program.declared()` on each access). A frame's `extent(record)` is the precedent for a Dialect function of the record evaluated at lower (port-lower.js).

      Out of scope: wires, `.wireEach`, `.leave` (kit/compose); queues, `events.<port>.<member>`, `inputs.<port>.<member>`, the default fill (kit/run); the host.

      Open, and yours: the shape of what lowering hands on for a family (name it in kit/define/README.md: the next leaf's agent codes against it); a member's seam taken whole from the input it names when a field carries one of the consumer's frame tags (the draft left it open: refuse a frame-tagged field in a `to` member for now with a code and a sentence, or show that it works, and say which).

      Risk: this leaf starts after the third deletion cut (leaf gZxU8R) has taken Draw ports out of ports.js; if you find Draw port code still there, stop and report. handles.js is fail-closed (S301): a member handle must still refuse being read as a value.
    criteria:
      - "each, to and declared are accepted where the spec says and each malformed use is D024, D031 or D027 as its table says (tests seen red first, each beside an accepted use)"
      - "A member handle exists after its name is declared, is B003 with a did-you-mean before or when misspelled, and still refuses a value read (tests)"
      - "Two calls that name one input share one to member; a Program that names none has none (tests)"
      - "ctx.programs gives a family's members, a to member's to, and a declared output's value; .value of an output that is not declared is refused (tests)"
      - "The generated reference prints a family and a declared output (a test on packageReference)"
      - "kit/API.md, kit/glossary.md (Port, Handle), kit/docs and the two READMEs teach it with placeholders; npm test and npm run typecheck pass"
  - title: "Wire a member: a member as a wire's end, .wireEach and .leave in kit/compose"
    ref: wires
    blockedBy: [families]
    desc: |
      Why: a port family is declared and nothing can deliver from it. The composing file must be able to wire one member, or state one line that stands for a whole `to` family's wires, and stay in control of each. Ben's test for it: "unless we give the user control, you're stuck with the automatic behavior". Plan: project/2026-11-29-stage-2-build-plan.md.

      What: build, in kit/compose, section "What a workbench Program writes" of part 3 of scripts/holder-dogfood/draft-api.md and the S rows of its "What the kit checks". A member handle is a wire's end like any port, with the wire's usual checks per member (S2xx, S112, S113, S116). `.wireEach(<family>, <options>?)` stands for exactly one `.wire(<member>, <the input it names>, <options>)` per member that no `.wire` starts from and no `.leave` names; the plan prints each. `.leave(<member>)`. A `to` member no line covers is a WARNING with a code of its own that names the member and the three lines that would cover it (Ben's ruling 5: not an error, so a half-composed workbench still runs). A member both wired and left is refused; `.wireEach` of a family with no member is a warning; `.wireEach` of an `each` family, or naming a Program that is not a part, is refused. The order of the three calls does not matter. The composed record carries each member wire as an ordinary wire, plus what kit/run needs to make a queue per member.

      Already decided: `compose()` retires at stage 3, and this is built on it anyway (the plan's decision 1): keep the builder methods thin and the expansion and coverage in the analysis, where stage 3 will call them from a Grammar's root check. A Program held by a part and also handed to `.part` is one part, built once.

      Seams: kit/compose/analyze.js, wires.js, queues.js, compose.js, codes.js, README.md. Read what kit/define's lowering hands on for a family in kit/define/README.md (the leaf before this one); if it lacks what you need, say so and add it there in the smallest way. The same agent takes the kit/run leaf next, because the two share the composed record.

      Out of scope: an input-side twin of `to` (the draft's option g, passed over); a wire that filters; kit/run.

      Open, and yours: the new S codes' numbers; where in the composed record a member wire's member is named.

      It must serve more than the founding examples: the tests compose a router with two instruments of different languages, and a layout with two typefaces wired member by member (an `each` input family, where `.wireEach` does not apply).
    criteria:
      - ".wireEach wires exactly the members no .wire starts from and no .leave names, with its options, in any order of calls, and the plan prints each (tests seen red first)"
      - "An uncovered to member is a warning naming it and the three lines; the record still builds (a test)"
      - "Each refusal in the spec's S rows has a test beside an accepted use; a member wire gets S112, S113 and S116 per member (tests)"
      - "kit/compose/README.md and kit/API.md teach it with placeholders; npm test and npm run typecheck pass"
  - title: "Run a family: a queue and an input per member, the default fill, a declared output on a wire"
    ref: run
    blockedBy: [wires]
    desc: |
      Why: a family is declared and wired and the run knows only fixed ports. Plan: project/2026-11-29-stage-2-build-plan.md.

      What: build, in kit/define/runtime.js and kit/run, section "In a runtime" of part 3 of scripts/holder-dogfood/draft-api.md. `events.<port>` of a family holds one list per member of the Program in force and no other key; a runtime's declared max is per member, per step (N002 per member); a push to a name that is no member is an N code of its own. `inputs.<port>.<member>` for an input family: the value, or an Event input's records. A record pushed to a `to` member is filled from the named input's defaults by the kit, not by the holder's runtime, which cannot read them. A `declared` output wired to a value input is read from the record in force with no step of its producer. A rebuild that changes a family's members: the run re-plans as it does for any rebuild, and a member that vanishes with a wire still on it fails the rebuild as a failed re-plan does (kit/run/README.md, "Re-planning on a rebuild"); if the code says otherwise, report before choosing.

      Already decided: replay of an input log gives the live run's state exactly, families included; a wire never computes (the fill is a default, as a wire fills today for a producer that lacks a field).

      Seams (verified, session 18, before the second deletion cut landed, so re-read): `ctx.events` is built in kit/run/part.js from the Event out ports and its max checked there (N002); `ctx.inputs` is built in kit/run/scheduler.js's instant, Event inputs through `delivery.take`; a runtime's `events` maxes are validated in kit/define/runtime.js (D033).

      Out of scope: kit/compose (the leaf before, same agent); the host.

      Open, and yours: whether the fill happens at the push or at delivery (say which and why; replay must not care); the new N code's number; whether a run checks a pushed record's fields against the member's seam (the draft found only counts checked: if nothing checks fields, add the check for a `to` member, where a wrong record reaches a stranger).

      Risk: the checkpoint and rewind copy a part's fields (kit/run/part.js, PART_FIELDS): per-member queues must be in what a checkpoint holds. Run kit/run's whole suite and its prerelease files.
    criteria:
      - "A router fixture pushes to two to members of different seams, each wired, and each consumer gets its records with defaults filled (an end-to-end test from a file through compose and the run)"
      - "A push to a non-member and a push past a member's max are each refused with a code; other members' records are unaffected (tests)"
      - "An input family reaches the runtime per member, and a declared output reaches a value input with no producer step (tests)"
      - "A run with families replays to the same state from its log, across a rebuild that adds a member (a test)"
      - "kit/run/README.md and kit/API.md teach it with placeholders; npm test and npm run typecheck pass"
  - title: "Load a file of several Programs on the page"
    ref: host
    blockedBy: [run]
    desc: |
      Why: the page loads either a composing file or one package example. A file whose Program holds others, and a composing file whose parts hold parts and wire families, must load, show their diagnostics at the right lines, and play. Plan: project/2026-11-29-stage-2-build-plan.md.

      What: kit/page/host/load.js and kit/page/preset.js load (1) a file that returns a Program holding other Programs: it builds through `run`, every Program's diagnostics show at their own lines, the returned Program plays alone and the held ones are not stepped (holding is not running); and (2) a composing file in which a part holds other parts and the file wires or `.wireEach`es its families: warnings (an uncovered member) show without stopping the run. Write-back of a literal in a held Program's call edits the right text.

      Seams (verified, session 18): the caller chooses the path: `loadWorkbench` → `glueFrom` → `callGlue` for a composing file, `loadPreset` → `presetFrom` → `examplePreset` (kit/page/preset.js, through `run`) for one Program; `reloadText` dispatches on `loaded.program.kind`.

      Out of scope: a presets chooser; any new view; the workbench Dialect.

      Open, and yours: whether path (1) needs anything beyond `run`'s new result; what the page shows for a held Program that nothing steps (say what you chose; the smallest honest thing is its diagnostics and nothing else).

      It must serve more than the founding examples: the two files under test are the router with its instruments and the layout with its typefaces, as test fixtures, not new example packages.
    criteria:
      - "Both kinds of file load in the host's tests, with a held Program's diagnostic at its own line and a warning that does not stop the run"
      - "A page edit of a literal inside a held Program's call writes back to that call (a test)"
      - "kit/page/host/README.md says what loads; npm test and npm run typecheck pass"
  - title: "Stage 2 dogfood on the built kit: a router, a layout and a composing file, blind"
    ref: dogfood
    blockedBy: [host]
    desc: |
      Why: the local ruling is to dogfood a design before it is locked. The paper dogfoods could not run anything; this one can.

      What: the integrator runs blind legs on the built kit, Sonnet and at least one Haiku per task, never Opus, each given kit/START.md, kit/API.md, kit/docs, the task, the rules and a check script, as earlier trial arms were (scripts/holder-dogfood's tasks orbits2, sheet2 and bench2 are the starting point; the packet now points at the kit's pages, not at draft-api.md). Two of the three tasks are not a workbench. Read each hand-in by hand; write a dated findings doc; revise the design and the pages from it, and rerun a leg if the change is large.

      What to look for: does a leg take a Program and a handle or fall back to text; does it reach for a held Program's record and what does the refusal tell it; `each` and `to` or fixed ports; `.wireEach`, `.leave` or each wire; does the uncovered-member warning get read; what a check needed and no declared output could carry.

      A subagent does not run the legs.
    criteria:
      - "At least six legs are recorded under scripts/holder-dogfood/runs, each run through its check script"
      - "A findings doc in project/ says what changed in the design and the pages, and what is open for Ben"
```

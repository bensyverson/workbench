# The workbench level as a Dialect: a spike

*2026-11-29 · leaf `lE1NU0` · a spike with evidence, not a build. Asked by Ben: "Do you think our conceptual boundaries are sound? Would it have been better to make the Workbench API 'just another DSL' so the agent just needs Workbench, Optics and Rendering and can combine them to create the finished workbench?" The code is in [scripts/workbench-dialect-spike](../scripts/workbench-dialect-spike/README.md); nothing under `kit/` changed. This document recommends and does not decide: the fork is Ben's.*

## The answer

**The boundary is sound underneath and under-modeled on top, and "just another DSL" is half right.** The half that is right: the glue is already a language (verbs, typed arguments, 35 codes, diagnostics with lines), and written as a Grammar with the Definition API as it stands, it builds **the same composed record** as the two real glues (deep-equal, line numbers aside), plays in the unchanged page host, and gets for free what every other level has and the glue lacks: a site and an Argument address for every literal (a split's fraction, an edge's offset), overrides under the text-equivalence invariant, and name checks with a did-you-mean. The half that is wrong: the Definition API cannot say what a workbench Program **means**. Its arguments are other Programs and their ports, and nearly all of its checks need other packages' declarations, which no Grammar check can see. So the spike's Grammar is 115 lines of surface, and 140 hand-written lines still hand the record to kit/compose, whose 541-line analysis is untouched. A workbench language is not "another" Dialect; it is a second kind of language, one whose values are Programs. It would be better only if the Definition API grows three or four things to host that kind honestly (the table below says which), and none of this session's four boundary bugs would have been prevented by it: they were contracts between the composed record and the host, not syntax. Recommendation: fix those contracts as data now (option A's list), dogfood the spike's surface cheaply before deciding (option B, stage 0), and do not go further (option C) until a workbench needs nesting.

## How to reproduce everything here

```
node scripts/workbench-dialect-spike/probes/api-limits.js   # probe 1
node scripts/workbench-dialect-spike/run.js                 # part 1
node scripts/workbench-dialect-spike/probes/nesting.js      # part 2
```

All run in Node on main at `e0d0753`; the last two end with `all assertions held`. `npm test` (3,719 pass) and `npm run typecheck` pass with the folder present. No browser was used.

## Part 1: the glue written as a Dialect

### What a workbench Program looks like

```js
import { workbench } from "workbench";

export default ($) => workbench("<name>")
  .clock("<display | audio | none>")
  .part("<part>", { package: "<package>", program: "<path of the part's Program file>" })
  .edge("<part>.<frame>", "<part>.<frame>", { scale: <n>, offset: [<x>, <y>] })      // or "fit", or an anchor
  .wire("<part>.out.<port>", "<part>.in.<port>", { rename: { … }, set: { … }, delay: true })
  .wire("page.out.<control>", "<part>.in.<input>")
  .stack("<node>", ["<part>.view.<view>", "<part>.view.<view>"])
  .tabs("<node>", ["<part>.view.<view>", "<generated view>"])
  .split("<node>", "<row | column>", [<fraction>, <fraction>], ["<node>", "<node>"])
  .show("<node>");
```

Each part's Program is a file of its own, exactly a package example (`export default ($) => <builder>("<part>")…`). That is the only way the API lets a Program hold another Dialect's Program (table, row 1), and it is the spike's main design consequence: **a workbench is 1 + N Program files, not one glue file.**

### What ran

| Evidence | Result | Where in `run.js`'s output |
|---|---|---|
| `examples/views/workbench.js` ported | builds; composed record deep-equal to the original glue's; plays two frames in kit/page/host's `createSession` with the layout `split` of `stack` and `tabs` | `=== port: views ===` |
| `scripts/camera-trial/fixtures/leg/workbench.js` ported | the same: deep-equal, plays, both views placed | `=== port: camera ===` |
| An FM sketch: two parts of the `voice` package and a `mixer` | builds and plays; the shared `depth` Control wired to both voices, `level` to the mixer, three views in a split | `=== port: fm ===` |
| A wrong wire, with a span | eight Programs with one mistake each; every diagnostic lands on the line of the workbench Program that holds the mistake (asserted by code; the line's text is printed) | `=== diagnostics with spans ===` |
| An Argument address on a split fraction | `siteOf(record, "arg.<name>.split#0:2[0]")` gives the line, the slot, the value and the Grammar's `min` | `=== an Argument address … ===` |
| An override of it | built with the override, the layout's fractions change and the record equals the edited text's; `-1` is refused with the Grammar's B004 naming the override; `0` with the slot's own check | same |
| An override of an edge's offset | `"<name>.edge#0:2.offset[0]"` moves the composed edge | same |

Sizes (`wc -l`): the views glue is 20 lines today; ported, a 14-line workbench Program and two part files (3 and 5). The camera glue is 32 lines; ported, 12 and two part files (7 and 17). The spike is `workbench.dialect.js` 15, `workbench.grammar.js` 115, `elaborate.js` 140, `load.js` 101.

### What the Dialect form gained

- **Sites, addresses and overrides for glue literals.** Today kit/compose's `.frame`, `.wire` and `split(…)` are plain calls that keep a line and nothing else, so an edge's offset or a split's fraction has no address, no override path and no write-back (by reading `kit/compose/compose.js` and `kit/page/writeback.js`; not run). In the Dialect form they have all three by the mechanism every Program has, with the invariant issue `BpoRVB` just closed. A draggable splitter, or a Grip that moves a stacked view, would be a declaration, not new host code.
- **Checks from the Grammar's data.** Wire options, edge forms and anchors are shapes (B004 with the key named); layout nodes are a namespace (B002 for a duplicate).
- **Three glue-only rules disappear**: S301 (a handle read or tested as a value, with its 113-line scan and its listed blind spots), S103 (the export's shape) and S104 (a glue has no `$`). They exist only because a glue is JavaScript holding handle objects. They go because parts moved to files and addresses became text, which has its own costs (next).

### What it cost

- **Two names that must agree.** A part's name is its own Program's opening name; the workbench Program repeats it. The spike checks it (`G304`), but it is a new way to be wrong.
- **Declare before use.** A slot's check sees the record so far, so a wire above its part, or a split above its nodes, is refused (`G102`, `G104`) where the kit's own `ref()` would resolve forward (rows 4 and 5).
- **Addresses are text.** `"<part>.out.<port>"` is checked only when the Program builds, with a did-you-mean the spike had to write by hand; a handle today is checked the same moment, so nothing is lost at check time, but the API gives no help.
- **kit/compose's messages speak the old surface.** Its fix lines say `.frame(<part>.frame.<frame>, …)`, and S112 says "already wired (line 74)", which is a line of `elaborate.js`. Row 14.

## What the Definition API could not express

Each row was met while writing or running the spike. "Gap" means worth closing in the API; "different" means the workbench level is genuinely not a leaf language there.

| # | What a glue says | What the API did | Verdict, and what it would take |
|---|---|---|---|
| 1 | A part: another Dialect's Program as a value | `.part(<builder>)` is B004 ("expected a string, got an object"); there is no shape for a Program (`data("program")` is D011). Worked around by naming the part's Program file | **Different, and the central one.** A language whose arguments are Programs needs either an argument spec for one (the kit builds it, keeps its diagnostics and sites, exposes its handles) or the file form made first-class (the loader resolves `program`, runs each through `run`). Either is a module system: medium, and it touches kit/define, kit/package and the host loader |
| 2 | A handle `<part>.out.<port>` as a typed reference across Programs | A handle as an argument is B004. `ref()` names one whole argument in this Program's namespaces; there is no compound ref. The spike uses text and redoes the split, the part lookup and the did-you-mean by hand (`address()`, about a dozen lines) | **Gap**, but it depends on row 1: a `ref` into another Program's declarations (`port("out")`) only means something once a part is a value the kit knows |
| 3 | Checks against other packages' declarations: S111, S201 to S208, S251 to S257, the queue bound S116 (which also needs runtimes), views (S405) | A slot's or root's `check` receives this Program's record only. All of these stayed in kit/compose, reached through `elaborate.js` | **Different.** This is the workbench level's whole meaning. The API could offer a hook (a check phase given the parts' built records and Dialects), but the 541 lines of `analyze.js` and its 1,400 neighbors are not generated by any Grammar |
| 4 | Whole-Program checks placed at a call (a cycle, an input wired twice, a required input unwired) | A root `check`'s diagnostic lands on the opening line (probe 5b: line of `workbench("<name>")`, not the wire's). `ctx.error` takes `arg`, never a call | **Gap, small, and it helps every Dialect:** let a root check name a call (by Ref id) |
| 5 | A wire or a layout above the thing it names | A slot `check` sees the record so far (probe 5a), so the spike requires declare-before-use; the kit's own `ref()` resolves forward (probe 5c) | **Gap**, closed by row 2's compound ref or row 4 |
| 6 | A part named as its Program is named | `name()` must be a JavaScript identifier, with no option; the reference lens part is `double-gauss` (B004). The spike takes a string and redoes uniqueness (`G107`), losing the namespace | **Gap, small** (a `name()` option), or rule that part names are identifiers (Ben's question 2) |
| 7 | The verbs `.frame`, and for nesting `out` and `in` | D031: a slot may not be named like the handles every builder has. The spike says `.edge`, `.offer`, `.accept` | **Different.** The handle sides are reserved because every Program is a potential part; a workbench Program is one too once nesting exists (row 12) |
| 8 | A layout tree (tabs of splits of stacks of views) | A self-referencing shape overflows the stack inside `defineGrammar` (a RangeError, not a D code: a small kit bug); a construct cannot be its own parent (D010). The spike names each node and refers to it by name | **Not a gap in the end:** named nodes are flat, addressable and arguably clearer. The RangeError deserves a D code |
| 9 | A positive fraction | `data("number", { min })` is inclusive; `> 0` needs a check (`G106`) | **Gap, trivial** (an exclusive bound) |
| 10 | Nothing about lambdas, state or text | `defineDialect` demands `numberType`, `spaces`, `targets`, `slots` (D001) and `text(state)` (D020) of a language with none of them: five lines that say nothing | **Gap, small:** a data-only Dialect. `text` is the interesting one: a workbench's text is its parts' texts, which only a run has |
| 11 | S codes | A Dialect's check may not use the kit's letters (`ctx.error` throws); the spike uses `G` | **Gap only if the kit owns this Dialect**, which it would |
| 12 | A workbench's own outputs and inputs (to be a part of another) | A Dialect's `ports` are fixed per Dialect; a workbench's are its Program's. The spike records them as plain slots and resolves them in `elaborate.js` | **Gap, medium.** Precedent exists: `.param.<name>` handles and a Draw output's max are per Program |
| 13 | A run | `defineRuntime` is `init` and `step` over one state that fits the Dialect's declared `state`. A workbench's state is its parts' states and its step is the scheduler | **Different.** This is the run beneath (part 3) |
| 14 | Diagnostics in the workbench Program's own terms | kit/compose reads each call's site from the stack and spells fixes in its builder's syntax; one message embeds another call's line; S102's fix teaches with a founding example's names (`maze("level")`, `level.out.picked`) | **Cost of option B, not an API gap:** kit/compose takes sites and surface spellings as data (about 100 lines). The founding-example names in S102 are a finding for the "placeholders, not examples" rule either way |
| 15 | The clock source | Says it fine (an enum slot). Judging it (`.clock("none")` beside a part that ticks, `G201`) needs the runtimes: row 3 again | Expressible; the check is elaboration's |
| 16 | A part's own Controls (one with `to` or `each`) | Not in the glue today either: the FM port's composed page part lists `depth`, `tag`, `level` and no `cutoff`; the host finds own Controls in each part's UI | **Neither form says it.** See issue `0LzVlH` below |

Not met, so not rows: lambdas in a workbench Program (there are none, by the "renames are data" invariant), and a glue-level `$` (the spike's workbench Program runs through `run`, so it could declare params; not tried).

## Part 2: can a composition be a part?

The probe places a Virtual Camera (the frozen Lens package plus the reference camera) in a larger workbench whose third part, a `meter` held in memory, sums the film the camera offers. Output: `node scripts/workbench-dialect-spike/probes/nesting.js`.

**Today: no.**

| Try | Result |
|---|---|
| A1. `compose("<outer>").part(<a composition>)` | `S102 .part({}): a part is a Program built with a package's Grammar`; nothing builds |
| A2. `<composition>.out.<port>` | a composition has no `.out`: its keys are `part, frame, wire, show, check, build, plan`, so the wire throws a TypeError before kit/compose sees it. The composed record's keys are `name, parts, wires, frames, show, layout`: no ports |
| A4. A package that wraps a composition and runs it in its own `step` | `K007`: a package imports only `"kit/define"` and its own files, so its runtime can reach neither kit/run nor another package (tried with `"kit/run"`, `"kit/compose"` and a package name) |
| A3. Flattening by hand: a JavaScript helper in the glue adds the camera's two parts, edge and wire to the one composition and returns its handles | **Works today.** After 1 s the meter read 1,536 film cells (48 by 32) with light above zero |

What stops true nesting, named: **ports** (a composition and a composed record have none); **the package format** (K007, and a Dialect's `state` and `ports` are fixed per Dialect while a composition's vary per Program); **names** (below). What does not stop it once the composition is flat: clocks, queues, frames and views all work in A3, because there is still one run, one frame graph and one layout. The page part is one per run in either form.

**With the workbench Dialect: yes by flattening, not by construction, and it hits one wall.**

| Try | Result |
|---|---|
| B1. `.part("<part>", { package: "workbench", program: "<path>" })`, the inner Program saying `.offer("<name>", "<part>.out.<port>")`, the outer wiring `"<part>.out.<name>"` and showing the part's own layout | builds and plays; same 1,536 cells; the composed record is the flat one. About 30 of `elaborate.js`'s lines |
| B2. Reaching past what the inner workbench offers | `G310 … the workbench '<part>' offers film`: the interface is checked, which the JavaScript helper of A3 cannot do |
| B3. The same inner workbench twice | `S101 two parts are named '<part>'`: a part's name is its Program's own opening name, in its own file, so a second instance repeats every inner name |

So nesting is not an argument for the Dialect by itself: flattening works today in a glue, with no kit change. What the Dialect form adds is an interface (offers and accepts, checked) and one file per level. What both need for more than one instance is for kit/compose to take a part's name, or a prefix, from the composition instead of from the part's Program; that is a kit/compose and kit/run change (addresses, the log, `why`) of unknown size, and it is the real nesting work. Each inner `.clock` is ignored in the spike: one run has one clock, the outermost Program's.

## Part 3: where the boundary is

### What must stay beneath any language

- **The run** (kit/run, 2,010 lines, `wc -l kit/run/*.js`): one workbench time in exact rationals, instants, the input log, replay, rewind, state hashes. It is what a workbench Program compiles **to**. Row 13: `defineRuntime` describes a part inside a run and cannot describe the run. Issue `EVZck1` lived here.
- **Seam types and the frame graph** (kit/seam, and kit/compose's analysis): the vocabulary two strangers' ports are written in must exist before either is loaded, so it cannot belong to a Dialect.
- **The loader and trust** (kit/package; the host's `load.js`, 363 lines): it boots the first Program, decides what a module may import (K007), hashes files, and imports trusted view code. It cannot be a Program, because it is what decides what a Program may reach. The spike confirms this from the other side: its part files needed a loader (`load.js`, 101 lines) that no Grammar provides.
- **The Definition API itself**, and the checks on what trusted view code sends (N012, N013).

### What each host special case would become

| Today | If the workbench were a Dialect |
|---|---|
| The page part and its Controls (`page.out.<control>`; kit/compose's `page.js`, 176 lines) | Unchanged underneath: still a built-in part judged against the parts' declared Controls. The Program only spells it as text. Own Controls stay the host's (row 16) |
| Generated views (`controls`, `diagnostics`, `editor`, …) | An enum in the Grammar instead of a string the layout functions look up; the host still draws them |
| The editor | **More work, not less:** one glue text becomes 1 + N files, so the editor needs a file switcher and `Loaded.source` stops being one string. In return every literal in every file has an address, so write-back is one mechanism |
| Run control | Unchanged. The declared clock becomes a field the host reads instead of an assumption (`requestAnimationFrame`) |
| Presets (`kit/page/preset.js`, 74 lines: one example wrapped as a one-part composition) | Converges: a part file **is** a package example, so a preset is a generated one-part workbench Program. This special case could retire |
| Diagnostics | The same list; the workbench Program's B and own codes join it |

### What would not get simpler

- **An agent authoring a language** still writes a Dialect, a Grammar, a runtime, a UI and a view module, plus the manifest. Nothing here touches that.
- **kit/compose's analysis** stays: of 2,304 lines (`wc -l kit/compose/*.js`), the builder, the glue scan, the glue loader and the site reader are 357 (`compose.js` 102, `glue.js` 113, `glue-load.js` 118, `site.js` 24). Those 15% are what a Dialect replaces.
- **The host** keeps layout sizing, view mounting, snapshots and events.

### What an agent composing packages reads and writes

| | Before | After (option B) |
|---|---|---|
| Documents | `kit/compose/README.md` (336 lines, 70,660 bytes, hand-written; about 85 lines of it are Layers, which the view-is-the-web plan retires), the Seams section of `kit/API.md`, each package's reference | the workbench language's reference (generated from its Grammar as a package's is, by kit/package's `packageReference`: not verified), the semantic sections of today's README (edges and anchors, wire options, queue bounds, the codes), each package's reference |
| Files written | 1 glue | 1 workbench Program + 1 Program per part |
| Concepts | `compose`; `part`; `wire` with 4 options and the param wire; `frame` with 3 edge forms; `show`; 3 layout shapes; the page; handles on 5 sides; 35 S codes; 3 glue-only rules (S103, S104, S301 and its scan's limits) | the same, minus handles as values and the 3 glue-only rules; plus addresses as text (3 forms), part files and their name agreement, declare-before-use, the clock |

Honest count: about even in concepts, one fewer kind of document only if the reference is generated, and more files. The gain is not fewer things; it is **one shape**: three references of the same form, three Programs written the same way, one family of codes and addresses. Whether that helps a small model is a dogfood question this spike did not ask.

## Against this session's evidence

Would a workbench Dialect have prevented each? Honestly:

| Issue | Prevented? | Why |
|---|---|---|
| `0LzVlH`: a view's `wb-control` reached Controls that were not its part's | **No.** | The host did not consult what it already had: which Control reaches which part is in the composed record's wires and each part's UI. A Dialect changes how the wires are written, not who checks an event from trusted view code |
| `BpoRVB`: an override patched in after the build | **No**, with a caveat. | The bug was in kit/define, and the glue path reused it. But the fix's reach is the point: whatever goes through `run` now has the invariant once. Glue literals do not go through it today and have no override at all; as a Dialect they inherit it (shown: the refused override) |
| `EVZck1`: no instant at 0 in a run of demand parts | **No.** | A scheduler rule, fixed in kit/run. A declared `.clock("none")` would have put the question in front of someone sooner (the Program says the run has no clock, so what makes the first instant?), and `G201` is a taste of that; the answer was still kit/run's |
| `829a3cf`: the page layout work | **No.** | CSS sizing in the host. Fractions become addressable; pixels stay the host's |

**Zero of four.** What the cluster shows is not a missing language. It is that the host holds decisions (which Control a view may play, what the first instant is, how a view's box is sized, which clock drives the run) that are **contracts between the composed record and whoever plays it**, and those contracts are not written down as data. That is under-modeling of the composed record, which sits beneath the surface language whichever way the surface is written.

## Against the standing constraints

- **[Delivery decisions](2026-11-23-delivery-decisions.md).** Nothing conflicts: a workbench Program and its part files are data files beside the unchanged wrapper; elaboration has no Node built-in and would run in the page. Token efficiency and small models are the constraint this could serve (one shape), unproven.
- **"The kit hardcodes no workbench's vocabulary."** The spike's Grammar holds only the kit's own words (the generated views, the three clocks). The FM port is the non-game, non-founding leg; it needed nothing the other two did not.
- **Smaller API surface.** Option B is only acceptable if `compose()`, `scanGlue`, `rewriteGlue` and `callGlue` retire. 23 files outside frozen trial runs import `"kit/compose"` (`grep -rl 'from "kit/compose"' --include='*.js' . | grep -v "node_modules\|/runs/\|workbench-dialect-spike" | wc -l`), and 62 kit test files call `compose(` (`grep -rl 'compose(' --include='*.test.js' kit | wc -l`): that is the migration.
- **Small models.** Not tested. The dogfood ruling applies before any of this is locked: a Sonnet and a Haiku leg, one of them non-game.
- **[The backlog](backlog.md).** Nothing there proposed or parked this. Four entries touch it: "Program-level UI" (2026-11-25, its trigger met), "timeless workbenches" (the `none` clock), "data across packages, and shared libraries" (Dialect imports, not built: the same wall as row 1), and "a default value for an optional slot" (an omitted `.clock`).

## Options

Lines are rough and are estimates, not counts, except where a count is given.

| | A. Leave the surface; write the contracts down | B. Make the glue a Dialect; keep the host and kit/compose's analysis | C. Go further: the workbench is a package |
|---|---|---|---|
| What | The composed record gains what the host now decides: the clock source; per view, the Controls it may play; and kit/compose gives its own calls sites and addresses for edge and layout literals | The surface becomes a Grammar; a thin elaboration feeds `analyze`; the API grows rows 1, 2 or 4, 6, 10 and 12's precedent | Ports per Program, nesting with prefixed part names, the page and the generated views as declared packages, presets as generated Programs |
| Kit lines | about 150 to 250, with tests | Grammar about 120 and elaboration about 150 (the spike: 115 and 140); API additions about 300 to 500 with tests; kit/compose sites and spellings as data about 100; host loader and a multi-file editor about 200; the migration above | unknown and large: kit/compose's and kit/run's addressing, the log, `why`, the host |
| Stages | 1 | 4: dogfood the surface; the API additions; build; migrate and retire | 5 or more, after B |
| Retires | nothing | `compose.js`, `glue.js`, `glue-load.js`, `site.js` (357 lines), S103, S104, S301, and probably `preset.js`'s wrapper (74) | also the page part's special case, perhaps |
| Fixes the session's bug class | yes, directly | no (zero of four) | no |
| Risk | adds a second, hand-made address scheme beside the Definition API's: the "do not keep two" rule argues against the sites half | the API grows a concept (Programs as values) for one client; more files per workbench; small models unproven | builds for a need (nesting) no sketch has shown, while flattening already works |

**Recommendation.** Three steps, in this order:

1. **A's contract half, now**, without A's sites half: put the clock source and each view's reachable Controls into the composed record. This is what the four bugs were, and it is needed under any surface.
2. **B's stage 0 only, soon**: a blind Sonnet leg and a blind Haiku leg write one non-game workbench (the FM sketch is ready) against this spike's Grammar and against today's glue, same task. It costs a harness and no kit code, and it answers the one thing that would justify B: whether one shape is easier for a small model than a second API. If it is not, B is not worth its API growth.
3. **Time B after the view-is-the-web retirement**, if it goes ahead: Draw, the layer and four S codes are about to leave the glue's vocabulary, and porting them first would be work thrown away.

Not C. Nothing needs nesting that flattening does not give.

## What I did not verify

- **Nothing in a browser.** The ports play in `createSession` with the test fixtures' fake context and frame source; no view element was mounted.
- **Write-back** of a workbench Program's literal by kit/page's `writeBack`. `siteOf` gives the place and bounds, so it should work; it was not run.
- **Previews and rebuilds.** The spike hands the session `rebuild: null`, so a Grip's or a Control's preview of a part's argument, and a build-time param edit, were not exercised.
- **A part's `$`.** Part files are called with a frozen empty object, so a build-time read of a param is `undefined`, silently: the fault the glue loader fixed in review M2. A real build would run each part through `run`.
- **Per-part module scope.** kit/compose builds every part with one `BuildOptions`; parts in separate files have separate scopes. No ported part has a lambda that reads a top-level binding, so this did not bite, and it would.
- **A blind leg**, of any model. Every judgment above about ease is mine.
- **`packageReference` on the workbench Grammar**, so "the reference is generated" is a claim about the mechanism, not a result.
- **The cost of placing diagnostics.** `elaborate.js` checks every prefix of the calls to find which call brought each diagnostic: quadratic, fine for 12 calls, not measured beyond.
- **Warnings** (S116, S120, S206) through the placement; only errors were asserted.
- **Line counts for options A, B and C** are estimates. The counts that are counts name their command.
- **That today's glue literals have no address** is from reading `kit/compose/compose.js` and `kit/page/writeback.js`, not from a run.

## Questions for Ben

1. **One file per part, or one file per workbench?** The file form works with the API as it is and makes a part a package example; the one-file form needs Programs as argument values (row 1). Which reads better to you, and to a small model?
2. **May a part's name be required to be an identifier?** It would give the workbench Grammar `name()` and `ref()` for parts (rows 2, 5, 6), at the price of renaming parts such as the reference lens.
3. **Should the Definition API host a language whose values are Programs**, or stay an API for leaf languages with the workbench level as its one hand-built client? This is the fork.
4. **Does any sketch need nesting**, more than once per workbench? If not, option C has no customer and flattening by a helper is enough.
5. **If B goes ahead, does `compose()` retire outright**, with the frozen trial records left as records and the 62 test files migrated, per "do not keep two"?
6. **Is step 1 (the clock and the reachable Controls in the composed record) worth doing regardless?** I think yes; it is the only item here that answers the session's bugs.

## Rulings (Ben, 2026-11-29)

The integrator put the recommendation to Ben in session as three steps, with one change to step 2; Ben: "Ok sounds reasonable." Read as accepting each (the integrator's reading; he had not yet read this document's text, and the six questions above stay open except as said here):

1. **The contracts go into the composed record now, whichever way the surface goes**: the clock source, and which Controls each view may play (question 6: yes). Leaf `y0oBwd`; the dogfood is leaf `wPQDbH`.
2. **Then a blind dogfood with no kit changes**: a Sonnet and a Haiku leg build one non-game workbench (the FM sketch) twice, with today's glue and with this spike's Grammar. **Changed from this document's step 2:** the spike's Grammar first gains a throwaway form of a Program as an argument value, inside `scripts/workbench-dialect-spike` and not in the kit, so the leg compares today's glue with the one-file form that would ship, not with the one-file-per-part workaround. Otherwise a loss could be the workaround's and not the idea's.
3. **The Definition API grows the two argument kinds (a Program as a value, a typed handle to its port) only if that leg favors the Dialect.** Until then question 3, the fork, is not decided, and option C is not pursued.

## Rulings on the open questions (Ben, 2026-11-29, session 14)

The integrator put questions 1 to 5 to Ben with a recommendation each. His answers, quoted:

4. **Question 1: one file per workbench.** "Yes, we can confirm one file, and only complicate if we need to." The file-per-part form is not kept as a second way.
5. **Question 2: a part's name is a JavaScript identifier.** "Yes, it should be." By the integrator's reading it is acted on (the hyphenated parts renamed, `double-gauss` among them) only if the fork goes ahead; the dogfood's Grammar uses identifiers from the start.
6. **Question 4: nesting stays parked.** "We can park it for now. I will tell you that one potential way this will go is pretty meta: creating a workbench for different workbench designs." Option C is not pursued; the parked item and what un-parks it are in [the backlog](backlog.md) under this date.
7. **Question 5: `compose()` retires outright if the fork goes ahead.** "Yes, we should lose it if the fork goes ahead." By the integrator's recommendation, not restated by Ben: timed after the view-is-the-web deletion, with frozen trial records left as records.

**Still open:** question 3, the fork, waits for the dogfood (ruling 3 above). The integrator proposed its bar, that a tie goes to today's glue and the Dialect form wins only if the Haiku leg needs visibly less massage or guesses less; Ben has not answered that.

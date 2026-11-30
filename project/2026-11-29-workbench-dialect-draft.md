# The workbench language as a Dialect in the kit: a draft

*2026-11-29, session 18, leaf `G6DvDO`, written by a subagent (`stage3-draft`) from main at `554f3ae`. A design draft, not built and not ruled. It is stage 3 of [the workbench language plan](2026-11-29-workbench-language-plan.md): the workbench level becomes a Dialect and a Grammar in `kit/`, `kit/compose`'s analysis becomes its root check, and `compose()` retires. The part headed "The draft API" is written to be handed to blind agents before anything is built. Ben's rulings go in the last section.*

*Rulings relied on, each opened and read as standing on this date. [The spike's](2026-11-29-workbench-as-a-dialect-spike.md) 4 (one file per workbench), 5 (a part's name is an identifier), 6 (nesting parked), 7 (`compose()` retires outright, records stay records), 8 (the Definition API hosts a language whose values are Programs) and 10 (the page is a tree whose leaves name declared things); its 3 is superseded by its 8. [The stage 2 draft's](2026-11-29-programs-and-handles-as-values-draft.md) rulings of session 17: holding is not composing; `$` answers the returned Program's params only; a holder's record keeps a held Program's name and Dialect, not its record; views are known through `defineUI`; the call form is parked. [The holder outputs draft's](2026-11-29-holder-outputs-draft.md) rulings 1 to 5: port families, `.wireEach` with `.leave`, `declared` outputs with `record` out of `ctx.programs`, an uncovered `to` member is a warning. [The deletion plan's](2026-11-29-view-is-the-web-deletion-plan.md) ruling on `KIT_VERSION` ("We're in build mode with no consumers"), which left the version question to this leaf. [The overfit ruling](2026-11-27-founding-example-overfit.md). Ben's words of today on stacked views and the pointer (issue `TarsN5`, its note): pass-through by default, and "we may want a modifier/builder method that makes a view opaque and/or makes it ignore hits"; that one is not ruled and is question 7.*

> **Corrected 2026-11-30, leaf `4Ghw8P`:** stage 2 is built; what that changes is under "What stage 3 needs of stage 2". The paragraph below, and "What the kit does today", are as of `554f3ae`.

*It stands on stage 2 as [`scripts/holder-dogfood/draft-api.md`](../scripts/holder-dogfood/draft-api.md) states it. Stage 2 is being built: its first two leaves are claimed and the rest are not started (`job show 4U1HUR`). Where this design needs something that page does not say, it is listed under "What stage 3 needs of stage 2", which is the part of this draft that can still change what is being built.*

## The recommendation

1. **The workbench language is the kit's own language, in `kit/workbench`, and it is the one language whose Program the run reads.** There is no declared way for another language to say "this slot is a wire". A Program is a workbench Program when its Dialect is the kit's workbench Dialect, by identity, and nothing else makes one. Holding stays not composing for every other language.

> **Corrected 2026-11-30** (review of the built module): a workbench Program is one of the kit's workbench **Grammar**, by identity. The Dialect alone would not do, since anyone may write another Grammar over it.

2. **The composed record is what the workbench Grammar's root check planned.** The analysis runs once, as the root check; it reports each diagnostic with `at`, and keeps the composed record and the plan lines beside the built record. `composedOf(<record>)`, exported by `kit/workbench`, reads them. No new phase, no second place for checks, no lowering hook in the Definition API.
3. **The check reads `ctx.programs` for everything a language offers another, and the kit's own door for what only the run needs.** Three facts move into `ctx.programs` for every language, because they are a Dialect's own declarations (an input's `required`, `default` and `delivery`; a frame's `extent` for the Program as built; the Dialect's `edges`). Four stay kit-only, read through one function a package cannot import (K007): the part's built record, its package's Controls and view elements, its runtime's clock and per-step maxes, and its package version.
4. **A package tells its Grammar what it has when its modules load.** `defineUI(<builder>, …)` registers the whole UI (stage 2 registers its views), and `defineRuntime(<builder>, …)` registers the runtime. `options.packages` and `options.runtimes` stop being threaded through the composing call, and "pass the loaded packages" stops being a fix line.
5. **The page is a word of the language, not a part a Program declares.** `page.out.<control>` keeps its spelling and is plain data from birth, `{ control: "<control>" }`, taken by a second form of a wire's producer. It needs nothing of the Definition API. The generated views are words too, an `enumOf` in the page tree.
6. **The page tree is one argument of `.show`**, as ruling 10 has it: `split`, `tabs` and `stack` nodes, and leaves that are a part's view handle, a part (its own layout), or a generated view's name. A stacked view lets the pointer through outside its marked elements by default, and a stack item says otherwise with one three-valued key, `hits`.
7. **A composing file is a Program file.** `export default ($) => { …; return workbench("<name>")…; }` runs through kit/define's `run`. A part opened and never handed over is finally refused. The workbench Grammar declares no params, so a build-time read of `$` is kit/define's own B003. The host's two load paths become one path with two ways to find the text.
8. **The S meanings a Grammar's shapes and `handle()` now cover retire into B codes** (S101, S103, S104, most of S102, S111 for a part's member, most of S405, half of S122; the table is under design 2); S301's scan and trap move to kit/define, where any file that holds handles needs them. The S codes that judge a wire, an edge, a queue or a clock stay, with their numbers.
9. **`compose()`, its builder, `glue.js`, `glue-load.js` and `site.js` are deleted in the leaf that lands the Grammar's last test.** Tests move to the new form; the 56 record files that call `compose()` stay byte for byte and are loadable at their commit only. `KIT_VERSION` does not rise for this: `compose()` was never something a package declares.
10. **Dogfood on paper first, then build in six leaves.** Six blind legs (Sonnet and Haiku), two composing workbenches that are not founding examples and one writing a package that must be composable.

## What the kit does today

Rows 1 to 8 are printed by the first probe in the appendix, rows 9a to 9f by the second, both on main at `554f3ae` (stage 2 is not on main: `program` and `handle` are not exported by `kit/define/index.js`). Row 10 is the third script. Rows 11 and 12 are greps, given in the row.

| Case | What the kit answered |
|---|---|
| 1a. `defineDialect({ name: "<name>" })`, nothing else | accepted (stage 1's data-only Dialect) |
| 1b. A Program of it, built and lowered | the record is `{ name, clock }`; `lower()` gives `environment, lambdas, helpers, diagnostics, states, params`, all empty: lowering has nothing to say about a language with no lambdas |
| 2. A slot named `part`, `wire`, `edge`, `view`, `param`, `show`, `clock`, `leave`, `wireEach`, `plan`, `lower` | accepted |
| 2. A slot named `frame`, `out` or `in` | `D031 … named like the handles every builder has`. So the verb is `.edge` |
| 2. A slot named `check` or `build` | `D010 … takes the name of a method every builder has` |
| 3a. What a root check is handed | `ctx` has `program, state, nodes, error`. Nothing of the build options, the packages or the runtimes |
| 3a. `ctx.error("S112", …)` in a check | throws: `a check's code 'S112' must be the Dialect's own letter … not one of B, C, D, H, J, K, L, N, P, S, …` |
| 3a. `ctx.error("<code>", …, { at: { slot: "wire", index: 1 }, severity: "warning", from, to, fix })` | placed at the second `.wire` call's line (right); `severity` is `error`; the diagnostic's keys are `code, severity, message, tip, fix, loc, range, file`: no warning, no `from` or `to` |
| 4. A root opened as `"coin-bursts"` | accepted: a root's opening name is any non-empty string, so the composition-name rule is not the Grammar's |
| 5. `ref("part")` given `"page"` with no such part | `B003 … there is no part 'page'` (the spike's W5) |
| 6. `run(fn, { build: … })` | `TypeError: … unknown key 'build'; it takes { values, args, scope, sources, buildTime, buildTimeBindings, keywords, shadowed, file }`: `run` has no door for packages or runtimes |
| 7. `packageReference` of the data-only Dialect | `No ports or frames: nothing can be wired to this package.` The generated reference prints seams only, so the workbench language's reference is written by hand |
| 8. `compose("<name>").part(<a part named "double-gauss">)` | no diagnostics; the composed record's keys are `name, clock, viewControls, parts, wires, frames, show` and a part entry's `name, dialect, record` |
| 9a. `run`: build-time code reads `$.<param>` and the Grammar has no param slot | `B003 … build-time code reads the param '<param>' before the Program declares it`, no record |
| 9b. The same read in a glue | `S104 … a glue has no params` |
| 9c. `run`: a part opened and never handed over, then the root returned | `B016 … opens a second Program` (stage 2 gives this its own code) |
| 9d. The same file through `callGlue` | **composes, no diagnostics**: the stray Program is silent today (the stage 2 plan's decision 5) |
| 9e. A workbench literal through `run` | `siteOf(record, "arg.<name>.edge#0:2.offset[1]")` gives the call's line and the value; `run(fn, { args: { "<name>.edge#0:2.offset[1]": 16 } })` builds the record with 16 there |
| 9f. A part and a workbench Program of one file, both opened as `"w"` | both build; each Program's addresses begin `w.`: an address does not say which Program of a file it is in |
| 10. Files that call `compose(`, `callGlue`, `rewriteGlue` or `scanGlue`, outside `kit/compose`'s own modules | 74 test files (kit/run 39, kit/compose 16, kit/page 10, kit/define 4, three harnesses 5), 37 code files (examples 3, kit/page 4, kit/define 2, harnesses 28), 56 record files under a `runs/` or `massaged/` folder |
| 11. Where `kit/compose` reads something of a part that `ctx.programs` does not offer | 33 lines in six files: `grep -n "\.record\b\|lowerRecord(\|uiFor(\|uiOf(\|rateOf(\|declared()\|valueReadsOf(\|BUILT_WITH\.\|versionOf(\|program\.analyze\|program\.build\|\.extents\[\|clockOf(\|\.seams\b" kit/compose/{analyze,layout,queues,param-wires,page,view-controls}.js`. The table under "The root check" sorts them |
| 12. Living parts whose name is not an identifier | `lensbench("double-gauss")` in four files under `scripts/camera-trial/fixtures/leg` (`grep -rln 'lensbench("double-gauss")' scripts examples kit`, records left out by hand). The dot test (`grammar("a.b")`, `kit/compose/test/page-scoped.test.js`) retires with S102's dot rule |

What the rows say:

- **The Grammar can hold the whole surface today** (rows 1, 2, 9e), as the spike showed with workarounds. What it cannot hold is the analysis: a check gets no packages, no runtimes, no warning, no S code and no sides (rows 3a, 6).
- **A composing file is the one Program file `run` does not judge** (9c against 9d).
- **Lowering is the wrong home for the composed record** (1b): `lower()` is generated from lambdas, and a workbench Program has none.

## The four designs, and why

### 1. How the language's slots become the kit's wires

| Option | Verdict |
|---|---|
| **A. The workbench language is the kit's own. Its root check is the analysis, and keeps the composed record beside the built record** | **Recommended.** One composer, in `kit/`. The check is where every other language's whole-Program rules already live, `at` places each diagnostic at the author's call, and kit/define already keeps facts beside a record (`GRAMMARS`, `BUILT_WITH`, a record's sites). `composedOf(record)` is a read, not a second analysis |
| B. A declared role on any Grammar's slot (`role: "wire"`, `role: "part"`), so any language composes | Passed over. It is "holding is composing" by another door, which Ben ruled against, and it makes as many ways to compose as there are languages. A workbench for workbench designs (ruling 6's direction) is a language whose Programs describe workbench Programs; it does not need to be a second composer |
| C. A hook in the Definition API: `defineDialect({ elaborate(record, programs) })`, run after the checks | Passed over. The stage 2 draft passed over the same phase for checks. Planning a wire is checking it (the conversion exists only when no S251 does), so the hook would hold the checks too, with its own rules for sites |
| D. The analysis outside the Grammar: `composed(run's result, options)` over `result.programs` | The strongest alternative. It needs no kit-only door, since `run` already returns each held Program's record to the host. It costs: a workbench Program's own `.check()` says nothing of its wires, the S codes arrive from a second call, and each is placed by an address looked up after the fact (the spike's W6) |

**What the composed record is produced from.** The workbench Program's record (its parts by name, its wires and edges as handles' record forms, its page tree as written), the held Programs as the kit built them once, and what each part's package registered. **By what:** the root check of the workbench Grammar, kit code in `kit/workbench`.

**What makes a Program a workbench Program:** `dialect === <the kit's workbench Dialect>`. The host asks `isWorkbench(<record>)`. A Program of any other Dialect that holds Programs is built and checked and steps alone.

**When Ben would pick another.** D if no kit-only read may exist at all (question 1). B never under the standing ruling. C if a second language that compiles to something other than Kernels appears; then the hook is designed for two clients.

### 2. The analysis as the root check

**What the check needs that a check cannot do today**, each probed in row 3a:

| Need | For | Recommended |
|---|---|---|
| A warning | S116 with a policy or on a page wire, S118, S120, S121, S206, an uncovered `to` member, a `.wireEach` that wires nothing | `ctx.warn(code, message, options)`, for every language. Both bench legs of the holder dogfood made a warning an error because "a check has no warning" |
| The kit's letter | every S code | a kit-owned Grammar may report the kit's letters. Not public: a package's code stays its own letter |
| Both sides | "Every S diagnostic about a wire or an edge carries both sides" (`from`, `to`) | the same kit-owned permission lets a diagnostic carry extra fields. Not public until a package asks |
| A `fix` that is advice | every S fix line | S fix lines become `tip` (kit/define prints `fix` as `fix: write <fix>`). `formatDiagnostic` prints a `tip` as the fix line |

**Every read of a part that `ctx.programs` does not offer today, and what replaces it.** "Public" means it is added to `ctx.programs` for every language; "kit" means it is read through `held(ctx)`, a function of `kit/define` that `kit/define/index.js` does not export, so no package can import it (K007).

| Where (kit/compose) | What is read | Replaced by |
|---|---|---|
| `analyze.js` 66, 103, 160, 183, 245, 252, 315, 454 | `dialect.seams`: a port's parsed seam, `seamText`, a frame's `dims` | `ctx.programs.<part>.out`, `.in`, `.frame` as stage 2 gives them; the parsed form by kit/seam's `parseSeam` of `seam` |
| `analyze.js` 315, 360, 454 | an input's `required` and `delivery`; a value input's `default` | **public, missing from stage 2's page**: `ctx.programs.<part>.in.<input>` gains `required?`, `default?`, `delivery?` |
| `analyze.js` 72, 77 | `program.analyze()`, `program.build()` | stage 2: the kit builds and checks each held Program once. The check does not build a part |
| `analyze.js` 78 | `lowerRecord(program.g, record)` and its diagnostics | **missing from stage 2's page**: the kit lowers each held Program once, reports its L and D027 diagnostics as it reports its B ones, and a part that does not lower is not judged |
| `analyze.js` 82, 195, 298; `layout.js` 161, 171 | `lowered.seams.extents` | **public**: `ctx.programs.<part>.frame.<frame>.extent`, the box for the Program as built, absent when the frame declares none. Page Layout placing a figure needs the same fact |
| `analyze.js` 83 | `lowered.seams.edges` | **public**: `ctx.programs.<part>.edges` |
| `analyze.js` 117; `param-wires.js` 27 | `program.declared()`, a param's seam | `ctx.programs.<part>.param`, as stage 2 gives it |
| `analyze.js` 87, 386; `layout.js` 105, 130; `page.js` 121; `view-controls.js` 30 | the package's UI: its Controls, each view's `element`, `module`, `render`, `fit`, its own `layout` | **kit**: `held(ctx).<part>.ui`, the UI `defineUI` registered. A view's `label` and `frame` are public already |
| `analyze.js` 351, 437; `queues.js` 104; `param-wires.js` 55 | the runtime's `clock(record)` and per-step maxes | **kit**: `held(ctx).<part>.runtime`, registered by `defineRuntime`, with the built record |
| `analyze.js` 359, 450, 451 | the part's built record, into the queue bound and into the composed record's `parts` | **kit**: `held(ctx).<part>.record`. The run needs it; no check of a stranger does |
| `analyze.js` 49 (`versionOf`) | the package's version, for a side's text | **kit**, from the host through `run`'s options when it has loaded packages; absent otherwise. Nothing but a message reads it |
| `analyze.js` 411 | `valueReadsOf(program)`, for S301 | moves to kit/define: see "The file" |
| `analyze.js` 462, 463 | `BUILT_WITH`, so a call one helper makes for two parts counts as two | `run` sets it for every Program of a file |

**Placing every S diagnostic.** Each is about a call of the root construct, so `at` reaches it (row 3a):

| Diagnostics | Placed at |
|---|---|
| a wire's: S112, S114, S2xx, S25x, S116, S118, S205 to S208, S111 for a page Control | `{ slot: "wire", index }`; a wire that `.wireEach` stands for, at that `.wireEach` call, naming the member |
| an edge's: S253, S256, S257 | `{ slot: "edge", index }` |
| a part's: S113, S119, S120 | `{ slot: "part", name: "<part>" }` |
| a loop's: S115, S117 | the first wire of the loop, as today |
| the clock's: S122, S123 | `{ slot: "clock" }` |
| the tree's: S251, S256, S405 | `{ slot: "show", arg: 0, path }`, the path to the node or the leaf, so the message opens with the place as B004 says it. A leaf is not a node (`ctx.nodes` gives shapes), so the check walks the tree itself and writes the path |
| S121, and the workbench's name | the opening line (no `at`) |

A message that cites another call's line ("already wired (line 16)") reads it from that call's site in the record; the spike showed this is right once no elaboration stands between (its S112 row).

**Which codes retire.**

| Code | Becomes |
|---|---|
| S101 two parts of one name | B002, `program("part")`'s own |
| S102, a non-builder to `.part`; a part's name with a dot | B004 |
| S102, a handle of a part not added | B003 |
| S102, the wrong kind of handle or a non-handle in a wire, an edge or the tree; malformed wire options; `.show` of the wrong thing | B004, the shapes' |
| S102, `.show` twice, `.clock` twice; no `.show` | the kit's codes for `once` and `required` |
| S103 the export's shape | B017 and `run`'s own |
| S104 a read of `$` | B003 (row 9a) |
| S111 an output, input, frame, param or view a part lacks | B003, `handle()`'s, with its did-you-mean. **S111 stays for one case**: a page Control no part's UI declares |
| S122 not a clock | B004; S122 stays for `"audio"` (designed, not built), from the slot's check |
| S405 a malformed tree | B004 for every shape fault (empty tabs, a split of one, a share of zero, a layout inside a stack). **S405 stays** for a view placed twice, and a stacked view with no frame or a frame that is not 2-D |
| S301 | kit/define's (below); its number is kept, since frozen records print it |
| "pass the loaded packages" in S111's and a view's fix | gone: a package that loaded has registered its UI |

> **Built 2026-11-30, leaves `sl6gRr` and `47vjUj`** ([kit/workbench](../kit/workbench/README.md) is now the reference). Where the build differs from this page: a malformed edge's key or word is B004 by the shape, so S257 keeps a zero scale, a wrong axis count, other dims and one part; `.wireEach` twice for one family stays S102; a part named like a generated view is S102 too, since the record could not tell the two apart in the tree; a part with no views placed inside a tree is S405; the check sizes queues with the default catch-up cap, since a build takes no options for one; `kit/define`'s `oneOf` says one form's error outright for text where a handle goes and for an object beside a list of words.

**S102 stays** for what needs a part's declarations or is the language's own: the workbench's name (lowercase letters, digits and `-`: it is an address, row 4), `overflow` on a value wire, any option on a param wire, a part named `page`. Everything else keeps its number and meaning: S112 to S121, S123, S201 to S208, S251 to S257, and stage 2's new member codes.

**When Ben would pick another.** New numbers for the narrowed S102, S111 and S405 if a code should never change meaning; I recommend keeping them, since each narrows and none moves.

### 3. The page, and the generated views

**The page.** The stage 2 draft left this here: "It needs either a Program a language holds without declaring, or a second form in a `oneOf`."

| Option | Verdict |
|---|---|
| **A. A word: `page.out.<control>` is plain data, `{ control: "<control>" }`** | **Recommended.** `page` is a frozen value `kit/workbench` exports whose `out.<name>` gives that object. A wire's producer is `oneOf(handle("out", { of: "part" }), { control: "string" })`. The author writes what they write today, including `page.out["<part>.<control>"]`. The root check judges the name against the parts' Controls (S111, as today). It needs nothing of the Definition API |
| B. `.part(page)`, required, and handles the kit cannot judge at the call | Passed over. The page's outputs are the other parts' Controls, so every `page.out.<control>` is `known: false` at the call and stage 2's `handle()` refuses it (B003). It would need an "open side" in the Definition API for one client |
| C. A Program a language holds without declaring: `program("part", { with: { page } })` | Passed over for the same reason, plus a new option |
| D. The page as a real holder: one output per input a Control plays, a `to` family, wired by `.wireEach(page.out.<port>)` | Parked, not passed over. It would make S120 the uncovered-member warning and the page an ordinary part. It changes every page Control's name and how a shared Control reaches two parts, and it belongs with stage 5, where the controls view becomes a package |

A part may not be named `page` (S102). The composed record's page entry is unchanged.

**The generated views** are words of the language: `enumOf(GENERATED_VIEWS)` as a leaf of the tree. They are the page's vocabulary (kit/define's list), not any workbench's. Stage 5 makes a tool a package, and then each is a view handle like any other. One cost to check in the dogfood: a misspelled word under a `oneOf` gets B004's "fits none of its forms", where S405 gave a did-you-mean.

### 4. A stacked view and the pointer

Today a full-size upper view of a stack takes every pointer event, so a Grip or a `wb-control` element of a view beneath it cannot be reached (issue `TarsN5`, item 1). Ben agreed to pass-through by default and asked for a way to make a view opaque or make it ignore hits.

**One setting with three values, not two settings.** Opaque and ignoring hits exclude each other, so two booleans would have a fourth state that means nothing.

| `hits` | The view's box in the stack |
|---|---|
| `"marked"` (the default) | only its marked elements take the pointer; anywhere else the pointer reaches the view beneath |
| `"all"` | opaque: it takes every hit in its box, and nothing beneath it is reachable there |
| `"none"` | it takes no hit at all, its marked elements included: a picture only |

**"Marked" means** an element the kit already knows a person acts on: one carrying `wb-grip` or `wb-control`, and a native control or link (`button`, `input`, `select`, `textarea`, `a[href]`, anything with `tabindex` or `contenteditable`). No new attribute. A view that wants hits anywhere else says `"all"`.

**The spelling: a key on the stack item.** A stack's item is a view handle, or `{ view: <handle>, hits: "<marked | all | none>" }`.

| Option | Verdict |
|---|---|
| **A key on the item** | **Recommended.** It is data in the tree, where the stack is; the page can write it back; it has an Argument address |
| A wrapper, `opaque(<view>)` | Passed over: the call form of a nested value is parked, a helper's return cannot be edited from the page (H011), and it is a second spelling |
| A slot, `.hits(<view>, "all")` | Passed over: it names the view twice, away from the stack that gives it meaning, and a view placed alone has no use for it |
| Two keys, `opaque: true` and `inert: true` | Passed over: four states for three meanings |

**A package's view may declare its own default**: `views: { <view>: { …, hits: "all" } }` in `defineUI`. A piano roll that takes a click anywhere knows it of itself, and every workbench that stacks something on it should not have to say so. **The workbench file wins**: the item's `hits`, then the view's own, then `"marked"`.

**The composed record** carries the resolved value on every view leaf of a stack, `hits: "marked" | "all" | "none"`, always written, so the host infers nothing. **The host** sets `pointer-events: none` on the view's shell for `"marked"` and `"none"`, `auto` on its marked elements for `"marked"`, and `auto` on the shell for `"all"`. Outside a stack a view takes its hits as it does today and the key is refused (B004, by the shape).

It serves a label over a chart (the label has no marked element, so the chart's Grips stay reachable with nothing written) and a playhead over a piano roll (the playhead's one Grip is marked; a click anywhere else reaches the roll).

## The file

**`run`.** A composing file is `export default ($) => { …; return workbench("<name>")…; }` and the host builds it with kit/define's `run`, as it builds any Program file. What follows from that, with no workbench code:

- A part opened and never handed to `.part` (or to another holder) is refused by stage 2's new B code. Row 9d's silence ends.
- An error the file's own code throws (a misspelled part is a ReferenceError) is placed at its first frame in the file (stage 2).
- The export's shape is `run`'s to judge (S103 retires).

**`$`.** The workbench Grammar declares no param slot. A build-time read of `$.<name>` is B003 (row 9a); its message says "before the Program declares it", which is wrong for a language that never can, so kit/define says instead that this language has no params when the Grammar has no param slot. Each part's lambdas read their own `$`. Passed over: workbench-level params (one knob that sets two parts). A shared Control does that today, and a param as a wire's producer is refused; it would be a design of its own.

**Overrides and addresses.** One mechanism, `run(fn, { args })`, reaches every Program the function makes (the spike ran it; row 9e runs it for a workbench literal). What it needs of stage 2 is that an address says which Program of the file it is in (row 9f). `callGlue`'s flat `args` retires with it.

**The S301 scan and trap.** A handle tested as a condition is silent in any file that holds handles: a Sequencer's as much as a workbench's. So the scan belongs with whoever has the file's text, which is the loader, for every Program file: `kit/define` exports the scan, the host and `kit/package` call it, and the import scan beside it becomes "a composing file may import `kit/workbench` and its packages' names". The trap's report (`valueReadsOf`) moves to kit/define's own `.check()`, because today only kit/compose reports it: a holder that is not a workbench would get no report at all.

**`kit/page/host/load.js`.** Its two paths become one with two ways to find the text:

| Today | After |
|---|---|
| `loadWorkbench` → `glueFrom` → `rewriteGlue`, import, `callGlue`, then `composition.check/plan/build(options)` | the text's imports rewritten (kit/define's scan), import, `run(mod.default, { scope, … })`. The returned record is a workbench Program's: `composedOf(record)` gives `{ composed, plan }` |
| `loadPreset` → `presetFrom` → `examplePreset` (`run`, then `compose(name).part(chain).wire(page.out.…)…show(chain)`) | the same `run`. The returned record is not a workbench Program's, so the kit wraps it: `presetOf(<builder chain>)` in `kit/workbench` makes the one-part workbench Program with the generated builder (each declared Control wired to the input it plays, `.show(<part>)`) and the same `composedOf` reads it |
| `reloadText` dispatches on `loaded.program.kind` | it dispatches on where the text lives (the workbench's file, or a package's example), not on what kind of Program it is |
| `glueRebuild`: `callGlue(…, { args })`, then the part's record | `run(mod.default, { args })`, then `result.programs.<part>.record` |
| `checkAndBuild(out, composition, options)` and `options.packages`, `options.runtimes` | gone: `run`'s diagnostics are the list, and the packages registered themselves when they loaded |

## What the run is handed

**The composed record's shape does not change**, except:

- a stacked view leaf gains `hits`;
- a part entry's `version` is there only when the host gave `run` its loaded packages;
- stage 2's member wires, as that stage records them.

`kit/run`'s `createRun(composed, { runtimes, packages, … })` is untouched by this stage. The record is built by the root check and read with `composedOf`. The modules `kit/run` imports from `kit/compose` today (`replan`, `planOf`, `queueProblems` and its constants, `page`, `CLOCKS`, `reachOf`) move to `kit/workbench` unchanged.

**What a rebuild re-plans.**

| Rebuild | Today | After |
|---|---|---|
| A build-time param of one part, or a Grip's preview of its argument, inside a run | the host's `build` gives the part's new record; `kit/run` re-plans the frames and every wire's conversions (`replan`), and a failed re-plan fails the rebuild | the same. `build` is `run(fn, { args or values })` and the part's record from `result.programs`. The root check runs in that `run`, so a value the workbench Program would refuse (an anchored edge that lost its extent) is refused before the run sees it, with the S code at its line |
| An edit of the composing file's text | the host composes again and starts a session on the new record | the same |
| A rebuild that changes a family's members | stage 2's to settle | stage 2's: the composed record's member wires are a function of the file, so this is a new composition, not a re-plan |

## The clients, written out

*For Ben, not for the blind legs: these use real names.* Package names, ports and views are invented where the sketches are silent; no such package exists.

**The Grammar, in part** (`kit/workbench/grammar.js`):

```js
shapes: {
  cell:  oneOf("split", "tabs", "stack", handle("view", { of: "part" }), ref("part"), enumOf([...GENERATED_VIEWS])),
  split: { dir: enumOf(["row", "column"]), items: listOf({ share: data("number", { above: 0 }), cell: "cell" }, { min: 2 }) },
  tabs:  { tabs: listOf("cell", { min: 1 }) },
  stack: { stack: listOf(oneOf(handle("view", { of: "part" }), "layer"), { min: 2 }) },
  layer: { view: handle("view", { of: "part" }), "hits?": enumOf(["marked", "all", "none"]) },
},
constructs: { workbench: { opens: [name()], slots: {
  part:     { kind: "decl", args: [program("part")] },
  edge:     { kind: "decl", args: [handle("frame", { of: "part" }), handle("frame", { of: "part" }), data(oneOf(enumOf(["fit"]), edge))] },
  wire:     { kind: "decl", args: [data(oneOf(handle("out", { of: "part" }), { control: "string" })), handle(["in", "param"], { of: "part" }), opt(data(wireOptions))] },
  wireEach: { kind: "decl", args: [handle("out", { of: "part", family: true }), opt(data(wireOptions))] },
  leave:    { kind: "decl", args: [handle("out", { of: "part" })] },
  clock:    { kind: "decl", args: [data(enumOf(["display", "none", "audio"]))], once: true, check: /* S122 for "audio" */ },
  show:     { kind: "decl", args: [data("cell")], once: true, required: true },
},
  check(record, ctx) { /* the analysis: kit/compose's, reading ctx.programs and held(ctx) */ } } },
```

> **Corrected 2026-11-30, leaf `4Ghw8P`:** `wire`'s first argument read `oneOf(…)` bare, which `defineGrammar` refuses (D011, "oneOf() is not an argument spec"). It is `data(oneOf(…))` above.

**A sequencer with two instruments** (Combination Workbench 2; not a game). A playhead stacked on the piano roll, the drum route delayed, one Control wired:

```js
import { workbench, page } from "kit/workbench";
import { sequencer } from "sequencer";
import { fm } from "fm";
import { drums } from "drums";
import { transport } from "transport";

export default ($) => {
  const lead = fm("lead").operator("carrier", { ratio: 1 });
  const kit = drums("kit").pad("snare", { decay: 0.2 });
  const orbits = sequencer("orbits")
    .voice(lead).voice(kit)
    .shape("ring", { kind: "circle", r: 80 })
    .trigger("ring", lead.in.note, { pitch: 60 })
    .trigger("ring", kit.in.hit, { drum: "snare" });
  const head = transport("head").length(16);
  return workbench("studio")
    .part(lead).part(kit).part(orbits).part(head)
    .wire(orbits.out.plays.kit.hit, kit.in.hit, { delay: true })
    .wireEach(orbits.out.plays)
    .wire(page.out.tempo, head.in.tempo)
    .edge(head.frame.beats, orbits.frame.roll, { scale: [1, 48], anchor: "min" })
    .show({ dir: "row", items: [
      { share: 3, cell: { stack: [orbits.view.roll, head.view.line] } },
      { share: 1, cell: { tabs: [lead.view.face, kit.view.pads, "controls"] } },
    ] });
};
```

`head.view.line` draws a playhead with one Grip; with nothing written, a click anywhere else on it reaches the roll. `{ view: head.view.line, hits: "none" }` would make the playhead a picture only.

**Page Layout with two fonts** (Combination Workbench 3; nothing to animate):

```js
export default ($) => {
  const body = grotesk("body").xHeight(500).style({ weight: 400, italic: false });
  const display = grotesk("display").xHeight(480).style({ weight: 900, italic: false });
  const book = layout("book").face(body).face(display).page({ inside: [ /* … */ ] });
  return workbench("press")
    .part(body).part(display).part(book)
    .wire(body.out.metrics, book.in.metrics.body)
    .wire(display.out.metrics, book.in.metrics.display)
    .clock("none")
    .show({ dir: "row", items: [
      { share: 3, cell: book },
      { share: 1, cell: { tabs: [body.view.glyphs, display.view.glyphs] } },
    ] });
};
```

`cell: book` places a part by itself: its package's own layout, or its views in tabs. Today that is `.show(<part>)` and only at the top.

**A language author whose package must be composable** writes no workbench code. What the workbench's check reads of their package is what they already declare, each in its own place: ports with a seam and a note, an input's `required` or `default`, an Event input's `delivery`, frames with `dims` and an `extent`, the Dialect's `edges`, views with a `frame` (and `hits`), Controls with the input each plays, and the runtime's `clock` and per-step maxes. The draft API's last section says this to them.

## The draft API

*This section is what a blind agent is given, with `kit/START.md`, `kit/API.md` and `kit/docs`. `kit/workbench` is not built. Words in angle brackets are yours to choose, as in those pages.*

> **Corrected 2026-11-30, leaf `4Ghw8P`, in place, to match the kit as built.** It named the stage 2 page, which `kit/API.md` now covers. `.leave` took `<family>.<member>`, and a `to` member is `<family>.<part>.<input>`. `.wireEach` showed no options. Wire options were said to be in `kit/workbench/README.md`, which does not exist. The checks table gave no code for a stray Program (B020, B017) and none of stage 2's member codes (S124 to S127). A Control "and the input it plays" read as two names; it is one. `scripts/workbench-language-dogfood/cut.sh` leaves this block out of what a leg is given.

> **Revised 2026-11-30** from the six paper legs ([findings](2026-11-30-workbench-language-dogfood-findings.md)): the sentences on held Programs, on `.edge` (direction, per-axis `scale`, what `"fit"` does), on a family's member and on `.clock("none")` below. The page the legs were given is `scripts/workbench-language-dogfood/draft-api.md` at commit `7bb403e`. Also decided: a broken held Program still stops the holder's checks, the workbench's included.

### A workbench is one file

A workbench runs Programs of several packages together. It is one Program file, written in the kit's own workbench language:

```js
import { workbench, page } from "kit/workbench";
import { <builder1> } from "<package1>";
import { <builder2> } from "<package2>";

export default ($) => {
  const <part1> = <builder1>("<part1>").<…>;           // each part: a Program of its own package, as its reference says
  const <part2> = <builder2>("<part2>").<…>;
  return workbench("<name>")
    .part(<part1>).part(<part2>)
    .wire(<part1>.out.<output>, <part2>.in.<input>)
    .show(<part2>);
};
```

- **The file imports `kit/workbench` and its packages by name**, and nothing else.
- **The file's Program is the one it returns**, and it must be the workbench Program. Every other Program the code opens must be handed to `.part`, or held by a Program that is. One that is opened and handed to nothing is refused. A held Program whose ports you wire or whose views you show must be handed to `.part` as well: holding does not run it.
- **`<name>`** is lowercase letters, digits and `-`.
- **A part's name is its Program's opening name**: a JavaScript identifier, unique in the file (B002), and not `page`.
- **A workbench has no params.** `$` belongs to each part: a part's lambdas read their own. Build-time code that reads `$` is refused.
- **The order of the calls does not matter.** A wire may come before its parts.
- Nothing runs because two Programs are in one file. A value or an Event crosses only on a wire this file states.

### The calls

```js
return workbench("<name>")
  .part(<part>)                                                          // once per part
  .wire(<part1>.out.<output>, <part2>.in.<input>)                        // an output to an input
  .wire(<part1>.out.<output>, <part2>.in.<input>, { rename: { <field1>: "<field2>" }, set: { <field3>: <value> }, delay: true, overflow: "<keepLast | keepFirst>" })
  .wire(<part1>.out.<output>, <part2>.param.<param>)                     // a value output sets a param; no options
  .wire(page.out.<control>, <part2>.in.<input>)                          // a Control the person plays
  .wireEach(<part1>.out.<family>, { <wire options> })                    // every remaining wire of a `to` family (kit/API.md, "Port families"); the options are optional
  .leave(<part1>.out.<family>.<part2>.<input>)                           // this member goes nowhere, on purpose
  .edge(<part1>.frame.<frame1>, <part2>.frame.<frame2>, { scale: <n>, offset: [<x>, <y>] })   // or "fit", or { scale: <n>, anchor: <anchor> }
  .clock("<display | none>")                                             // at most once; "display" when left out
  .show(<cell>);                                                         // once, required
```

- **Every port, frame, param and view is named by the part's own handle**, never by text. A name the part lacks is B003 with a did-you-mean and the names it has. A handle of a Program you did not hand to `.part` is B003.
- **A wire** is checked field by field against both seams, and both sides are printed when it is refused. An input takes one wire.
- **An edge** `.edge(<a>, <b>, …)` says where frame `<a>` sits in frame `<b>`: a point `p` in `<a>` is `p × scale + offset` in `<b>`. `scale` and `offset` are each a number for every axis, or one per axis (`[<x>, <y>]`). `"fit"` puts `<a>`'s extent inside `<b>`'s with **one** scale for all axes, centered: it does not stretch. It is `.edge`, not `.frame`: every builder has `.frame` already, for its handles.
- **A family's member** is named through the family: `<part>.in.<family>.<member>`, `<part>.out.<family>.<member>`.
- **`.clock("none")`** is a workbench with nothing to animate: the run makes one instant at 0, at which every part steps once (so a value output reaches its consumer), and then steps only when an input arrives.
- Wire options, edges and anchors mean what `kit/API.md`, "Seams", says of them (`rename`, `set`, `delay`, `overflow`; `"fit"`, `scale` with `offset`, and `anchor`).

### The page

`page` is not a part and is not handed to `.part`. `page.out.<control>` names a Control that a part's package declares in its UI, and may be written only as a wire's first argument.

- `page.out.<control>` into a part that declares `<control>` plays that part's Control.
- `page.out["<part>.<control>"]` names one part's own Control outright, to feed another part from it.
- A name no part's UI declares is refused, with the Controls there are.
- A Control whose input nothing wires is a warning: the person cannot play it.

### The page tree

`.show` takes one value: what the page shows.

```js
.show({ dir: "<row | column>", items: [
  { share: <n>, cell: { stack: [<part1>.view.<view1>, <part2>.view.<view2>] } },
  { share: <n>, cell: { tabs: [<part2>.view.<view3>, <part1>, "<generated view>"] } },
] })
```

| A cell is | Written | Means |
|---|---|---|
| a view | `<part>.view.<view>` | one view its package's UI declares |
| a part | `<part>` | that part as its own package lays it out |
| a generated view | `"<generated view>"`, one of `editor diagnostics controls params readouts traces state text` | a view the page makes itself |
| a split | `{ dir: "<row | column>", items: [{ share: <n>, cell: <cell> }, …] }` | two or more cells side by side; each `share` is a positive relative size |
| tabs | `{ tabs: [<cell>, …] }` | one cell at a time |
| a stack | `{ stack: [<item>, <item>, …] }` | two or more views in one box, the first at the bottom |

- **A stack holds views only**, each with a 2-D frame. Its box is the bottom view's frame. Every other view is placed by the frame path from its frame to the bottom one's, so relate the two frames with `.edge`.
- **A view is placed once.**
- **Write the tree as a literal at the call.** The page edits a `share` in place; a piece held in a `const` still builds and cannot be edited from the page.

### A stacked view and the pointer

A stack's item is a view, or a view with one setting:

```js
{ stack: [<part1>.view.<view1>, { view: <part2>.view.<view2>, hits: "<marked | all | none>" }] }
```

| `hits` | The pointer |
|---|---|
| `"marked"` | only the view's marked elements take it; elsewhere it reaches the view beneath. This is what a view has when nothing says otherwise |
| `"all"` | the view takes every hit in its box |
| `"none"` | the view takes no hit, its marked elements included |

> **Corrected 2026-11-30 (session 23):** `wb-param` and `wb-edit` mark an element too. They are gestures, and without them they were dead in a stacked view.

- **A marked element** carries `wb-grip` or `wb-control`, or is a native control or link (`button`, `input`, `select`, `textarea`, `a` with an `href`, or anything with `tabindex` or `contenteditable`).
- **A package may give a view its own default** in its UI: `views: { <view>: { <…>, hits: "<marked | all | none>" } }`. The workbench file's `hits` wins over it.
- Outside a stack a view takes hits as any element does, and `hits` is refused.

### What the kit checks

| Mistake | Code |
|---|---|
| Two parts of one name; a Program handed to `.part` twice | B002 |
| A handle of a Program not handed to `.part`; a port, frame, param or view the part lacks | B003, with a did-you-mean |
| Text where a handle goes; the wrong kind of handle; a malformed option, edge or tree | B004, naming the place |
| A Program opened and handed to nothing; a file that does not return its workbench Program | B020, B017 |
| A member of a `to` family both wired and left; `.leave` of something else; a member no line covers (a warning); `.wireEach` of a family with no member (a warning) | S124 to S127 |
| A Control no part declares | S111 |
| An input wired twice; a required input with no wire; a part wired to itself; a loop with no delayed wire | S112, S113, S114, S115 |
| Two seams that do not fit | S201 to S208 |
| Frames with no path between them, or two paths that disagree | S251 to S257 |
| A queue that can overflow; `.clock("none")` beside a part that must tick | S116, S123 |
| A view placed twice; a stacked view with no frame | S405 |
| A handle read, compared or tested as a value in the file's code | S301 |

A warning does not stop the build.

### If you are writing a package, not a workbench

You write no workbench code and need none to be composable. A workbench's checks read only what your package declares:

| So that a workbench can | Declare |
|---|---|
| wire your ports | each port's `seam` and `note`; on an input, `required: true` or a `default`; on an Event input, its `delivery` |
| relate your frames and stack your views | each frame's `dims` and `extent(record)`; the Dialect's `edges(record)`; each view's `frame` |
| let a person play your Controls | each Control, named by the Event input it plays, in `defineUI` |
| size your queues and choose a clock | your runtime's `clock(record)` and its per-step `events` maxes, in `defineRuntime` |
| read a fact of your Program in its own checks | a `declared` output (`kit/API.md`, "Port families") |
| reach what is under your view in a stack | nothing, or `hits` on the view |

Another language's check reads these as `ctx.programs.<part>` (`kit/API.md`, "A check that reads a held Program"), which also has, for an input, `required`, `default` and `delivery`; for a frame, `extent` (the box for the Program as built, absent when you declare none); and `edges`.

A check of yours may warn: `ctx.warn("<code>", "<message>", { at, tip })`, as `ctx.error`, and the Program still builds.

### What to report

Each rule above that made you guess. What you wrote as text because no handle or word fit. Whether you wrote `hits`, and which value. What you wanted to write and could not.

## What stage 3 needs of stage 2

> **Corrected 2026-11-30, leaf `4Ghw8P`: stage 2 is built.** The text below the rows was written before it was. What the code at `6a78ec8` has, row by row (line numbers are that commit's; paths are under `kit/`):
>
> | # | Now | Where, and what differs |
> |---|---|---|
> | 1 | **built** | `ctx.warn` on every check: `define/grammar.js` 592 to 622 (`warn` at 622), `define/define.d.ts` 285. Not in a runtime's `step` |
> | 2 | **not built** | `define/codes.js` 116 and 117 (`dialectError`) refuses every reserved letter for every Grammar (`grammar.js` 594), and a diagnostic carries no `from` or `to` |
> | 3 | **built** | `define/programs.js` 76 and 77 (`inputOf`): `required` always, `default` on a value input that has one, `delivery` on an Event input |
> | 4 | **built** | `define/programs.js` 168 and 169, `define/held.js` 25: `extent` (absent when the frame declares none); `edges` as a list of `{ from, to, scale, offset }` |
> | 5 | **built differently** | `define/held.js` 20 to 59 lowers once and reports. But while any held Program is broken **no check of the holder runs at all** (`define/grammar.js` 671 to 682 and 774), not only no check of its use of that part. For the workbench language this is a change from `compose()`, which judges the sound parts' wires: with one broken part no S diagnostic is reported. Nothing in this design allows for it |
> | 6 | **not built** | No `held(ctx)`. A held Program's record is in `run`'s `programs` (`define/params.js` 471), not readable from a check |
> | 7 | **built differently** | `defineUI` registers only each view's `label` and `frame` (`define/ui.js` 66, `define/handles.js` 65), not the whole UI. `defineRuntime` registers nothing (`define/runtime.js` 45) |
> | 8 | **built** | `define/handle-reads.js` 18, `define/grammar.js` 690 and 905 to 907, `define/held.js` 59, `define/params.js` 465 |
> | 9 | **built**, with no caller | `scanHandleTests` is exported (`define/index.js` 22, `define/handle-reads.js` 64). No host calls it; `compose`'s own scan still serves a composing file (`page/host/load.js` 222) |
> | 10 | **built** | `<Program's name>/<address>`, needed only when two Programs have a call at one address (`define/sites.js` 400 to 429) |
> | 11 | **built** | `define/params.js` 473 to 477 |
> | 12 | **built** | `define/params.js` 306 to 316 (`sayNoParams`). A read before any Program opens knows no language and gets the ordinary B003, with a tip |
> | 13 | **not built** | A part named `page` builds. The workbench check can refuse it (S102). Today `compose` treats a person's part of that name as theirs (`compose/page.js` 23) |
> | 14 | **built differently** | `compose/members.js` (`familyPorts` 20, `coverage` 44) is data only. Resolving a member's end still reads `Handle` objects and `Part.program` (`compose/ends.js` 5, 45, 58), as `analyze.js` does |
> | 15 | **built** | `define/validate-oneof.js` 38. This design's tree and slots were run: see the next paragraph |
> | 16 | **built differently** | There is still one composing path (`page/host/load.js` 229, 245), but stage 2's run tests build through `callGlue` (`run/test/families-run.test.js` 41, `run/test/diagnostic-fields.test.js` 37), so they are tests to move |
>
> **Run against today's kit** (a throwaway script, not kept: a `workbench` Grammar with the slots and shapes of "The clients, written out", over two one-port parts). The tree's `oneOf`, `program("part")`, `.wireEach`'s and `.leave`'s handles, `page.out.<control>` as `{ control }` data, `ctx.warn` in the root check, B002 for one Program handed over twice, B020, B004 for text where a handle goes and B003 for a read of `$` all behave as designed. One thing does not: a `oneOf` is not an argument spec, so `wire`'s producer is `data(oneOf(…))` (D011 as it was written).
>
> **No ruling conflicts with the code.** Rows 2, 6, 7 and 13 are the work left in `kit/define`, and row 5 is a question for the leaf that builds the check.
>
> **Updated 2026-11-30, leaf `rSKmUa`.** Rows 2, 6 and 7 are built: `defineKitGrammar` (`define/grammar.js`) and `held(ctx)` (`define/held.js`), neither exported by `define/index.js`, and `define/registry.js`. A view's `hits` is declared and checked, and nothing reads it yet. Row 5 is decided: a broken held Program stops the holder's checks. Row 13 is the workbench check's to refuse, with `S102`. Rows 9, 14 and 16 are the later leaves'. **Two things this design needs are in no row and are not built:** (a) a check cannot keep anything beside the record `run` or `.build()` later gives (`ctx.program` is another object), which "The composed record is what the workbench Grammar's root check planned" needs for `composedOf`; (b) a part's package version has no way in (`run` takes no packages).

Stage 2's leaves are in flight. Each row is something this design needs that [the stage 2 page](../scripts/holder-dogfood/draft-api.md) or [its build plan](2026-11-29-stage-2-build-plan.md) does not say, or says otherwise.

| # | Needed | Why | Leaf it touches |
|---|---|---|---|
| 1 | `ctx.warn`, or a severity on `ctx.error` | seven S diagnostics are warnings, and ruling 5 makes the uncovered member one. Row 3a: a check can only refuse | `XubCEI` (`grammar.js`'s `context`) |
| 2 | A kit-owned Grammar may report the kit's letters and carry extra fields (`from`, `to`) | row 3a; the spike's row 11 | `XubCEI` |
| 3 | `ctx.programs.<part>.in.<input>` carries `required`, `default`, `delivery` | S113, S116 and the composed wire's `delivery` read them. The page gives `{ seam, kind, fields, note }` | `XubCEI` |
| 4 | A frame in `ctx.programs` carries `extent` for the Program as built, and the part its `edges` | `"fit"`, an anchored edge and a stack need them. The page gives `{ dims }` | `XubCEI`, or `kNNhEd` beside `declared` (the same evaluation at lower) |
| 5 | The kit lowers each held Program once, reports its lowering diagnostics, and does not judge a holder's use of a part that did not lower | the page says "builds and checks"; `analyze.js` treats a part that does not lower as broken (lines 78 to 81) | `XubCEI` |
| 6 | A kit-only read from a check: each held Program's built record, its Grammar's registered UI and runtime | the queue bound, the clock, the page's Controls, the composed record's `parts` | `XubCEI` (the Programs a Program was handed), `jIfDPC` (the registry) |
| 7 | `defineUI` registers the **whole** UI on the builder's Grammar, not only its views; `defineRuntime` registers the runtime | else a UI reaches a check by two channels (views by registration, Controls by options). Both calls take the builder already | `jIfDPC` |
| 8 | kit/define reports a handle read as a value itself, at `.check()` | the page says "refused, as it is today", and today only `kit/compose` reports it (`analyze.js` 411). A holder that is not a workbench gets nothing | `XubCEI` |
| 9 | The S301 scan is callable on any Program file's text, from kit/define | the build plan asks its agent to report what it would take; stage 3 needs the answer to be "the loader calls it" | `jIfDPC` |
| 10 | An Argument address says which Program of a file it is in | row 9f: a part and a workbench Program of one name share a prefix. The plan leaves the address open | `jIfDPC` |
| 11 | `run` sets `BUILT_WITH` across every Program of a file | `siteOf`'s `calls` count is per composition today (`analyze.js` 462) | `jIfDPC` |
| 12 | `run`'s B003 for a read of `$` says the language has no params when its Grammar has no param slot | row 9a's message is wrong for a workbench file | `jIfDPC` |
| 13 | `program()` namespaces accept a reserved name the Grammar gives (`page`), or the workbench check refuses it | a part named `page` would collide with the page's addresses | either; the check can do it |
| 14 | `.wireEach`, `.leave` and the member checks are written in `kit/compose` as functions of data (names, handles' record forms, `members`), not of builder objects | the plan's decision 1 says the analysis is kept; it is kept only if it does not read `Handle` objects and `Part.program`, as `analyze.js` does throughout | `CXuRtt` |
| 15 | `handle("out", { of, family: true })` and a member handle are told apart in one `oneOf` | `.leave` takes a member and `.wireEach` a family; the tree's `oneOf` mixes handles, Programs and words | `kNNhEd` |
| 16 | Stage 2's host leaf does not build a second composing path | `2bYFNq` loads "a composing file in which a part holds other parts" through `callGlue`; stage 3 deletes that path. Its tests should assert on the composed record and the diagnostics, not on `callGlue` | `2bYFNq` |

**Something the page says that this design reads differently.** "A holder never reads a held Program's record: not in a check" binds every stage 2 leaf. The workbench check reads it, through row 6's door. I read the rule as being about a stranger's language, and the composer as the kit; if that is wrong, option D of design 1 is the design (question 1).

## The options passed over

Beyond those in the four designs:

- **The workbench language as a package** (a `wb-package.json`, loaded by kit/package). It would make `kit/workbench` import only `kit/define`, and the kit-only door impossible. Stage 5's direction, not this stage's.
- **Keeping `.show(<part>)` as a separate form.** A part is a leaf of the tree instead, so there is one form and a part can sit in a split.
- **Named, flat layout nodes** (the spike's form). Ruled against by ruling 10.
- **A `compose` shim in `scripts/`** that turns the old builder's calls into the new one's, so records still load. It keeps a second way to compose alive in the repo. Ben would pick it if rechecking the render legs' records on the live kit matters more than the rule that records are evidence at their commit.
- **Auto-wiring the page's Controls** in a workbench file, as a preset does. It is version B of Ben's ruling on holding.

## Seams for the build

- **`kit/workbench/`** (new): `dialect.js`, `grammar.js` (the shapes and slots above), `check.js` and the analysis split by subject from `analyze.js`'s 542 lines (`parts.js`, `edges.js`, `wires.js`, `queues.js`, `layout.js`, `page.js`, `clock.js`, `view-controls.js`, `param-wires.js`, `replan.js`, `format.js`, `codes.js`), `composed.js` (`composedOf`, `isWorkbench`, `presetOf`), `README.md` (today's semantic sections: wire options, edges and anchors, queue bounds, the page, the codes).
- **`kit/define`**: the rows of the table above; `GENERATED_VIEWS` stays where it is; `hits` on a view in `ui.js`.
- **`kit/run`**: its imports move from `kit/compose` to `kit/workbench`; nothing else.
- **`kit/page`, `kit/page/host`**: `preset.js` (the wrapper moves to `kit/workbench`), `load.js` (the table under "The file"), the stack's CSS for `hits`, `writeback.js` untouched (a workbench literal is an argument like any other).
- **`kit/test/layering.test.js`, `browser-safe.test.js`**: `kit/workbench` may import `kit/define`'s internals and `kit/seam`; no package may.
- **Docs**: `kit/API.md` ▸ Seams, `kit/START.md`, `kit/glossary.md` (Glue, Composition, Part, Page), `README.md`'s Quick Start, `AGENTS.md`'s Overview, `kit/compose/README.md` (deleted; its content moves).

## The order of the work

Sized by surface and file ownership. `api` is `kit/define` and goes to the agent who built stage 2's `kit/define` leaves. `grammar` and `tree` are `kit/workbench` and one agent takes both in order (they share the check). `host` (`kit/page`) and `tests` (`kit/run/test`, `kit/define/test`) touch different files and run in parallel. `retire` is last and alone.

`job import --dry-run --parent G6DvDO` on this file parsed (the result is in my report). It is not imported.

```yaml
tasks:
  - title: "Paper dogfood of the workbench Dialect draft: six blind legs"
    ref: paper
    desc: |
      Why: the local ruling is to dogfood a design before it is locked. project/2026-11-29-workbench-dialect-draft.md is the design of the workbench language as a Dialect; nothing of it is built.

      What: the integrator runs six blind legs on paper, Sonnet and Haiku, never Opus. Each leg gets kit/START.md, kit/API.md, kit/docs, scripts/holder-dogfood/draft-api.md, the draft's "The draft API" section cut to a file (as scripts/holder-dogfood/cut.sh cuts the others), a task, a rule sheet and a check script. The tasks are in the draft, "The dogfood before it is built": two compose a workbench that is not a founding example (a sequencer studio, a page-layout press), and one writes a package that must be composable and composes nothing. Read each hand-in by hand, write a dated findings doc, and revise the draft in place.

      What to look for: is `page` handed to `.part`; is anything named by text; is the tree a literal; is `hits` written and with which value; does the package author declare `required`, `extent` and a Control's input without being told why; which sentence made a leg guess.

      A subagent does not run the legs.
    criteria:
      - "Six legs are recorded under a harness folder in scripts/, each run through its check script"
      - "A findings doc in project/ says what changed in the draft and what is open for Ben"
  - title: "Decide: Ben's rulings on the workbench Dialect draft"
    ref: rulings
    labels: [decision]
    blockedBy: [paper]
    desc: |
      The questions are in project/2026-11-29-workbench-dialect-draft.md, "Questions for Ben", each with a recommendation and when he would pick otherwise: the kit-only read, the page as a word, registration by defineUI and defineRuntime, the narrowed S codes, `kit/workbench` as the name and the import, KIT_VERSION, the `hits` spelling and a package's own default, records at their commit only. The build leaves wait on this.
    criteria:
      - "Each ruling is recorded in the draft's Rulings section, in Ben's words"
  - title: "Give a check what the workbench language needs: a warning, the kit's own letters, and the facts ctx.programs lacks"
    ref: api
    blockedBy: [rulings, 4U1HUR]
    desc: |
      Why: the workbench Grammar's root check is kit/compose's analysis, and a check today can only refuse, in a package's own letter, from what `ctx.programs` gives. project/2026-11-29-workbench-dialect-draft.md, "What stage 3 needs of stage 2", lists sixteen rows; this leaf builds whichever of them stage 2 did not.

      What, in kit/define, tests first: `ctx.warn`; a kit-owned Grammar that may report the kit's letters and carry `from` and `to`; `required`, `default` and `delivery` on an input in `ctx.programs`; `extent` on a frame and `edges` on a part; each held Program lowered once with its diagnostics reported; `held(ctx)`, a function `kit/define/index.js` does not export, giving each held Program's built record and its Grammar's registered UI and runtime; `defineUI` and `defineRuntime` registering on the builder's Grammar; a handle read as a value reported by `.check()`; the S301 scan exported for any Program file; `hits` on a view in `defineUI`.

      Start by reading what stage 2 built and striking the rows it covered. Report each row as built by stage 2, built here, or changed, with why.

      It must serve more than the workbench language: the tests use the routing language and the layout language of stage 2's fixtures (a layout's check reads a held picture's `extent`; a router's check warns).

      Out of scope: kit/workbench, kit/compose.
    criteria:
      - "Each of the sixteen rows is reported as built by stage 2, built here or changed, with a test for each built here, seen red first"
      - "No package can import the kit-only read (a test in kit/test/layering.test.js or kit/package)"
      - "kit/API.md, kit/docs and kit/define/README.md teach `ctx.warn` and the new keys with placeholders"
      - "npm test and npm run typecheck pass"
  - title: "kit/workbench: the Dialect, the Grammar, and the analysis of parts, wires, edges, queues and the clock as its root check"
    ref: grammar
    blockedBy: [api]
    desc: |
      Why: stage 3 of the workbench language (project/2026-11-29-workbench-language-plan.md). The design is project/2026-11-29-workbench-dialect-draft.md as ruled; read its Rulings first.

      What: a new module, kit/workbench. Its Dialect (data only) and Grammar: `.part`, `.wire`, `.wireEach`, `.leave`, `.edge`, `.clock`, and `.show` taking a cell that is one view or one part (the tree is the next leaf). `page` as a word (`page.out.<control>` is `{ control }`). The root check: kit/compose's analysis moved here and split by subject into files of a few hundred lines, reading `ctx.programs` and the kit-only read, placing every diagnostic with `at` (the draft's table "Placing every S diagnostic"). `composedOf(record)`, `isWorkbench(record)`, `presetOf(chain)`. The composed record is deep-equal to kit/compose's for the same composition: prove it with a test that builds each of kit/compose's living fixtures both ways while both exist.

      Codes: the draft's table "Which codes retire". A retired S meaning has a test that the B code now fires at the author's line with a fix in this language's words; no message says `compose(`, `.frame(` or `glue`.

      kit/compose is not deleted here and nothing imports kit/workbench yet outside its tests.

      It must serve more than the founding examples: the tests compose the router with two instruments and the layout with two typefaces (stage 2's fixtures), and a still workbench under `.clock("none")`.

      The same agent takes the next leaf.
    criteria:
      - "Each living kit/compose fixture built with the workbench Grammar gives a composed record deep-equal to compose()'s, line numbers aside (a test)"
      - "Every S code that stays has a failing case placed at the call the draft's table names, and every retired meaning a test of its B code (tests seen red first)"
      - "A file run through kit/define's run with a part handed to nothing is refused; the same file's workbench Program builds when the part is handed over"
      - "kit/workbench/README.md holds the language's reference with placeholders; npm test and npm run typecheck pass"
  - title: "kit/workbench: the page tree, stacks and hits, the page's Controls and what a view may play"
    ref: tree
    blockedBy: [grammar]
    desc: |
      Why and design: project/2026-11-29-workbench-dialect-draft.md, designs 3 and 4 and "The page tree".

      What: the `cell`, `split`, `tabs`, `stack` and `layer` shapes; a part as a leaf (its own layout); the generated views as words; S405 narrowed to what a shape cannot say, placed at the node by its path; the stack's frame checks (S251, S256); `hits` resolved (the item's, then the view's own, then "marked") and written on every stacked view leaf of the composed record; the page's Controls, S119 to S121 and `viewControls`, moved from kit/compose/page.js and view-controls.js.

      It must serve a stack that is not a game: a label over a chart and a playhead over a piano roll are the fixtures.
    criteria:
      - "A tree of splits, tabs and stacks composes to the layout kit/compose's `split`, `tabs` and `stack` calls give (a test on a living fixture)"
      - "A stacked view leaf carries hits, from the item, then the view's own default, then marked (tests)"
      - "A share written in the tree has an Argument address and an override of it changes the composed layout (a test)"
      - "kit/workbench/README.md teaches the tree and hits with placeholders; npm test and npm run typecheck pass"
  - title: "Load a workbench file and a preset through run, and let a stacked view pass the pointer"
    ref: host
    blockedBy: [tree]
    desc: |
      Why and design: project/2026-11-29-workbench-dialect-draft.md, "The file" (its table of what load.js's two paths become) and design 4.

      What, in kit/page and kit/page/host: a workbench file's text is scanned and rewritten by kit/define's scan, imported, and built with `run`; `composedOf` gives the composed record and the plan. A package's example is built by the same `run` and wrapped by kit/workbench's `presetOf`. `reloadText` and the rebuild for a Grip's preview use `run(fn, { args })` and `result.programs`. The host stops passing `packages` and `runtimes` to a composing call. The stack's shell and its marked elements get their `pointer-events` from the leaf's `hits`.

      Out of scope: deleting kit/compose (the last leaf); kit/run.
    criteria:
      - "The host's tests load a workbench file and a preset through one path, with a part's diagnostic at its own line and a warning that does not stop the run"
      - "A Grip under an upper view of a stack is reachable by default, unreachable under hits all, and an upper view's own Grip is unreachable under hits none (tests on the label-over-chart fixture)"
      - "kit/page/host/README.md says what loads; npm test and npm run typecheck pass"
  - title: "Move kit/run's and kit/define's tests and kit/run's imports off compose()"
    ref: tests
    blockedBy: [tree]
    desc: |
      Why: 39 test files of kit/run and 4 of kit/define build their compositions with `compose()` (project/2026-11-29-workbench-dialect-draft.md, row 10), and kit/run imports `replan`, `planOf`, `queueProblems`, `page`, `CLOCKS` and `reachOf` from kit/compose.

      What: each test's composition written with kit/workbench's builder, its assertions unchanged. Where a test asserted a retired S code, it asserts the B code and says so in the commit body. kit/run's imports point at kit/workbench. kit/run's behavior does not change: if a test must change for any other reason, stop and report.

      Runs beside the host leaf: it touches kit/run and kit/define/test only.
    criteria:
      - "No file under kit/run or kit/define imports kit/compose or calls compose()"
      - "The report lists every assertion that changed and why; npm test, npm run typecheck and kit/run's prerelease files pass"
  - title: "Retire compose(): delete kit/compose, rename the hyphenated parts, freeze the harnesses whose subject was the glue"
    ref: retire
    blockedBy: [host, tests]
    desc: |
      Why: the spike's ruling 7 (`compose()` retires outright; records stay records) and ruling 5 (a part's name is an identifier).

      What: kit/compose is deleted whole, with its 16 test files (each test's subject already has a test in kit/workbench: check that by the code table before deleting, and move what does not). examples/ and the living fixtures are rewritten in the new form; `lensbench("double-gauss")` becomes an identifier in scripts/camera-trial/fixtures. Each harness under scripts/ is either moved to the new form (its living fixtures and checker) or frozen as the deletion plan froze the others: a dated block at its README's top with the last commit at which it ran, and its live-kit tests removed. No file under a `runs/` or `massaged/` folder changes. scripts/workbench-dialect-spike is deleted (this replaces it; the spike doc names the commit). KIT_VERSION: do what the draft's Rulings say. Docs: kit/API.md, kit/START.md, kit/glossary.md, README.md's Quick Start, AGENTS.md's Overview.

      A retired word should teach: a file that imports "kit/compose" is refused with a tip that names "kit/workbench".
    criteria:
      - "`grep -rl 'kit/compose' --include='*.js' kit examples test` prints nothing, and under scripts/ only frozen harnesses and records"
      - "`git status --porcelain scripts/*/runs scripts/*/massaged` prints nothing"
      - "Each frozen harness's README opens with a dated block naming the last passing commit"
      - "npm test, npm run typecheck and npm run test:prerelease pass (the integrator runs the last)"
  - title: "Dogfood the built workbench language: blind legs compose on the kit"
    ref: built
    blockedBy: [retire]
    desc: |
      Why: the paper legs could run nothing. What: the integrator reruns the paper dogfood's three tasks on the built kit (Sonnet and at least one Haiku per task, never Opus), each given the kit's pages and a check script that builds and plays the hand-in. Compare with the paper legs and with the workbench trial's records (project/2026-11-29-workbench-trial-findings.md). Write a dated findings doc and revise the pages from it.
    criteria:
      - "At least six legs are recorded, each run through its check script"
      - "A findings doc in project/ says what changed in the pages and what is open for Ben"
```

## The dogfood before it is built

Six legs on paper, each given `kit/START.md`, `kit/API.md`, `kit/docs`, [the stage 2 page](../scripts/holder-dogfood/draft-api.md) and "The draft API" above cut to a file, with a task, a rule sheet and a check script (it parses the hand-in and greps for what the rules forbid: `compose(`, `.frame(`, a port named in text, `.part(page)`). Sonnet and Haiku on each task; never Opus.

> **Corrected 2026-11-30, leaf `4Ghw8P`:** the legs are prepared in [`scripts/workbench-language-dogfood/`](../scripts/workbench-language-dogfood/README.md), and not run. They are not given the stage 2 page: `kit/API.md` covers it. `studio` holds three instrument Programs of two languages (two members cannot give one delayed, one left and a rest for `.wireEach`), and its references are made from packages of that folder, since no fixture had a transport, a view to draw over or a Control.

| Task | Who the leg is | What it writes | It is not |
|---|---|---|---|
| `studio` | composing | Given the references of a router and two instruments of different languages (the stage 2 fixtures' shapes) and a transport: one workbench file. One family wired whole with one member delayed and one left; one Control; a playhead stacked on the router's view so that the router's own Grips stay reachable; a page of two columns | a founding example, or a game |
| `press` | composing | Given the references of a layout language and a typeface language: one workbench file with two faces, each metrics wire written, no clock, the layout's own pages beside the faces' views in tabs; then a caption stacked on a figure that must not take any hit | a founding example, or a game |
| `gauge` | a language author | A small package (Dialect, Grammar, UI, runtime) for an instrument panel that other people's workbenches will compose: it must be wireable, stackable under a label, playable from the page, and safe in a workbench with no clock. Then the list of what it declared for each of those, and what it could not find out how to declare | composing a workbench at all |

What to read in the hand-ins: whether `page` is handed to `.part`; anything named by text; whether the tree is a literal; `hits`, its value, and whether the `gauge` author gives the view a default; whether the author declares `required`, an `extent` and a Control's input unprompted; each sentence that made a leg guess.

## What I did not verify

- **Nothing in "The draft API" is built or has been given to an agent.**
- **Stage 2 as built.** I designed against its page. Its first two leaves are in flight; I did not read their branch. Every row of "What stage 3 needs of stage 2" is a reading of the page and the plan, not of code.
- **That the analysis can run from data.** `analyze.js` reads `Handle` objects and `Part.program` throughout (I read all 542 lines). That each read has the replacement my table gives is reasoned line by line, not prototyped. The spike ran the analysis from a Grammar's record by turning data back into handles; it did not rewrite it.
- **`defineRuntime` and `defineUI` registering on a Grammar.** Both take the builder (`kit/define/runtime.js` line 45, `ui.js` line 35, signatures read). What a second call on one builder does, and a package loaded twice in one page, are not thought through; stage 2's plan leaves the first open.
- **`composedOf` reading what a check kept.** kit/define keeps facts beside a record in WeakMaps (`GRAMMARS`, `BUILT_WITH`, read in `grammar.js` and `analyze.js`); that a check may add one is a proposal. A record built with `.build()` and one built by `run` must both have it.
- **That the composed record needs no other change.** I read `analyze.js`'s record and grepped who reads `composed.*` in `kit/run` and `kit/page`; I did not read `kit/page/host/session.js` or `main.js`.
- **The host's stack today.** I did not read the CSS or the shell element; "the host sets `pointer-events`" is a proposal, and issue `TarsN5`'s measurement (headless WebKit) is its author's, not rerun.
- **"Marked" as native controls.** Whether a render view's markup may hold a `button` at all under the view contract was not checked.
- **`enumOf` under a `oneOf` for a misspelled generated view**: the message was not probed.
- **`.clock`'s `"audio"` in the enum with a slot check**: that a slot's check runs for it before B004 is by reading API.md, not run.
- **Whether a composing file needs to import `kit/define`** (it may today). No living glue was checked for it.
- **Row 12's count.** My script's heuristic for non-identifier names was too noisy to use; the four files are from a grep read by hand. Other hyphenated part names may exist in tests.
- **Row 10 counts files, not tests,** and counts a file that only mentions `compose(` in a string.
- **The harness sort** (which of the 28 harness code files move and which freeze) is the retire leaf's; I did not read the harnesses.
- **The clients' packages** do not exist; the sequencer, drums, transport, layout and grotesk names are invented.
- **Line counts and leaf sizes** are judgments from `wc -l kit/compose/*.js`, not estimates of effort.

## Questions for Ben

1. **May the kit's own language read what no other language may?** I recommend yes: the workbench check reads each part's built record, its package's Controls and its runtime through a function no package can import, and everything else through `ctx.programs`. You would pick the analysis outside the Grammar (design 1, option D) if "the kit eats its own API" means with no private door: the wires are then checked by a second call, not by the Program's own check.
2. **Do `defineUI` and `defineRuntime` register on the Grammar, so nothing passes packages and runtimes to a composing call?** I recommend yes; it is the path stage 2 already took for views. You would keep the options if a test should be able to compose a part without its UI in force.
3. **Is the page a word of the language (`page.out.<control>` as data), with the page as a real part parked for stage 5?** I recommend yes. You would pick the real part now (option D) if S120 and the page's wiring should be `.wireEach`'s mechanism before any more is written against today's names.
4. **Do S102, S111 and S405 keep their numbers with narrower meanings?** I recommend yes. You would give the remainders new numbers if a code's meaning should never shrink.
5. **`kit/workbench`, imported as `"kit/workbench"`, and `.edge` for `.frame`?** I recommend both; `.frame` is not available (row 2). You would pick the bare name `"workbench"` if the language should read as a package now, ahead of stage 5.
6. **Does `KIT_VERSION` rise when `compose()` retires?** I recommend no: the version gates what a package's manifest may declare, `compose()` was never that, and a bump alone breaks 39 test files and outdates 70 manifests (the deletion plan's figures). You would raise it, to 0.6, if the version should mark every break an agent's file can meet; then it rises once, in the retire leaf, with stage 2's port keys.
7. **A stacked view and the pointer: one key on the stack item, `hits: "marked" | "all" | "none"`, with `"marked"` the default; a package's view may declare its own default; the workbench file wins.** I recommend all three. You would pick two settings (`opaque`, `inert`) if you expect a fourth meaning; a method (`.hits(<view>, …)`) if the tree should hold placement only; no package default if only the person composing should decide; and a `wb-hit` attribute if "marked" must reach elements that are not Grips, Controls or native controls.
8. **Records that call `compose()` are loadable at their commit only**, with a dated block in each harness's README. I recommend this; it is the deletion plan's rule. You would keep a shim in `scripts/` if the render legs' records must be rechecked on the live kit.
9. **A part as a leaf of the tree** (`cell: <part>`, its package's own layout), replacing `.show(<part>)`. I recommend it. You would keep `.show(<part>)` only at the top if a package's layout should never be nested in another.

## Rulings

**Ben, 2026-11-29, session 20.** Asked every open question with the integrator's recommendation: "Yes to all recommendations". So questions 1 to 9 are answered as each recommends: the kit's own language reads through a kit-only door; `defineUI` and `defineRuntime` register on the Grammar; the page is a word of the language; S102, S111 and S405 keep their numbers; `kit/workbench` and `.edge`; `KIT_VERSION` does not rise; `hits` with all three parts; records that call `compose()` load at their commit only; a part is a leaf of the tree.

## Appendix: the probes

Three throwaway scripts, kept here as text. Save each under any folder outside the repo and run it with the checkout's root as its argument: `node <file> <root>`. None is a test.

### Rows 1 to 8: today's kit

```js
// node <this file> <worktree root>
const root = process.argv[2];
const D = await import(`${root}/kit/define/index.js`);
const C = await import(`${root}/kit/compose/index.js`);
const P = await import(`${root}/kit/package/index.js`);
const { defineDialect, defineGrammar, DefinitionError, exact, name, ref, data, opt, enumOf, oneOf, listOf, run, siteOf } = D;

const show = (label, fn) => {
  try {
    const r = fn();
    console.log(`\n[${label}]\n  ${typeof r === "string" ? r : JSON.stringify(r)}`);
  } catch (e) {
    const ds = e instanceof DefinitionError ? e.problems ?? e.diagnostics : e?.diagnostics;
    const lines = Array.isArray(ds) ? ds.map((d) => `${d.code} ${d.message}`) : [`${e?.name}: ${e?.code ?? ""} ${String(e?.message).split("\n")[0]}`];
    console.log(`\n[${label}] refused\n  ${lines.join("\n  ").slice(0, 700)}`);
  }
};
const brief = (ds) => (ds.length ? ds.map((d) => `${d.severity === "warning" ? "warning " : ""}${d.code} line ${d.loc?.start?.line}: ${d.message}`.slice(0, 260)) : "no diagnostics");

// 1. a data-only Dialect (stage 1): the workbench language has no lambdas and no run
let wbDialect;
show("1a a Dialect with only a name", () => { wbDialect = defineDialect({ name: "wb" }); return `accepted; keys ${Object.keys(wbDialect).join(", ")}`; });
show("1b lower() of a Program of it", () => {
  const g = defineGrammar(wbDialect, { root: "wb", constructs: { wb: { opens: [name()], slots: { clock: { kind: "decl", args: [data(enumOf(["display", "none"]))], once: true } } } } });
  const rec = g("w").clock("none").build();
  return { record: rec, lowerKeys: Object.keys(g.lower(rec)) };
});

// 2. which words a slot may not be
for (const word of ["part", "wire", "edge", "frame", "out", "in", "view", "param", "show", "clock", "leave", "wireEach", "check", "build", "plan", "lower"]) {
  show(`2 a slot named '${word}'`, () => { defineGrammar(wbDialect, { root: "wb", constructs: { wb: { opens: [name()], slots: { [word]: { kind: "decl", args: [data("string")] } } } } }); return "accepted"; });
}

// 3. what a root check is handed, and what ctx.error can say
show("3a ctx keys, a kit letter, a warning, sides", () => {
  const out = {};
  const g = defineGrammar(wbDialect, { root: "wb", constructs: { wb: { opens: [name()], slots: { wire: { kind: "decl", args: [data("string"), data("string")] } },
    check(record, ctx) {
      out.ctx = Object.keys(ctx);
      try { ctx.error("S112", "an input wired twice", { at: { slot: "wire", index: 1 } }); out.S = "accepted"; } catch (e) { out.S = String(e.message).slice(0, 120); }
      ctx.error("G001", "a message", { at: { slot: "wire", index: 1 }, severity: "warning", from: { part: "a" }, to: { part: "b" }, fix: "the fix" });
    } } } });
  const b = g("w")
    .wire("a", "b")
    .wire("c", "b");
  const ds = b.check();
  return { ...out, diagnostic: ds.map((d) => ({ code: d.code, severity: d.severity, line: d.loc.start.line, keys: Object.keys(d) })) };
});

// 4. the root's opening name: today's compose names are lowercase letters, digits and -
show("4 a Program named 'coin-bursts'", () => { const g = defineGrammar(wbDialect, { root: "wb", constructs: { wb: { opens: [name()], slots: {} } } }); return g("coin-bursts").build(); });

// 5. the page: a built-in name in a namespace
show("5 ref('part') given 'page', no part declared", () => {
  const g = defineGrammar(wbDialect, { root: "wb", constructs: { wb: { opens: [name()], slots: { part: { kind: "decl", args: [name("part")] }, wire: { kind: "decl", args: [data({ part: ref("part"), name: "string" })] } } } } });
  return brief(g("w").part("a").wire({ part: "page", name: "x" }).check());
});

// 6. run(): what it returns today, and a build option a check could read
show("6 run's result keys, and whether a check sees BuildOptions", () => {
  let seen;
  const g = defineGrammar(wbDialect, { root: "wb", constructs: { wb: { opens: [name()], slots: {}, check(record, ctx) { seen = Object.keys(ctx); } } } });
  const r = run(() => g("w"), { build: { packages: ["x"] } });
  return { result: Object.keys(r), ctx: seen };
});

// 7. the generated reference of a data-only language
show("7 packageReference of the data-only Dialect", () => String(P.packageReference({ name: "wb", version: "0.1.0", dialect: wbDialect })).split("\n").slice(0, 6).join(" | "));

// 8. compose(): what a part's name may be today, and the composed record's keys
show("8 compose: a hyphenated part, the record's keys", () => {
  const leaf = { numberType: "f64", spaces: {}, targets: { js: { accepts: "*", compare: exact() } }, slots: {}, text: () => "" };
  const d = defineDialect({ ...leaf, name: "tone", state: { n: "f64" }, ports: { out: { level: { seam: "f64", from: "n", note: "n" } } } });
  const g = defineGrammar(d, { root: "tone", constructs: { tone: { opens: [name()], slots: {} } } });
  const p = g("double-gauss");
  const c = C.compose("w").part(p).show(p);
  const rec = c.build();
  return { diagnostics: brief(c.check()), keys: Object.keys(rec), part: Object.keys(rec.parts[0]) };
});
```

### Rows 9a to 9f: a composing file through `run` and `callGlue`

```js
// node <this file> <worktree root>: what run() and callGlue say today of a composing file's own code
const root = process.argv[2];
const { defineDialect, defineGrammar, name, data, run, siteOf } = await import(`${root}/kit/define/index.js`);
const C = await import(`${root}/kit/compose/index.js`);
const brief = (ds) => (ds.length ? ds.map((d) => `${d.code} line ${d.loc?.start?.line ?? d.line}: ${String(d.message).slice(0, 150)}`) : "no diagnostics");
const show = (label, fn) => { try { console.log(`\n[${label}]\n  ${JSON.stringify(fn())}`); } catch (e) { console.log(`\n[${label}] threw\n  ${e?.name}: ${String(e?.message).split("\n")[0].slice(0, 300)}`); } };

const wb = defineGrammar(defineDialect({ name: "wb" }), { root: "wb", constructs: { wb: { opens: [name()], slots: {
  edge: { kind: "decl", args: [data("string"), data("string"), data({ scale: "number", offset: "number[]" })] },
} } } });
const leaf = defineGrammar(defineDialect({ name: "leaf" }), { root: "leaf", constructs: { leaf: { opens: [name()], slots: { k: { kind: "decl", args: [data("number")] } } } } });

show("9a run: a build-time read of $ in a Program whose Grammar has no param slot", () => { const r = run(($) => wb($.n > 1 ? "a" : "b")); return { record: r.record, diagnostics: brief(r.diagnostics) }; });
show("9b callGlue: the same read in a glue", () => brief(C.callGlue(($) => C.compose($.n > 1 ? "a" : "b")).diagnostics));
show("9c run: a part opened and never handed to anything, then the workbench Program returned", () => { const r = run(() => { leaf("spare").k(1); return wb("w"); }); return { built: r.record !== null, diagnostics: brief(r.diagnostics) }; });
show("9d callGlue: the same file as a glue", () => { const r = C.callGlue(() => { leaf("spare").k(1); return C.compose("w"); }); return { composed: !!r.composition, diagnostics: brief(r.diagnostics) }; });
show("9e an address of a workbench literal, and an override of it, through run", () => {
  const fn = () => wb("w")
    .edge("a.px", "b.px", { scale: 2, offset: [4, 8] });
  const r = run(fn);
  const site = siteOf(r.record, "arg.w.edge#0:2.offset[1]");
  const o = run(fn, { args: { "w.edge#0:2.offset[1]": 16 } });
  return { line: site?.loc.start.line, value: site?.value, overridden: o.record?.edge };
});
show("9f two Programs of one file whose root and part share a name: both addresses begin alike", () => {
  const a = leaf("w").k(1), b = wb("w").edge("a.px", "b.px", { scale: 1, offset: [0, 0] });
  return { part: Object.keys(a.build()), workbench: Object.keys(b.build()), partSite: siteOf(a.build(), "arg.w.k#0:0")?.slot, wbSite: siteOf(b.build(), "arg.w.edge#0:2.scale")?.slot };
});
```

### Row 10: who calls `compose()` (its second half, the name heuristic, is too noisy to use: see "What I did not verify")

```js
// node <this file> <worktree root>: every .js file under kit, scripts, examples and test that calls compose( or the
// glue loader, sorted into record (under runs/ or massaged/), test, and code; and every part opened with a name that
// is not a JavaScript identifier in a file that calls compose(.
import { readdirSync, readFileSync, statSync } from "node:fs";
import { join, relative } from "node:path";

const root = process.argv[2];
const USES = /\bcompose\(|\bcallGlue\b|\brewriteGlue\b|\bscanGlue\b/;
const files = [];
const walk = (dir) => {
  for (const n of readdirSync(dir)) {
    if (n === "node_modules" || n === ".git" || n === ".claude") continue;
    const p = join(dir, n);
    const s = statSync(p);
    if (s.isDirectory()) walk(p);
    else if (n.endsWith(".js")) files.push(p);
  }
};
for (const d of ["kit", "scripts", "examples", "test"]) { try { walk(join(root, d)); } catch { /* absent */ } }

const kindOf = (rel) => (/\/(runs|massaged)\//.test(rel) ? "record" : /\.test\.js$|\/test\/|\.prerelease\.js$|\/prerelease\//.test(rel) ? "test" : "code");
const counts = {};
const byKind = { record: 0, test: 0, code: 0 };
const hyphen = [];
for (const f of files) {
  const text = readFileSync(f, "utf8");
  if (!USES.test(text)) continue;
  const rel = relative(root, f);
  if (rel.startsWith("kit/compose/") && !rel.includes("/test/")) continue; // the module itself
  const kind = kindOf(rel);
  const top = rel.split("/").slice(0, 2).join("/");
  counts[`${kind} ${top}`] = (counts[`${kind} ${top}`] ?? 0) + 1;
  byKind[kind]++;
  // a root opened with a string that is not an identifier, in a file that composes: <builder>("double-gauss")
  for (const m of text.matchAll(/\b[a-zA-Z_$][\w$]*\("([^"\n]*[^\w$"\n][^"\n]*)"\)\s*[.\n;,)]/g)) {
    if (/^compose$|^import$|^require$|^test$|^describe$|^it$/.test(m[0].split("(")[0])) continue;
    hyphen.push(`${kind} ${rel}: ${m[0].slice(0, 40).trim()}`);
  }
}
for (const k of Object.keys(counts).sort()) console.log(String(counts[k]).padStart(4), k);
console.log("TOTAL", JSON.stringify(byKind));
console.log(`\nopening names that are not identifiers, in files that compose (a heuristic: a call of one string argument): ${hyphen.length}`);
const by = {};
for (const h of hyphen) { const k = h.split(":")[0].split("/").slice(0, 2).join("/"); by[k] = (by[k] ?? 0) + 1; }
for (const k of Object.keys(by).sort()) console.log(String(by[k]).padStart(4), k);
if (process.argv.includes("--list")) for (const h of hyphen) console.log("  ", h);
```

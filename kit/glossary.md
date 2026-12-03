# Glossary

The kit's terms, as ruled on 2026-11-23 ([nomenclature decision](../project/2026-11-23-nomenclature.md)). They are capitalized when used as terms. Earlier project docs predate this list and use some words loosely; where a doc and this list disagree, this list wins.

## The languages

- **Domain Language**: the language a Workbench's Programs are written in, such as the DMG Language. It is a fluent JavaScript chain (`Game("whack").attr(…).timer(…).build()`) with Lambdas in its slots. One per Workbench.
- **Runtime Subset**, or **Bench** (Ben, 2026-11-24): the restricted JavaScript inside Runtime Lambdas. There is one Runtime Subset, shared by every Domain Language, and each Dialect may narrow it. Lambdas in it are lowered to Kernels.
- **Tier** (Ben, 2026-11-27): which rules a slot's Lambdas are lowered by. The language stays Bench; it has two tiers, `bench` (the default: every Kernel ends, with a cost its types bound) and `cpu`. A Dialect's slot declares its tier (`tier: "cpu"`); a helper's tier is inferred, never written.
- **CPU tier**: the tier that gives up Bench's static bounds for run-time **Budgets**: its Lambdas may loop without a bound Bench can check, recurse and grow lists. Each CPU-only feature a Kernel uses is a **Need** (`loop`, `recursion`, `heap`; `text` and `fnref` come later), recorded on the Kernel with its span and summed through the helpers it calls. A Kernel with no Needs is Bench.
- **Budget**: a CPU-tier call's limits, counted the same way by the Reference interpreter and emitted JavaScript in the language's units: steps (a loop pass entered, a Program function called), depth (call nesting) and cells (list items made). One that runs out is a **Trap**, which also covers an item store outside its list (`index`) and a growable list longer than the boundary it crosses (`capacity`); a Trap stops the part (kit/run's N015) with its kind, Kernel and line.
- **Growable list**: a CPU-tier list whose length only the cell Budget bounds (`[]`, or a literal the Lambda changes). It is mutable or read-only; a list a slot or the host hands in is read-only, and changing one is L020.
- **Definition API**: the kit's builders for writing a Language Definition: `Dialect(…)`, `.type`, `.intrinsic`, `.target`, `.check`, `.construct`, and so on. It is the same for every Workbench. Nobody writes Programs in it, only definitions.

## Defining a Domain Language

- **Dream Code**: example Programs written in a Domain Language before it exists (phase 1 of the workflow). It is the input from which a Language Definition is designed. Once the definition exists, Dream Code becomes the first Programs and tests.
- **Language Definition**: the artifact that defines one Domain Language, written with the Definition API. It contains:
  - **Dialect**: what the language means: types, Iteration Spaces, intrinsics (with how each target spells them), forbidden calls, targets and domain checks. The DMG Dialect is `kit/dialects/dmg/`.
  - **Grammar**: the constructs (`Game`, `component`) and their slots, each slot a declaration, a Build-time Lambda or a Runtime Lambda. "Grammar" never means a whole Domain Language.
  - **Library** (`lib/`): intrinsics written in the Runtime Subset itself, so they reach every backend.
- **Workbench**: a Language Definition plus a Workbench Declaration, a Skin, a Book and Programs, running as one page.
- **Workbench Declaration**: the `Workbench(…)` file. It declares what the tool does (views by role, commands, the lab scope), not how it looks.
- **Skin**: the `Skin(…)` file. It declares how the tool looks.

## Seams and composition

- **Seam type**: a type in the small closed vocabulary every package's ports are written in (`point2@cell`, `vec2@px/s`, `Event<{ at: point2@cell }>`; [kit/seam](seam/README.md)). Not a second type system for lambdas: a Dialect pairs each port's seam type with its own types.
- **Port**: a Dialect's declared output (`ports.out`) or input (`ports.in`). Values cross between parts only through ports. An **Event** port carries the records one step produced; any other port is a value, read each step. A **port family** (`each`, `to`) has members, one port per name the Program declares or per input it names, so which ports a Program has follows the Program; a value output may be `declared`, known when the Program is built.
- **Frame**: a coordinate space (2 or 3 dims) or unit (1 dim) a Dialect measures in. Frames of different Dialects are different frames even when named alike. The kit declares one shared unit, `s` (seconds).
- **Edge**: a diagonal affine map `{ scale, offset }` per axis between two frames: a Dialect's own (`edges(record)`) or a workbench file's (`.edge`), which may be derived from the two frames' extents (`"fit"`, `"stretch"`, or an anchored edge, `{ scale, anchor }`). A path of edges plans each conversion on a wire, and kit/run plans them again when a rebuild changes a record.
- **Workbench file**: the one Program file that puts packages' Programs together, written in the kit's own language ([kit/workbench](workbench/README.md)): `workbench("<name>")` with `.part`, `.wire`, `.edge`, `.clock` and `.show`. It owns every fact that spans two parts, and holds no lambdas.
- **Composed record**: what the workbench's check makes of a workbench file, the parts with every wire planned as data; kit/run runs it ([kit/workbench](workbench/record.md)).
- **Part**: one Program handed to a workbench's `.part`, named by its root's opening name (`maze("level")` is the part `level`).
- **Handle**: `part.out.<port>`, `part.in.<port>` or `part.frame.<name>` on any builder: a read-only name of one part's port or frame, passed to a workbench's `.wire`, `.edge` or `.show`, or to a slot whose argument is `handle(<side>, { of })`, which records it as `{ part, side, name }` (`member` too for a port family's member, `<part>.out.<port>.<member>`; `family: true` for a whole family). An argument value, but not a JavaScript value: a Program's code may pass one and may not read, compare or compute with it (S301).
- **Control**: a named source of records a person makes, declared in a package's UI with a kind from the kit's closed list, and bound by its name to the Dialect's Event input of that name (or, with `to`, to a param or an argument). In a workbench file, a Control with an input is played from the page with no wire written, as its part's own, `page.out.<part>.<control>`; written wires share one, `page.out.<control>`. A `record` Control's record is its input's own, and only a view sends it.
- **Grip**: a handle a view draws and a person drags, declared in a package's UI, placed by the Dialect from state, and bound to one Target. It is not a Handle, which names a port.
- **View**: a picture of one part that a package's UI declares and a layout places. It is handed a snapshot and sends four events, and it decides nothing. It is drawn by a render function or by a custom element.
- **Render view**: a view whose module exports a pure `render(snapshot)` that returns markup. The kit's Shell puts it on the page, and the kit can run it without a browser.
- **Tool**: a package with no Dialect that shows facts about the workbench itself and acts on it (`defineTool`): its views are Panels, it is no Part and has no run, and a workbench file places `<tool>.view.<view>`.
- **Panel**: a pure function `layout(snapshot, ui)` that returns a tree of boxes. The kit solves where each box goes, so it can say what does not fit and draw a picture with no browser ([kit/panel](panel/README.md)). A package declares one as a view, which the page draws as the kit solved it ([kit/view](view/README.md#the-panel-on-the-page)). A **Piece** is a small component the kit ships for panels, written with the same nodes.
- **Drag**: a render view's gesture (`wb-drag`) that sends a `record` Control's record while a person drags, with a target's fields (`wb-over`) or a frame point (`wb-point`).
- **Shell**: the kit's one element for render views, `<wb-view>`. It updates the page in place, applies the frame rule and turns the markup's gesture attributes into the view's events.
- **Target**: `param.<name>` or `arg.<address>`, what a Grip, a Control with `to`, a custom element's `wb-edit` or an action's edit changes.
- **Named shape**: a data shape a Grammar declares under a name of its author's (`shapes: { <node>: <shape> }`), written wherever a kit shape name may be. It may hold itself, which is how one argument takes a tree; its depth is counted per name.
- **Argument address**: one argument of one builder call: the call's Ref id, `:<i>`, and a path (`.<key>`, `[<i>]`).
- **Write-back**: a release, an action's edits or an applied edit, written into the Program's text as literals, one undo step each.
- **Runtime**: a package's runtime module (`defineRuntime`): its `clock`, `init` and `step`, plain JavaScript over the Dialect's state. Not a Runtime Lambda, which is lowered; a runtime is trusted and calls the Program's compiled lambdas.
- **Clock source**: what moves a run's workbench time, declared in the workbench file (`.clock`) and carried by the composed record (`clock`): `display` (a display's frames; the default) or `none` (only an input moves it, so every part steps on demand). Not a part's clock, which is its runtime's (`tick`, `frame` or `demand`) and says when that part steps ([kit/workbench](workbench/record.md), "The clock source").
- **Core**: what holds a workbench whether or not it runs: its loaded packages, its text and history, its test results, its diagnostics and its run, with a status (`empty`, `loading`, `unbuilt`, `unrunnable`, `running`) and notices of change. It has no page of its own, so one page may hold two ([kit/core](core/README.md)).
- **Workbench time** (`T`): the one clock a workbench runs on, in seconds from 0, in exact rationals ([kit/run](run/README.md)).
- **Instant**: a value of `T` at which at least one part is due (a tick part's multiple of its period, a display frame). Within an instant, parts step in wire order.
- **Snapshot**: a part's committed state after a step, with its outputs and revision; nobody sees a part halfway through a step. A consumer reads its producer's latest snapshot (a delayed wire, the one before the instant).
- **Revision**: which build of a part a snapshot came from, in one run (`level@3`): it starts at 1 and bumps only when the part's content key changes. Consumers see it as `inputs.$rev`.
- **Content key**: the hash of what determines a part's built record and Kernels (the kit version, its package's key, the canonical record; [kit/build](build/README.md)); a package has its own (kit/package's). What a cache would reuse a result by; comparable across runs, where revisions are not.
- **Input log**: every outside input of a run (a pad, a param, a rebuild, a display frame), stamped with `T`. A run is a pure function of the composed record, its params and its input log.
- **Diagnostics slot**: one named part of a workbench's one list of diagnostics (`host`, `tests`, `load`, `halted`, `page`, `run`, in that order), each written in its own way ([kit/core](core/README.md)). It is not a diagnostic's `source`.

## Programs and compiling them

- **Program**: text written in a Domain Language. Running its fluent chain builds the program; its Runtime Lambdas are lowered.
- **Lambda**: a function in a slot.
  - A **Build-time Lambda** is full JavaScript, run once while the Program is built; its result is folded in as data.
  - A **Runtime Lambda** is in the Runtime Subset and is lowered to a Kernel.
- **Default number type**: the type a Dialect gives a number literal where nothing else does (`numberType` on the Environment): `f64` for the DMG Dialect, `f32` for fields. A literal elsewhere takes the type of the value it meets.
- **Environment**: what lowering resolves names and types against: a Dialect plus one Program's declarations (its components, attributes, events). In code it is `Environment` (`kit/lower/environment.d.ts`).
- **Kernel**: a lowered Runtime Lambda: a typed function in the IR, plus the Iteration Space it runs over.
- **Iteration Space**: what a Kernel runs over: per entity, per pixel, once per tick. ("Domain" means the subject area, as in Domain Language, never this.) In code it is the `space` field of a Kernel.
- **IR**: the core intermediate representation (`kit/ir`): types, Kernels, effects, declarations and spans. Every front end lowers into it and every backend reads it. Say "core IR" only when contrasting it with another form.
- **LIR**: the lower IR, for backends that are not JavaScript. Its first stage ([kit/lir](lir/README.md)) is the one GLSL takes: no f64, explicit conversions, intrinsics bound to their spellings. A later stage makes a store's integer rule explicit wrap and clamp operations. A form a Dialect adds above the IR gets a descriptive name, such as "the DMG entity form," not another acronym.
- **Reference interpreter**: the small, slow interpreter over the IR that says what a Kernel means (`kit/interp`). Emitted JavaScript is compared with it exactly and emitted GLSL within a tolerance, so it is the oracle where a Dialect's operators leave no runnable closure. The pixel debugger steps it.
- **DMG Spec**: what the DMG Workbench's own `.build()` produces. The DMG's code calls it "IR"; in ours it is always the DMG Spec.

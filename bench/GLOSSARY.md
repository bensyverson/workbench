# Glossary

The terms the Bench documents and the Rust crates still use, as ruled on 2026-11-23 ([nomenclature decision](../project/2026-11-23-nomenclature.md)) and kept when the JavaScript kit retired ([the map](../project/2026-12-09-js-kit-retirement-map.md)). They are capitalized when used as terms. Dated project documents predate this list and use some words loosely; where one and this list disagree, this list wins. The specs are [LANGUAGE.md](LANGUAGE.md), [MODULES.md](MODULES.md), [VIEWS.md](VIEWS.md), [WORKBENCH.md](WORKBENCH.md) and [BOOK.md](BOOK.md).

## The language

- **Bench**: the small checked language every Program and workbench file is written in: values only, no references, failure as values, the same answer on every backend ([LANGUAGE.md](LANGUAGE.md)).
- **Program**: one Bench file of a package, with a `language` block (its clock, `init`, `step`, and optionally `ui`).
- **IR**: the typed intermediate representation the checked tree lowers into (`crates/bench-ir`); every backend reads it.
- **LIR**: the lower IR for backends that are not the interpreter: no f64, explicit conversions and wraps (`crates/bench-lir`). GLSL and wasm take it.
- **Budget** and **Trap**: a run's counted limits (steps, depth, cells) and the stop that follows when one runs out, or an index, conversion or capacity fault. A Trap stops the part with its kind and line.

## Workbenches

- **Workbench**: a workbench file, the packages it puts together, a book and the page that plays them.
- **Workbench file**: the one Program file whose root is the kit's `Workbench` builder: `.part`, `.wire`, `.edge`, `.clock`, `.show`. It owns every fact that spans two parts ([WORKBENCH.md](WORKBENCH.md)).
- **Part**: one Program handed to a workbench's `.part`.
- **Port**: a Program's declared output or input. Values cross between parts only through ports. An **Event** port carries the records one step produced; any other port is a value read each step.
- **Handle**: a typed, read-only name of one part's port, field or frame, passed to `.wire`, `.edge` or `.show`. Not a Grip.
- **Frame**: a coordinate space (2 or 3 dimensions) or unit (1) a package measures in. Frames of different packages differ even when named alike.
- **Edge**: a diagonal affine map `{ scale, offset }` per axis between two frames, written in the workbench file or derived from the frames' extents.
- **Composed record**: what the workbench check makes of a workbench file: the parts with every wire planned as data. The run plays it.
- **Clock source**: what moves a run's workbench time, declared by `.clock`: `display` (a display's frames, the default) or `none` (only an input moves it).
- **Core**: what holds a workbench whether or not it runs: loaded packages, text and history, diagnostics and the run. It has no page of its own (`crates/wb-core`).

## Running

- **Workbench time** (`T`): the one clock a workbench runs on, in seconds from 0, in exact rationals.
- **Instant**: a value of `T` at which at least one part is due. Within an instant, parts step in wire order.
- **Snapshot**: a part's committed state after a step, with its outputs and revision. A consumer reads its producer's latest snapshot.
- **Revision**: which build of a part a snapshot came from, in one run; it bumps only when the part's content key changes.
- **Content key**: the hash of what determines a part's build (its package's key, its record, the version). Comparable across runs, where revisions are not.
- **Input log**: every outside input of a run (a pad, a param, a rebuild, a display frame), stamped with `T`. A run is a pure function of the composed record, its params and its input log.

## Views

- **View**: a picture of one part that a package's `ui` block declares and a layout places; a Bench function returning nodes ([VIEWS.md](VIEWS.md)).
- **Panel**: a view whose function returns a `Box` tree the panel solver lays out with no browser, so it can say what does not fit and draw a picture (`crates/wb-panel`).
- **Control**: a named source of records a person makes (a slider, a key, a pad), declared in a package's `ui` block and bound by name to an input.
- **Grip**: a handle a view draws and a person drags, bound to one Target. Not a Handle.
- **Drag**: a gesture that sends a `record` Control's record while a person drags.
- **Target**: a param or a literal in the Program's text, which a Grip, a Control with `to` or an action's edit changes.
- **Write-back**: a release, an action's edits or an applied edit, written into the Program's text as literals, one undo step each.

## The host

- **Capability**: one thing a place may offer a Program (`host.file.pick`, `host.date`, `host.store`, `host.file.save`). A Program never declares them: the kit finds the set by what the Program uses ([HOST.md](HOST.md)).
- **Profile**: the kit's description of one target (`full`, `gpu`): the needs it supplies, the needs it emulates slowly, and a tip for each it lacks. `wb check --target <profile>` holds a Program's hooks to it; a package may promise one in its manifest's `targets` but never defines one.
- **Place**: where a Program runs and what it offers: the page in a browser, the page in a Claude artifact, headless `wb run`. Each compares a Program's capability set with its own before the run starts.
- **Input** (host): a value the host puts in the run's log at its instant: a picked file, the wall clock, the kept values at the start. Not to be confused with a `step` input.
- **Effect**: a request a step pushes on an event output (`Save`), which the host performs after the instant commits, never on replay.
- **Outcome**: what became of a request, an input of the request's outcome union (`.done`, `.refused`, `.failed`) that carries the request, routed by the port the request left on.
- **Blob**: bytes the host holds and that never change (a picked file's content): a handle, equal by hash, free to copy and to keep in the state.
- **WallTime**: the wall clock and the person's time zone, a parameter of `step` found by its type, logged once and on drift.
- **keep**: a mark on a field of the state record: its value survives an edit that runs `init` again, in memory only.
- **persist**: a mark on a field of the state record: its value is kept between visits, in the place's own store.

## The workflow

- **Dream Code**: example Programs a model writes before it reads Bench's rules, in a domain language of its own design (a fluent builder in JavaScript), so the design starts from the domain and not from our API. A hypothesis, not yet the guide's workflow (Ben, 2026-12-09): after a few examples the model reads the rest of the guide and revises its Dream Code into Bench, a second chance to design once it has seen its own examples ([backlog](../project/backlog.md), "Dream Code first").

## Dropped with the JavaScript kit

Domain Language, Runtime Subset, Tier, CPU tier, Growable list, Definition API, Language Definition (Dialect, Grammar, Library), Skin, Workbench Declaration, Seam type, Render view, Tool, Shell, Named shape, Argument address, Runtime, Diagnostics slot, Lambda (Build-time and Runtime), Default number type, Environment, Kernel, Iteration Space, Reference interpreter, DMG Spec. They name machinery of the retired JavaScript kit; `git show f17fc1ef:kit/glossary.md` has them.

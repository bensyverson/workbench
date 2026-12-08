# The environment: how understandable can we make it?

*2026-12-08, session 69 (vision69). A vision for Ben to react to, not a plan: nothing here is built or scheduled, and the main thread files work from it. Ben's question: "I want to explore how delightful we can make the development environment for the human, with a focus on understandability. Some obvious candidates: great type-aware autocomplete; command-click a symbol to go to its definition; highlight a code line when the debugger is paused. What else might we do? We own the entire stack, from the language down to the runtime. What unfair advantages do we have that other languages would LOVE to have?" Ideas were read from LoadHigh's web environment vision (`../loadhigh/project/2026-11-09-web-environment-vision.md`) and from Manuel's compiler debugger (the lineage entry in [the backlog](backlog.md)); ideas only, no code or prose, per [the delivery decisions](2026-11-23-delivery-decisions.md).*

## The idea in one paragraph

In an ordinary language the text you read and the thing that ran are two objects joined by guesswork: a debugger attaches to a process, a profiler samples it, a language server guesses at it from outside. Here they are one object. A run is a function of the text and an input log, the whole compiler is in the page, and every value, pixel and sample can be made again on demand with a recorder attached. So the environment can keep two promises no ordinary IDE can: **the text shows what it did** (code wears its values, its ranges and the lines that ran), and **everything on screen can answer "why?"** (the answer is always a place in the text and a moment in the log). The rest of this document is what follows from those two promises, what each costs, and what to build first.

## What we have that other languages would love

Each fact below was checked in the code or its docs on 2026-12-08. The limits matter as much as the facts, so they are listed too.

| # | The fact | Where it is | What it buys |
|---|---|---|---|
| 1 | **A run is a pure function of the text and an input log.** The run keeps every outside input and a sha256 of the state after every step; `replay` compares them; a record made on one engine replays on another. Time and random numbers are passed in, values are copies, and the math is our own, so native and wasm agree bit for bit. | [wb-run](../crates/wb-run/README.md), `bench-math`, LANGUAGE.md `[guarantee.runs]`, `[values.copy]` | Any moment can be made again exactly, so a question about the past is answered by running it again with a recorder. Rewind, branch and diff are exact. |
| 2 | **Every call is bounded, and checking is cheap.** A hook runs under a step budget counted alike on every backend (`[decide.budgets]`). Checking `lens.bench` took about 4 ms natively (20 runs of `wb bench check examples/lens-bench-live/lens.bench`, [page core design](2026-12-07-page-core-design.md)). There is no I/O. | bench-rt's budgets | The environment may run your code speculatively: on a hover, on each frame of a drag, on fifty variants. Nothing hangs and nothing leaks. |
| 3 | **The whole pipeline is one wasm in the page, and the same core is the `wb` command.** `wb-wasm` and `wb-cli` only wire. | [the migration plan](2026-12-04-rust-core-migration-plan.md), Architecture | No language server and no round trip, inside an artifact too. A feature written as a core query is also a command an agent can call. |
| 4 | **The timeline holds the Program.** A text edit is a log entry; scrubbing shows that moment's text, values and undo state. | [the design](2026-12-02-timeline-holds-the-program-design.md); built for a single Program (`fecTEO`) | Time travel includes the code. "It worked a minute ago" is a place you can go. |
| 5 | **Types carry the domain.** A number's range is in its type (`f64 in <lo>...<hi>`), a param names its unit and curve, a port is tagged with a frame, and a `///` comment already titles a slider. A Program is a chain of builder steps: the domain's own words. | MODULES.md `[range.type]`, `[param.unit]`, `[frame.decl]`, `[builder.decl]` | No plugin per domain: what a value means, its limits and the control that edits it are derivable. |
| 6 | **A literal in the text is an addressable, writable place.** A Grip, a bound input, a slider and a Control with `to:` write a literal through one path, as one undo step, and say why when they cannot (H011). | VIEWS.md `[path.literal]`, `[control.to]`; wb-core `Cache::write_at` | Two-way binding between the text and the thing is already the rule. The editor can be one more writer. |
| 7 | **Views are Bench, and the checker knows what each reads.** The page already redraws a view only when the state it reads moved. | bench-check `Checked::view_reads`, wb-core `drawn_on` | "What depends on this?" has a static answer for views today. |
| 8 | **A recording tracer exists and costs nothing when off.** A second instantiation of the IR interpreter reports every node's span, value and touched locals (about 19 KB gzipped: page core design, question 12). `wb bench trace` and the Debugger pane read it; the GPU path has a CPU form with source spans (`wb gpu --pixel`). | bench-ir `interp/trace.rs`, [wb-commands](../crates/wb-commands/README.md), `bench_gpu::trace_pixel` | Every value has a history we can record on demand, without slowing the live run. |
| 9 | **Findings are data, and failure is small.** A diagnostic is `code, severity, message, tip, range, edits`, and the edits are machine-applicable (`[decide.fix-its]`, `wb bench fix`). A text that checks runs; the only stops are named traps, each reported at the expression that stopped (`[decide.trap-span]`). | wb-base, LANGUAGE.md | An error can carry its cure. A crash has an exact place and an exact moment. |
| 10 | **The in-page agent and the CLI read the same core.** The agent's one tool is a Bench snippet over the `wb` verbs, with the open document in scope. The book's `wb:` links are planned on the same command table (`QhbqGq`). | [wb-agent](../crates/wb-agent/README.md), [the book design](2026-12-08-book-design.md) | A feature built once serves the person, the in-page agent and a model following `guide/`. |

Three smaller ones. **Packages are hashed** (`wb package hash`), so a text, a log and the hashes are a complete bug report: a moment you can send, which opens as exactly what you saw. **There is no third kind of change**: everything a person does is an edit of the text or an input in the log, where LoadHigh needed "poke versus change". **The reference is already in the page**: LANGUAGE.md and WORKBENCH.md are compiled into the wasm for the agent's prompt, with stable rule ids.

**The limits, found while checking:**

- **A view's render cannot be traced.** bench-ir lowers no `ui` entries (the backlog's "stepping a view's render"), and a view's nodes carry no source span.
- **The editor is a `<textarea>` over a painted highlight layer** ([web/README.md](../web/README.md)). It can be painted on (spans, the debugger's mark) but cannot hold a widget inside a line.
- **Text and values live in two instances.** The editor core paints the text and never runs a program; values are the run worker's. A value shown in the editor crosses as bytes, as the debugger's mark does today.
- **The checker has no query by position.** It records a type and a resolution for every expression (`Checked::ty`, `expr`), but nothing answers "what is at this offset?". No completion, type hover or go-to-definition exists in `crates/` or `web/`.
- **A workbench with clock `none` has no timeline** (Lens Bench, the PEG playground). Its axis is the undo history.
- **A composed workbench's run is not on the page's timeline yet**, and it does not keep which log inputs applied at an instant.
- **The GPU agrees within a tolerance (1e-3), not bit for bit**, and it cannot trap.

## The delights, by the question a person is asking

Cost is S (days, on a seam that exists), M (a leaf or two, one new seam) or L (a design of its own). State is *exists*, *half-built* or *new*. Names and numbers in the scenes are illustrative.

### "What does this mean?"

*Scene, the FM synth.* The caret is inside `.op(m, ratio: 14.0, level: 1.0, …)`. Resting on `ratio` shows a card: its type and range, the `///` line the package wrote for it, and the value 14.0 in force. Typing `, ` offers the fields this step has not been given yet, each with its range and default. After `env: ` the list is the envelope names this Program declared, and nothing else, because the place takes a name of that kind.

| Delight | What a person sees and does | Seam | Cost, state |
|---|---|---|---|
| **A card that tells the truth** | Rest on any name: its type with range and unit, its `///` doc, where it was declared, and its value now. For a state field, also which views read it. | The checker's per-expression type and resolution; fact 7; the run's state. Needs the position query. | S–M, new |
| **Go to definition, everywhere** | Command-click a builder step and land on its field in the package's `pub builder`; a kit function (`smoothstep`) opens the kit's own Bench source; a rule id in a finding (`[range.into]`) opens the rule's paragraph. | A workbench's package files are already texts in the picker under one history; a clicked finding already reveals a file and caret; the kit's built-in packages are Bench, and the reference text is in the wasm. | S–M, new |
| **The type is the control** | Put the caret on a literal whose place has a range: a slider appears under the line with the type's ends, unit and curve. An enum literal offers its members; a color, a swatch. Dragging previews every frame and commits one undo step. | Fact 6: the bounds (`slider_state`, `param_range`) and the write path exist. New: going from a caret to an address, the reverse of what a Grip does. | M, half-built |
| **Completion from the checker** | The list holds only what the place takes, in the domain's words, with ranges and defaults. A choice that would be refused is never offered. | The checker knows a place's expected type; it needs a parse that survives a half-typed line and a popup placed at the caret. | M–L, new |

### "What is it doing right now?"

*Scene, a pendulum a model made from `guide/`.* The person opens `step`. Beside each line, in a quiet right-hand margin, is the value that line made in the instant on screen: the angle, the angular velocity, the energy. The lines that ran have a faint bar; the `if` branch that handles the string going slack has none, because it has never run. Dragging the scrubber makes the numbers move and the bars flicker.

| Delight | What a person sees and does | Seam | Cost, state |
|---|---|---|---|
| **Values in the margin** | Each visible line shows the last value it computed; a number that changes gets a small trace over recent instants, a list its count, a color a swatch. With no run, a `preview` sample supplies the state. | Fact 8: `Run::hook_call` and the tracer already give every node's value at the current instant. New: a margin layer on the editor's line pitch, traced once per display frame for the visible lines only. | M, half-built |
| **Lines that ran** | Lit: ran this instant. Dim: never ran in this session. In the PEG playground, the grammar rules that fired for this input light up. | The same trace with no values kept, so cheaper. | S after the margin |
| **Cost you can see, exactly** | A bar per line of the steps it took, as a share of the budget. It is the same on every machine and every run. | Steps are counted alike on every backend, and the tracer sees every node that ran. Serves language principle 9. | S–M, new |
| **A timeline with landmarks** | The scrubber shows ticks where a text edit, an input, a note or a trap happened. | All four are in the log or the record already. | S, new |

### "Why is this here?"

*Scene, an epidemic model.* The plot's peak looks too high. The person clicks the peak. A chain opens: this point is the state's infected count at T = 41; it was set by this line of `step`; that line read the contact rate, which the person moved with a slider at T = 3.2 (log entry 14), and the susceptible count, set one instant earlier by the line above. Each hop is a link: it moves the editor's mark, and where it crosses an instant it moves the scrubber.

This is the backlog's "lineage" entry, form 2, and the parked `wb why`. Fact 1 is what makes it possible at all: we do not have to have been recording when the value was made.

| Delight | What a person sees and does | Seam | Cost, state |
|---|---|---|---|
| **Why this value, within an instant** | Click a value in the margin or a state pane: the line that set it, and the values it read. | Record, for one traced call, which node last wrote each local and field (the tracer reports `touched`). | M, new |
| **Why this value, across time** | The chain continues into earlier instants and ends at inputs and literals. | Replay from the nearest checkpoint for each hop; a single Program's record names the inputs each step applied. | L, new |
| **Why this element** | Click anything a view drew: the view line that made it and the state it read. Hover highlights, command-click goes (LoadHigh's "point and go"). | bench-eval would stamp each node with the span of the call that made it; today nodes carry none. | M, new |
| **Why this pixel** | Click a pixel on a GPU surface: the path through the shader, ending on the `return` that gave the color, with the GPU's own value beside it. | Built as a library and as `wb gpu --pixel`; the pane is not drawn. | S–M, half-built |
| **Why this sound** | Click a moment on the FM synth's scope: the block's instant, the voices sounding, and the key-down that started each. | A sample index is an instant (samples over the rate); then the chain above. | M after "across time" |
| **Why not** | A dim line says why: "the condition on line 40 was false: 0.4 > 2.0". | The trace has the condition's value; find the nearest branch that skipped the line. | S after the margin |
| **Who wrote this** | Rest on a literal: "set by dragging the radius handle, three steps ago", or "by the agent, in answer to …", with a jump to that step. | History steps have identities and the agent's writes are tracked by request; a step's origin is not recorded yet. | S–M, new |

### "What if?"

*Scene, Lens Bench.* The person drags the slider that appeared under a surface's radius. The cross-section, the spot diagram and the margin values all move together, because with no clock the whole run is one instant and everything is downstream.

| Delight | What a person sees and does | Seam | Cost, state |
|---|---|---|---|
| **Edit a literal, watch everything downstream** | The margin values that changed flash; the views follow. | A drag's preview is already a rebuild once per frame; this is the margin plus the literal control. | free once both exist |
| **A ghost of the run before** | Hold a key while dragging: the pendulum's old path stays, dotted, under the new one. Same inputs, two texts. | Needs a second session in the run worker, which the book's live figures also wait for. A cheaper form overlays plotted values only. | L (M for the cheaper form), new |
| **A sweep** | Choose a param: the environment runs a dozen values and shows the peak against the contact rate. | Fact 2 makes it safe. Best built first as a `wb` verb. | M–L, new |

### "What changed?"

| Delight | What a person sees and does | Seam | Cost, state |
|---|---|---|---|
| **A diff of two runs** | One log, two texts (before and after an edit); or one text, two logs. The page names the first instant where they part and the state fields that differ there. | `replay` already stops at the first hash that differs (N005). New: a field-by-field diff of two states, and a place to show it. | S–M, half-built |
| **What the agent's change did** | After an Ask request: the text diff, and beside it "the peak fell from 412 to 388; the runs part at T = 0". | The request is one undo step; the run diff above. | S after the run diff |
| **Keep this as a test** | A button turns the session's log into a package test. Pin a margin value to say what must stay true ("at T = 2 the angle is within …"). A failing test opens paused at the first instant that differs. | Records and replay exist. Expectations need a small Bench design (the backlog's "logged package tests"). A whole-state hash is too brittle to be the only form. | M, new |

### "Teach me"

| Delight | What a person sees and does | Seam | Cost, state |
|---|---|---|---|
| **A finding that offers its cure** | Under the underline: the fix as a ghost diff and an Apply button; the rule's own paragraph one click away. For a literal out of range, the slider with the value shown past its end. | Fact 9. The page's finding row carries the fix as words only; the checker's edits stop at `wb bench fix`. | S, half-built |
| **A trap that replays itself** | "Index 12 of a list of 12, at T = 8.4, after input 31." One button goes to the instant before and opens the trace on the node that stopped. | Traps are deterministic and carry a span; the timeline and the Debugger exist. | S–M, new |

The book ([ruled](2026-12-08-book-design.md) as Markdown with `wb:` links) can point into all of this: a link that reveals the line behind a figure is one more verb once lineage exists, which is the un-park trigger the backlog's lineage entry names.

## The three Ben named, in our version

**Autocomplete.** An ordinary editor completes names. Ours offers only what the place takes, shows a range, a unit and a default, completes a ranged number to its default with the slider already under it, and after a builder's `.` lists the domain's steps with their one-line docs. Because a text that checks runs, an accepted completion cannot fail later for a reason the checker could have caught. It is the most expensive of the three (a tolerant parse, and a popup over a textarea), so its cheap first form is a list in the card: "what fits here".

**Command-click to definition.** In an ordinary IDE the trail ends at a type stub or a binary. Ours does not end: a package's source is a text in the same picker, the kit's own packages are Bench with doc comments, and the language reference is in the page. It runs the other way too, to the views that read a field and the steps that write it. And it runs from things, not only names: command-click a drawn element or a slider and land on the line that made it.

**The paused line.** Half of this exists: the Debugger pane steps one call, paints the step's span in the editor and brings its file to the front. What is unusual is already true of it: nothing is paused. The pane traces a second copy of the instant, so stepping backward costs what forward costs, and the page stays live. Ours should add the state before and after the step, the inputs that arrived at this instant, and the text as it was then (free, by fact 4). A breakpoint here is not a trap in a process. It is a search, answered by replay: "find the first instant where this line runs", or "where the infected count passes 900". "When did this line last run?" is a question an attached debugger cannot answer.

## What to build first

Ranked by delight per cost. "Agents" says what the same work gives the in-page agent and a model authoring from `guide/`.

| # | Build | Cost | Stands on | Agents |
|---|---|---|---|---|
| 1 | **"What is here": the position query, the card, and go to definition** | S–M | the checker's per-expression types and resolutions; the reveal a clicked finding uses | A verb that answers type, range, unit, doc and definition for a place, and lists what fits there. A model stops guessing field names. |
| 2 | **Fix-its and rule text in place** | S | diagnostic `edits`; `wb bench fix`; the reference in the wasm | The CLI has it. The in-page agent gains an "apply the safe fixes" verb. |
| 3 | **The margin: last values, lines that ran, why not** | M | the recording tracer, `hook_call`, the mark's paint path | The same rows as text: a model sees what `step` computed without writing a probe. |
| 4 | **Every literal is a control** | M | `[path.literal]`'s one write path and the type's bounds | Little directly; it makes the agent's edits easy for a person to tune afterward. |
| 5 | **Run diff by field, then "keep this as a test"** | S–M, then M | per-step hashes, `replay`, records | The largest gain for a model: a regression oracle it can make by playing its own workbench. |
| 6 | **Why, within an instant; why this element; the pixel pane** | M each | the tracer's `touched`; node spans from bench-eval; `trace_pixel` | `wb why` (parked) becomes real. "Why is the trail purple?" gets an answer with a line number. |
| 7 | **Completion from the checker** | M–L | item 1's query, plus a tolerant parse | Small: a model reads item 1's list. |
| 8 | **The paused line, grown: state, inputs, breakpoints as search** | S, then M | the Debugger pane, the timeline | "Find the instant where …" is a strong verb for an agent checking its own work. |

**Start with 1 and 2 together.** Both are small. Item 1's position query is the footing for 4 and 7, and each of the two ships as a command before it ships as paint. Then 3, which is the feature a person will show someone else. Item 6's cross-time form and the ghost run are the two L's; they wait until 3 and 5 have shown how people use the smaller forms.

Adopt one rule from LoadHigh's vision for all of it: **no environment feature exists only in the UI.** Each is a core query with a `wb` verb first, and the page paints its answer. That one rule is what keeps people and agents on the same tools.

## What not to do

- **No package code in the editor as JavaScript.** If a type wants its own small picture in the margin (an envelope as a curve, a surface as an arc), that is a Bench function from the value to a node. The page already chooses a result's view by the value's shape; a per-type presenter extends that, in Bench. This is the "no lasting JavaScript escape hatch" ruling applied to the editor.
- **No JavaScript editor component** (CodeMirror, Monaco). It would hold decisions in `web/`, whose rule is that every branch is about the browser. Everything above is designed as paint the core computes: spans, a margin, a strip under a line, a popover. If that is outgrown, the answer is an editor surface the core draws.
- **No "set variable" in the debugger.** A value changed behind the text and the log is a state no replay can reach. A different value is an edit or an input, and then it is on the timeline.
- **No breakpoint that halts the run worker mid-call.** Every call is bounded and the watchdog measures silence. A breakpoint is a search over replay.
- **No running a repaired guess of broken text** to keep the margin alive. A text that does not build changes nothing; the margin shows the last good run's values, marked as such.
- **No suggestion that has not been checked.** A completion, or a model's inline proposal, that would be refused is not shown. "Familiar means faithful" covers the editor too.
- **No wall-clock profiler presented as the truth.** Step counts are the same everywhere; milliseconds are this machine's, and are labeled so if shown.
- **No tracing in the hot path.** The tracer stays a separate instantiation, used on demand for the visible lines, one instant per frame.
- **No workbench's words in the environment.** No lens-aware card, no synth-aware margin. Everything derives from types, ranges, units, docs and what the checker knows, so the epidemic model a model wrote this morning gets all of it.

## For Ben

1. **The editor surface.** Everything ranked above fits in paint layers over the textarea. Values inside a line, or a slider sitting on its literal, would need a core-drawn editor. Recommended: stay with layers through item 8, and revisit only if the margin proves too far from the code.
2. **How quiet by default.** The margin and the lit lines could be always on, or one toggle away. Recommended: on in the function the caret is in, off elsewhere, so the page stays calm.
3. **Whether "keep this as a test" is v1.** It is the item that most helps a model authoring a workbench, and it needs a ruling on how an expectation is written in Bench.

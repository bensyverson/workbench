# Bench language foundations: ten questions before C3 is revised

*2026-12-04, session 42. Ben asked ten questions before C3 ([the draft](../scripts/bench-lang-trial/drafts/round2/c3.md), [round 2's findings](2026-12-03-bench-language-trial-round2-findings.md)) becomes the next version of Bench. Each answer gives a recommendation and the options passed over, weighed against [the principles](2026-12-03-bench-language-principles.md). The evidence is two research passes this session. The first is LoadHigh's own record (`../loadhigh/project/`, cited by path). The second is designers' published reflections and prior art, with URLs in [Sources](#sources). Quotes marked "secondary" come from coverage, not from the designer's own page.*

## The short version

Bench can stay small because it is not a general-purpose language. It computes values from values, and a host steps it. Most of the hard machinery other languages carry, such as actors, `Sendable`, lifetimes, a garbage collector and async, exists to manage references and threads. Bench has neither. Four decisions carry the rest:

1. **Values only.** There are no reference types, and identity is an id you store. This settles shared state, memory and aliasing together.
2. **`inout` is a parameter mode, never a type.** It cannot be stored, captured or returned, and exclusivity is checked fully at compile time.
3. **No concurrency in the language.** The kit's run is already the scheduler. Parallelism, when it comes, is a data-parallel `map` that is deterministic by construction.
4. **One front end, one typed core, the interpreter as the spec.** This is LoadHigh's hardest-won lesson, applied from the start.

**Five calls, all ruled 2026-12-04** (end of this document): values only; optionals opened by narrowing in place; the GPU agrees within a stated tolerance; user generics designed now and shipped at the first port that needs one; and the timeline follows the clock source.

## 1. Language designers' regrets: which traps do we avoid?

Yes, and the search is done. These are the regrets that apply to a small language written by agents, ranked by how likely each is to bite:

| Trap | Who paid for it | Bench's answer |
|---|---|---|
| **Host math leaks into results.** `Math.sin` is "implementation-approximated" in ECMAScript, and Clang 14 turned on FMA contraction by default | stdlib-js, Clang release notes | Bench ships its own `sin`, `exp`, `pow` and the rest, compiled to every backend. The C backend pins `-ffp-contract=off` and forbids fast-math (§10) |
| **A bit-exact GPU promise that cannot hold.** WGSL has no f64 and no recursion, and may flush subnormals | gpuweb #2805, the WGSL spec | Decide the GPU's guarantee now (§10, a call for Ben) |
| **Inference across expressions, with overloading and literals that can take several types** | Lattner: the bidirectional checker gave "really bad" compile times and "awful" errors. Swift's 2025 type-checker roadmap names these causes | Inference stays inside a statement and runs one way. No overloading, and no implicit int-to-float or T-to-optional conversion. C3 already allows `T` where `T?` is expected: keep that one conversion, and only at a boundary with a written type |
| **Features piling up** | Lattner: Swift's features "got accreted over time" and "never sat together great". The forum thread "10 years on" says "to add a feature you must remove a feature" | A published "not planned" list (Gleam's practice), and a feature exists only when a real port needs it (§5) |
| **Built-in generic containers users can't imitate** | Pike: "arguably a mistake" | Sketch user generics before the list and map API freezes (§9) |
| **Hidden copies under value semantics** | Roc users asked for the editor to show where clones happen | The IDE marks a copy that costs (§3) |
| **Retrofitting concurrency or safety** | Swift 6's `Sendable` migration. C# could add nullable references only as warnings | Settle both now, while no code depends on them |
| **First-class references** | Graydon Hoare (secondary) would probably have backed out Rust's first-class `&` | `inout` only (§2) |
| **Async colors functions** | withoutboats on Rust. Zig dropped async/await keywords (2025) and passes an `Io` parameter instead | No async: the host owns I/O (§4) |
| **Escape hatches that stay** | Elm 0.19 removed native code, citing "if it compiles, it works" and portability to wasm | Already ruled (no lasting JavaScript escape hatch). Elm's ports and custom elements are the shape of the sanctioned boundary |
| **Breaking changes with no path** | Python 3, as Guido described it (secondary). Rust editions and Go's GODEBUG are the fixes | An edition on every file from day one. LoadHigh also required `game { edition: 1 }` from the start |
| **Null** | Hoare, the "billion-dollar mistake". Eich on `==` and `typeof null` (secondary) | One kind of absence, and `==` across types is refused. Already in C3 |

LoadHigh adds two regrets of its own (topics 5 and 10 below): **a checker whose rules are applied place by place**, and **checks promised but never built**.

## 2. Shared mutable state

**Recommendation: shared mutable state does not exist, because nothing can be shared.** Every value has one owner. A change goes through one name, the variable or the `inout` parameter that holds it.

- **`inout` is a parameter mode, marked at both ends** (`fn step(e: inout Env)`, called `step(&e)`). It cannot be stored in a record, captured by a lambda or returned. It ends with the call. LoadHigh ruled exactly this (`design/01-language.md`, "Mutation through parameters"; rulings, ruling 7) and turned down Rust's `&mut T` "because it reads as a storable reference". Hylo, formerly Val, is the closest prior art: "access to a mutable value through exactly one binding at any given time".
- **Exclusivity is static and complete**, after Swift's SE-0176. Swift needs run-time checks only because of classes and escaping closures, and Bench has neither. So these are refused, each with a fix:
  - `f(&a, &a)`;
  - `f(&a.x, a)` (a change and a read of overlapping places);
  - `f(&xs[i], &xs[j])` (the indices cannot be proven different; the fix is `xs.swapAt(i, j)`, or a copy).

  Two different fields of one local are allowed: `f(&a.x, &a.y)`.
- **Why no actors, `Sendable` or lifetimes:** each one manages a reference that more than one holder can reach. With no references, lifetimes have nothing to track. With no threads in the language (§4), `Sendable` has nothing to guard.
- **Where the state lives:** the host holds each part's state and calls `step(&state, <inputs>)`. That is how parts already step in kit/run. Bench gets an `inout` parameter instead of a runtime callback over a JavaScript object.

**LoadHigh's warning** (`design/03-types.md`, Parameters; rulings, question 620): passing by address is sound only while every alias that could show it is refused. Its exclusivity rules took a long series of reviews. Bench's rules are simpler, with no globals and no waits, but they must be listed in one place and tested at every position (§5).

Passed over: Swift's run-time exclusivity checks (not needed); Rust borrows (references); "`e = f(e)` is done in place" as the only answer (cost invisible; a backend may still do it as an optimization).

## 3. Reference types and value types

**Recommendation: value types only, with one rule to learn: assignment copies; to share, store an id.**

- Records, lists, maps, strings and tuples are values. `let b = a; b.x = 1` leaves `a` alone. C3 already says so, and round 1 showed that the alternative (draft A's freeze rule) was the costliest thing in any draft.
- **Identity is data:** an id (an `int`, or a declared id type, see §9) that indexes a list or map the state owns. That is how games and simulations already hold entities. It serializes, compares and hashes for free, and a dangling id is a missing map entry (`none`), never a crash.
- **Copies are cheap until one is changed.** The runtime shares storage and copies on the first write (copy-on-write, as Swift's arrays do). So `let b = a` costs nothing, and only changing a shared value costs a copy.
- **Costs you can see** (principle 9): the one surprising cost is changing a large list while another name still holds it. The IDE marks that line, as Roc's users asked of Roc. A tool shows the copy; no syntax is added for it.

Why this is easy to understand: a JavaScript programmer has exactly one surprise, that a record doesn't alias, and C3's own look (`record`, `.with`, `var`) is chosen not to promise JavaScript's aliasing (round 2, section 3). There is no second kind of type to choose between, so nobody has to ask "class or struct?"

Passed over: Swift's two kinds (struct and class); everything a reference; a single `Ref` or handle type for "just this one case". That last one would make cycles possible, and the memory answer below depends on there being none.

## 4. Concurrency

**Recommendation: none in the language. We can say with confidence that workbench authors don't need it, because the kit already is the "mini kernel".**

- **Scheduling:** kit/run already steps parts at instants, in wire order, on one exact clock. A Bench function is called by that scheduler and returns. It never waits.
- **Preemption:** the CPU tier already counts steps, call depth and list cells in the reference interpreter and in emitted JavaScript alike (the glossary, "Budget"). The same counters can slice a long computation into frames, or move it into a Worker, without the language knowing.
- **I/O:** the host owns it. A file arrives as an input, and a result leaves through a port. This is Roc's platform model and Elm's architecture. Zig settled on the same thing (an `Io` parameter passed in, no async keywords).
- **Parallelism:** C3's lambdas cannot assign the variables they capture, so a `map` over a list is already free of data races. A backend may run it on threads or the GPU and get the same answer. A reduction must stay in order, because float addition does not associate. Nothing needs adding to the language. This is structured, data-parallel and deterministic.
- **Wasm threads** already exist, but they need cross-origin isolation (COOP and COEP headers on every frame up the chain). We should assume a Claude artifact doesn't have it. JSPI is shipping unevenly. So nothing in the language should depend on either.

What would reopen this: a package that must give results partway through one long computation. The kit's `progressive` clock, from the architecture synthesis, is the answer to that, not coroutines. LoadHigh's `wait` statement halved sequence code for games, but in a step model a sequence is a state machine held in the state (a union of phases), and round 2's legs wrote such loops without trouble.

Passed over: async/await (it colors functions, and Swift and Rust both regret the migration); Go-style goroutines (shared memory); actors (references in disguise).

## 5. How to keep the work from ballooning

LoadHigh's checker grew to 63,097 of 94,687 lines in its crates (`2026-11-09-edition-1-plan.md`). The cause is on record (`2026-11-12-desugaring-and-typed-ir.md`): 49 positions were judged by about 8 separate paths, `D-LITERAL-RANGE` was emitted from 17 places, the interpreter re-derived types in 27 places, and there were 45 sugar forms. Seven reviews in a row each found a rule that some position never applied. Ben, 2026-11-12: "we're not converging on a finished checker." What fixed it, and what Bench does from the first line:

1. **Desugar to a small core before checking.** `a.f(b)` becomes `f(a, b)`, and `x += e` becomes `x = x + e`. LoadHigh's caution: a form is not pure sugar until its diagnostics agree.
2. **One typing entry point:** "a value meets an expected type". Every position calls it, so a rule can't be missed in one position.
3. **The checker emits the typed core IR, and every executor runs that IR.** The interpreter decides no types. This is the kit's existing shape (`kit/ir`, `kit/interp`, `kit/emit`, `kit/lir`). **Bench is a new front end on the kit, not a new project.** What's new is the parser, the checker and the desugaring.
4. **The reference interpreter is the spec.** Any other backend is correct when it agrees with it (Wasm 3.0's SpecTec; LoadHigh's "a divergence is a bug").
5. **A random-program generator early.** Csmith found more than 325 compiler bugs, and it depended on programs with no undefined behavior. Bench has none by design, so generating programs and comparing the interpreter with JavaScript, C and wasm is unusually cheap.

**Where to draw the line:**

- **A feature exists when a real port needs it**: a bench-port task, a rung or one of Ben's sketches. A test snippet doesn't count (LoadHigh's backend refusal survey ranked by real programs). A guess several legs make independently is a candidate (principle 2). A guess one leg makes is friction to record, not a feature.
- **The checker refuses what is common or cheap to prove.** A rare case is a named trap that every backend stops at alike. That is principle 3's line, and it reverses LoadHigh's interpreter-only debug checks, which diverged from the ROM.
- **A "not planned" list**, published beside the spec, so agents and people stop proposing the same things.
- **A size budget:** the core reference stays readable in one sitting (C3 is 117 lines). A feature that would push it past about twice that has to retire another.
- **Probe promise lists.** LoadHigh's checker-gap audit found that 13 of about 50 promised checks had been built. A refusal the spec lists is a test before it is a line in the spec.

## 6. Memory

**Recommendation: no explicit allocation, no tracing garbage collector. Reference counting with copy-on-write is complete, because values can't form cycles.**

- With no references, and lambdas that can't assign what they capture, no value can contain itself. Lean ("Counting Immutable Beans") and Koka's Perceus rely on the same fact. So reference counting frees everything, with no cycle collector and no pauses, and it is deterministic. That matters for principle 8.
- **By backend:**
  - JavaScript uses its own garbage collector plus copy-on-write flags.
  - C and wasm use reference counting with copy-on-write. Lobster's compile-time elision (about 95% of count operations removed) and Perceus's reuse are later optimizations, not starting requirements.
  - The `bench` tier and the GPU have no heap at all. They already don't (the CPU tier's `heap` Need).
- **What allocates, visibly:** a list or string that grows (`push`, `+`, building a string) and changing a shared value (§3). The CPU tier's cell budget already counts list cells.
- **The invariant to write into the spec: values are acyclic.** Any future feature that breaks it (a `Ref` type, a mutable capture, lazy values) needs a cycle collector, and must be argued against that cost.

Passed over: manual `alloc`/`free` (unsafe, and nothing gains from it); a tracing collector (nondeterministic pauses, and none on the GPU); arenas per step (a possible C optimization, invisible to the author).

## 7. The standard library

**Recommendation: in the language, only what must give the same bits everywhere and what agents expect from plain JavaScript. Everything else is a module written in Bench.**

| Where | What |
|---|---|
| **Built in** (it must be bit-exact on every backend) | arithmetic; **Bench's own math functions**, never `Math.*` or libm; rounding that names its rule; number formatting (shortest round-trip) and parsing; strings with their unit named; lists, maps, **sets**; a stable `sorted`; **a seeded random generator as a value** (LoadHigh specified its xorshift from day one) |
| **Modules in Bench** (`use "std/<name>"`) | text encoding (UTF-8 to bytes), JSON when a port needs it, statistics helpers, small geometry helpers. Written in Bench, so the oracle tests one source (LoadHigh's kernels: "the interpreter models them for free") |
| **From the host** (passed in, never called) | the clock, files, input, randomness seeds, locale |

How to grow it: from names several agents reach for (`2026-11-09-invented-names-triage.md`: of 6 invented names, 4 were real gaps and none were misspellings). The "Coming from JavaScript" table maps each JavaScript habit to its Bench name. A standard name must not take a word users want: LoadHigh named one `rotated` because a program already used `rotate`. Round 2's legs renamed a parameter `tan` four times, so **a local may shadow a library name.** That is a ruling to make in the C3 revision.

## 8. Built-in types

**Recommendation:**

- **Add `Set<T>`.** Agents expect it, and today they use a map to bool.
- **Add `Bytes`**: a packed list of 8-bit values, for files, encodings and hashes.
- **Add `u32` with wrapping operators.** Hashes and random generators need 32-bit wraparound, and `int`'s trap on overflow makes them awkward. Leave out `i64` until a port needs it: JavaScript has no cheap 64-bit integer.
- **Add small fixed vectors (`vec2`, `vec3`, `vec4`, of `f32` or `f64`) and `mat3`/`mat4`, with operators.** There is no operator overloading (§9), and the GPU has these natively. They serve far more than the founding examples: layout, plots, audio panning, physics, color. If no port needs the matrices, leave them out.
- **No `Date`.** Time is a number the host passes in, or the workbench's own exact `T`. Calendars and time zones are host and locale business, and a later module if anyone needs them. Roc and Gleam keep time out of their core too.
- **No general `Matrix`.** A module over lists of floats, when a port needs it.

## 9. Extension

**C3 already has the core of it.** `a.f(b)` means `f(a, b)` for any function, so any file can add "methods" to any type, its own or a library's, by writing a function. What stops it going wrong:

- **No overloading.** Two functions visible at one call site that both match are an error, and the fix names the module (`geom.length(v)`). D silently prefers a member, and Nim resolves collisions by overloading. Both turned into lookup puzzles.
- **The lookup rule is one sentence in the spec**, because Roc's static-dispatch discussion shows agents will otherwise guess where `.f` looks: *a call on a value finds the functions named `f` in scope, by `use` or in this file, whose first parameter takes the value's type.*
- **User generics: design now, ship when a port needs them.** Go's lesson (built-in generics that users can't write) and LoadHigh's (a general sort "needs an array generic over its size or a function value", `2026-11-22-kernel-audit-unbuilt.md`) both point the same way. Recommended first step: generic functions with no constraints (`fn firstWhere<T>(xs: [T], test: (T) -> bool) -> T?`), each copy made per type, and no solver. Constraints, if needed later, are structural, as Go's interfaces are, so there is no coherence rule and no orphan rule.
- **Protocols or conformances: not until a port needs one.** If they come, a conformance lives with the type or with the protocol, Rust's orphan rule, so Swift's retroactive-conformance warning can't arise.

How a package extends a workbench, its Dialect and vocabulary, is the Definition API's business, not Bench's. Bench's part is that a package's functions extend types through `use`.

## 10. What else

Things a new language must decide early that the ten questions don't cover:

1. **Cross-backend floats.** Three steps:
   - Ship Bench's own math functions (an fdlibm port, or a correctly rounded set such as CORE-MATH).
   - In C, `-ffp-contract=off`, no fast-math and `FLT_EVAL_METHOD == 0`.
   - In wasm, make a NaN's bits impossible to observe, or canonical. `f32` in JavaScript needs `Math.fround` after every operation.
2. **The GPU's guarantee (Ben's call).** No f64, no recursion and no traps on the GPU; floats are approximate and subnormals may flush. Principle 8 can't promise the same bits there. Proposed wording: *every CPU backend gives the same bits; the GPU agrees within a tolerance the kit states, or the program is refused for the GPU.* The kit already compares GLSL within a tolerance, so this only says what is already done.
3. **The cost of trapping on overflow in JavaScript.** Every `int` operation needs a check. Measure it on the synth before ruling: if it's too slow, an `int` the checker proves in range skips the check.
4. **Errors.** **Ruled 2026-12-04, after round 3:** `fails` (a message) or `fails <E>` (a type the caller can branch on), `fail(<e>)`, and `try` where the enclosing function fails with the same type; no hierarchy, no `do`/`catch` ([round 3's findings](2026-12-04-bench-language-trial-round3-findings.md), Recommendation). Earlier: (Ben, 2026-12-04, on Swift's typed throws: "that language is dealing with a lot more. If we can keep the surface smaller, it's better." So if round 3's legs show propagation pain, the smallest form wins: a failure that carries only a message, marked `try` at each call, with unions kept for outcomes a caller must tell apart; no typed throws, no `do`/`catch`.) There are no exceptions. Failure is an optional or a union. Decide once that no `try` sugar comes until ports demand it; Go spent seven years on error syntax and stopped.
5. **Order of evaluation**, left to right, written down. LoadHigh's "when shown versus when stored" template rule caused oracle divergences. Bench builds strings eagerly, so say so.
6. **Editions**: a version line in every `.bench` file from the first release, and a fixer (`ldh fix`'s descendant) that migrates.
7. **Equality and hashing**: records, lists and tuples work as map and set keys by content, which needs the values-are-acyclic invariant (§6).
8. **Serialization:** values serialize trivially. State snapshots, state hashes and file save need no new feature.
9. **Help:** progressive disclosure (`ldh help`'s model, a bare primer of at most 40 lines), recipes that go from goal to code, and traps written as symptom and fix. LoadHigh's DX reports found that agents fail on missing help, silent drops, reserved words (`on`, `row`, `line`, `start`) and messages that name the wrong cause, far more than on the language itself.
10. **A formatter**, so there is one way to lay code out (principle 11).

## 11. Lowering to other targets (added in discussion, same day)

**The runtime is compiled away, not ported.** A composition is fixed at export, since structural edits already start a new run, so every scheduling decision can be made at build time:

- **Wire order** becomes straight-line calls: `step_<a>(&<a>, …); step_<b>(&<b>, <a>.out)`. Snapshots cost nothing, because a producer steps first. Only a `delay` wire keeps a copy of the previous state.
- **Exact rational time** becomes integer counters.
- **Event queues get fixed capacities.** The clocks draft already ruled that a queue's length depends only on rates and per-step maximums.
- **Params fixed at export become constants**, which partial evaluation then folds.
- **Budgets, history, replay and the timeline stay in the IDE.** Determinism is what lets an export be checked against the interpreter, step by step.

**Each kind of target is a platform**, Roc's word. It is written once per target, never per workbench. It supplies:

- the clock;
- inputs: Controls mapped to a joypad, MIDI, automation, keys or arguments;
- outputs: ports mapped to a screen, an audio buffer or stdout;
- a display model.

A workbench's export is refused when it needs something its platform lacks, naming what's missing. The UI (views, panels, Grips) either stays in a webview, the sanctioned UI exception, or has no form on that target. Computation never stays in JavaScript.

| Target | Route | Notes |
|---|---|---|
| **Game Boy** | **emit LoadHigh** (Ben, 2026-12-04: "I like the idea of emitting LoadHigh for GB") | reuses `ldh`'s SM83 backend, its oracle and `ldh measure`. Takes the `bench` tier with 8- and 16-bit integers, no floats and lists with capacities. Fixed point is the Dialect's type, not Bench's. The picture comes from the Dialect's display model, which is why renderers must be Bench |
| **Audio plugin** (CLAP, VST3, AU) | C export plus a plugin platform | `process(buffer)` steps the audio part per sample or per block. Kit params map to plugin parameters, and automation arrives as stamped inputs, as the input log already models. **The `bench` tier is the real-time-safe subset** (no heap, bounded loops). A trap can't stop the host, so the platform outputs silence and reports. The editor is the kit's UI in the plugin's webview |
| **macOS app** | first, the page in a `WKWebView` (wasm or JavaScript inside); later, C export called from a Swift host | Swift imports C headers directly. A native UI means lowering the kit's UI language to SwiftUI, a large step to take only when a workbench needs it |
| **Terminal tool** | C export (or wasm under a runtime) | a command-line tool is the clock-`none` case: arguments and stdin are inputs, stdout is an output port, one run per call. An interactive TUI is a frame clock with a text-grid display model a Dialect declares |

**An Xcode project from the page** (discussed with Ben, same day). The C export can be wrapped in a folder a person opens in Xcode and runs:

- a C target with each exported part's generated `.c` and `.h`;
- a generated Swift layer over it, so app code reads `var <part> = <Part>(); <part>.step(&<input>)`;
- an app target from the platform's template: a minimal SwiftUI window, or an audio unit or CLAP host for a synth.

The Swift layer is thin because Bench's model is Swift's model:

| Bench | Swift |
|---|---|
| records | structs, value types on both sides |
| unions | `enum`s with associated values |
| optionals | optionals |
| `inout` | `inout` |
| `int`'s overflow trap | Swift's default |
| `+%` | `&+` |

**Packaging.**

- A `Package.swift` opens directly in Xcode, which is enough for a library or a command-line tool.
- An app needs a project for its bundle, Info.plist and entitlements. That comes from a fixed template, or XcodeGen on the user's machine.
- "Sign to Run Locally" needs no developer account.

**Delivery.** Artifact downloads allow `.zip`, so the page can offer "Download Xcode project" through the store-only zip writer of leaf `UiS8P9`. The CLI writes the same folder.

**Templated downloads: start with one or two** (Ben: "Eventually we will want other templated download types, but we can start with 1-2").

1. **An Xcode SwiftUI app.** It is what Ben asked about, and it exercises the Swift layer.
2. **A CLAP plugin of the FM synth**, opened in Xcode too. It is the clearest case where a native export beats the page: the audio clock, params and the real-time-safe `bench` tier.

Passed over: a terminal tool first. It is the cheapest to build, but it shows least, and it can ride along once the C export exists. Each later template (VST3 or AU, a Linux CLI, a Windows project) is one more platform, never a change to Bench.

**Passed over: emitting Swift instead of C.** It would read better, but C stays the one portable core. The same C serves plugins, terminal tools, Linux and Windows, and it is what is compiled with `-ffp-contract=off` for bit-exact floats. Waits on the C export.

**What Bench must settle for these:**

- **Sized integers** (`u8`, `u16`, `i16`) beside `int`. A 32-bit operation the SM83 platform can't narrow is refused (principle 9).
- **A spelling for a list's capacity.**
- **A clock whose rate the host gives:** an audio rate of 44.1, 48 or 96 kHz, not a literal.
- **Trap policy per platform:** stop, halt screen, or silence.
- **No composition changes at run time**, written down as a rule.
- **One generated C interface** per exported part: a state struct, `init` and `step`, and a header.

## Calls for Ben

> **Ruled 2026-12-04 (Ben, on calls 1 to 4: "Those all sound reasonable!").** Calls 1, 3 and 4 as recommended. Call 2 had no recommendation; it is read as **narrowing in place (C3)**, since the principles rank easy to guess (2) above one way to say each thing (11), and LoadHigh's third reason, fields changed during a `wait`, does not apply. `if let` and `guard let` are then refusals whose fix shows the narrowing form. **Confirmed (Ben, 2026-12-04):** "I personally prefer the guard form, because I come from Swift, but if != none is easier to guess, I think we should not fight City Hall."

| # | Question | Recommended | Passed over | When the other would be right |
|---|---|---|---|---|
| 1 | Reference types? | **Values only**; identity is an id | a `Ref`/handle type; Swift's class and struct pair | a port that needs shared, changing structure an id can't express. None of the corpus does |
| 2 | How an optional is opened | **Undecided: the evidence is split.** Round 2: C3's narrowing in place drew fewer guesses than C1's `if let` (7 and 12 against 17 and 14). LoadHigh: Ben withdrew narrowing by comparison, "I never liked that `b != none` was enough to unwrap" (rulings, seventy-sixth round), for one idiom and less checker work. LoadHigh's third reason, fields changed behind a `wait`, doesn't apply to Bench | `if let` and `guard let` only (Ben's LoadHigh ruling); narrowing in place only (C3) | narrowing in place if guessability outranks one idiom (principle 2 over 11, which is the ranked order); `if let` if the LoadHigh dislike still stands |
| 3 | The GPU's guarantee | **Same bits on CPU backends; the GPU agrees within a stated tolerance, or is refused** | f32 everywhere for exactness; no floats on the GPU | if bit-exact GPU output were a product requirement |
| 4 | User generics | **Design now; ship unconstrained generic functions when the first port needs one** | never (LoadHigh, Gleam's traits); now, with constraints | never, if a year of ports never asks |
| 5 | The timeline (from this session's discussion) | **Ruled (Ben, 2026-12-04: "Yes, B seems right"). The timeline follows the clock source**: a workbench with clock `none` has no scrubber, and inside a timeline everything rewinds, text included | every workbench has a timeline (today); history as a recorder you add | a recorder, if a time-driven workbench says it doesn't want rewind |

## Sources

LoadHigh, under `../loadhigh/project/`: `design/01-language.md`, `design/03-types.md`, `design/05-runtime-kernels.md`, `design/12-core-language.md`, `2026-11-07-rulings-design-review.md` (rounds 7, 76, 97; questions 620, 710), `2026-11-12-desugaring-and-typed-ir.md`, `2026-11-12-shadow-differences.md`, `2026-11-10-checker-gap-audit.md`, `2026-11-19-backend-refusal-survey.md`, `2026-11-20-diagnostics-audit.md`, `2026-11-09-invented-names-triage.md`, `2026-11-22-kernel-audit-unbuilt.md`, `2026-11-27-returned-record-copies.md`, `2026-11-11-mixed-arithmetic-survey.md`.

Designers and prior art:

- Lattner on Swift's checker: https://www.youtube.com/watch?v=9ag0fPMmYPQ&t=373s (transcript: https://danielchasehooper.com/posts/why-swift-is-slow/)
- Swift type-checker roadmap: https://forums.swift.org/t/roadmap-for-improving-the-type-checker/82952
- Lattner interview, 2025: https://pldb.io/blog/chrisLattner.txt
- Swift "10 years on": https://forums.swift.org/t/10-years-on-what-would-you-change-about-swift/71716
- SE-0364 (retroactive conformances): https://github.com/apple/swift-evolution/blob/main/proposals/0364-retroactive-conformance-warning.md
- Approachable concurrency vision: https://github.com/hborla/swift-evolution/blob/approachable-concurrency-vision/visions/approachable-concurrency.md
- SE-0176 (exclusivity): https://github.com/apple/swift-evolution/blob/master/proposals/0176-enforce-exclusive-access-to-memory.md
- Hoare, "The Rust I Wanted Had No Future" (secondary): https://mjtsai.com/blog/2023/06/08/the-rust-i-wanted-had-no-future
- withoutboats, why async Rust: https://without.boats/blog/why-async-rust/
- Rust editions RFC: https://rust-lang.github.io/rfcs/2052-epochs.html
- Zig async I/O: https://andrewkelley.me/post/zig-new-async-io-text-version.html
- Pike, what Go got right and wrong: https://commandcenter.blogspot.com/2024/01/what-we-got-right-what-we-got-wrong.html
- Go compatibility: https://go.dev/blog/compat
- Go error syntax: https://go.dev/blog/error-syntax
- Elm native code: https://discourse.elm-lang.org/t/native-code-in-0-19/826
- Gleam FAQ: https://gleam.run/frequently-asked-questions/
- Hylo: https://docs.hylo-lang.org/language-tour/bindings and the MVS paper: https://daveabrahams.com/wp-content/uploads/2022/02/implementation_strategies_for_mutable_value_semantics-preprint.pdf
- Perceus: https://www.microsoft.com/en-us/research/publication/perceus-garbage-free-reference-counting-with-reuse/
- Lean RC: https://arxiv.org/pdf/1908.05647
- Lobster memory: https://aardappel.github.io/lobster/memory_management.html
- Roc platforms: https://www.roc-lang.org/platforms
- Cross-origin isolation: https://web.dev/articles/coop-coep
- JSPI status: https://web-platform-dx.github.io/web-features-explorer/features/wasm-jspi
- JavaScript math differences: https://dev.to/stdlib/whose-maths-is-it-knc
- Clang 14 FP contraction: https://releases.llvm.org/14.0.0/tools/clang/docs/ReleaseNotes.html
- WGSL f64: https://github.com/gpuweb/gpuweb/issues/2805
- Wasm nondeterminism: https://webassembly.org/docs/nondeterminism/
- SpecTec: https://webassembly.org/news/2025-03-27-spectec/
- Csmith: https://www-old.cs.utah.edu/~regehr/papers/pldi11-preprint.pdf
- D UFCS: https://tour.dlang.org/tour/en/gems/uniform-function-call-syntax-ufcs
- Roc static dispatch: https://roc-lang.github.io/zulip-export/stream/304641-ideas/topic/static.20dispatch.20-.20proposal.html

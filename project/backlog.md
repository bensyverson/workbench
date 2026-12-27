# Backlog

Work decided against, parked rather than dropped in silence. Nothing here is scheduled or blocking — active work lives in `job`. Read it before proposing something that sounds novel; it may already have been weighed and parked.

- **One dated H2 per item:** what it is, why it's parked, and *what would un-park it*.
- **Delete an item when it lands, or when it stops being plausible.** A long list is one nobody reads.
- **Something parked that turns out to be needed becomes a task in `job`** — move it, don't work it from here.

Format: one dated H2 per entry, a headline, then what it is, why it's parked, and the trigger that would revive it.

---

## 2026-11-29: Declared invariants, then proofs about a Program

> **2026-12-22:** step 1 is active work in `job` (`Ehivxg`), with the fuzzer that tries it. Steps 2 to 4 stay parked.

**What:** four steps, each parked separately. (1) A Dialect declares invariants of its state (for a car, that it is on the track), checked in the run and by the generated fuzzer, with a failing state and input reported as a replayable test. (2) An interval pass over the typed IR, written in the kit, that proves simple bounds: the invariant holds after `init` and every `step` preserves it, answering proved, a counterexample, or unknown. (3) An SMT solver for what intervals cannot prove. (4) A mechanized proof (Lean or the like) of claims about every Program: a step ends, memory is bounded, a run is deterministic, a package touches only what it has a port for.

**Why parked:** Ben asked on 2026-11-29 what role formal verification could play; the integrator's answer was these four, in this order. Ben on step 1: "Sounds like a logic version of a unit test in a good way", and on the rest: "something we could cross when we need it." Not checked: how much of the IR's arithmetic falls in a fragment a tool decides (general `f64` math does not). Step 4 proves a kit that still changes weekly.

**What would un-park it:** step 1, the next time a package's tests are designed, or a workbench whose author wants "this can never happen" said once (it is small); step 2, a workbench where a proved bound would be used (a Grip's range, a queue that cannot overflow, a safety claim); step 3, a real invariant that step 2 answers unknown for; step 4, the core holding still, or a consumer who needs the guarantee.

## 2026-11-29: A view reads its package's files

**What:** a view is handed its package's declared data files (a sprite sheet, a photograph, a font file), as URLs or bytes. Draw's `images` was the only way a package's PNG reached the screen, and it is deleted with Draw ([the deletion plan](2026-11-29-view-is-the-web-deletion-plan.md), decision 2). A view's module is loaded from a blob URL and its snapshot holds no files, so until this is built no package shows a picture file.

**Why parked:** Ben, 2026-11-29: hold it and build it later; it will be needed, and it may be done early if there is a reason. No living package declares an image file, and a seam designed with no client is shaped by a guess. It is a contract agents use, so it needs a short draft and a blind dogfood with a leg that is not a game.

**What would un-park it:** Page Layout, Grotesk or a sprite-drawn workbench being scheduled; or an example that reads worse without a picture file.

## 2026-11-29: A nested value written as calls (`<row>(<column>(…))`)

**What:** a call generated per named shape, giving the same record as the nested literal, with a site per node and write-back inside the call. Designed in [the stage 2 draft](2026-11-29-programs-and-handles-as-values-draft.md), question 7 and "A call for a named shape".

**Why parked:** it is a second spelling of every tree. Across two paper dogfoods, five of seven legs that nested wrote the literal; the two that wrote calls were one Haiku and one Sonnet, so the reason first given for it (a small model balances calls better) did not repeat ([the findings](2026-11-29-stage2-dogfood-findings.md)).

**What would un-park it:** a dogfood on the built shape where legs' literals fail to parse or misnest at a rate calls would fix; or the tree helpers' error at a nested node proving not enough, since a site per node is the one thing only calls give.

## 2026-11-23: a query and pass API over the IR

An agent-facing API over the IR (loops, effects, def-use, reaching stores) plus a pass manager, so an agent asks questions and writes passes rather than reading IR JSON. Manuel's advice; TraceRepl in ds-js-os is the working example. Parked because M1 needs neither. Un-park at the start of M3 (kit extraction), or sooner if an agent needs an answer the JSON form can't give. Who may write passes is open: [passes, queries and several IRs](2026-11-23-passes-queries-and-several-irs.md).

## 2026-11-23: IR stages below the core for hostless backends

A lower IR in which stores carry explicit wrap and clamp operations, for backends with no DMG-style proxy to coerce for them (C, wasm). Parked because the JS backend leaves coercion to the host. Un-park when the first hostless backend starts (M2 if GLSL needs integer stores, otherwise M5). CJI's per-stage interpreters are the model for testing each stage.

> **Corrected 2026-11-23 (M2):** the first stage landed in M2, for a different reason than this entry gave: GLSL needed it, not integer stores. `kit/lir` makes f64 narrowing, uniforms, choice indices and intrinsic spellings explicit, has its own verifier (W001–W011) and diagnostics (R001–R006), and `kit/emit/glsl` reads it ([its README](../kit/lir/README.md)). The entry stays, narrowed to what is still parked: the **integer-store stage** (explicit wrap and clamp), which no shader needs; un-park it when the first hostless integer backend starts (M5). See [the M2 findings](2026-11-23-m2-findings.md).

## 2026-11-23: a range analysis on a small lattice

Interval ranges over the IR, to prove a sized store never wraps (so a C backend can skip the coercion) and to back the loop-bound check L007. Parked until a backend or check needs it. Un-park when a hostless backend wants to drop coercions, or when L007 needs more than syntactic bounds. Prior art: CJI's `src/ranges.js`; keep the API concrete (Manuel's caution).

> **Corrected 2026-11-23 (M2):** M2 supplied the second use this entry waited for. A fields param can bound a loop but its value is unchecked there (a count param needs a `max` below 2^24 or the f32 counter stops changing), and a shader's output staying in [0, 1] is a property worth proving ([guarantees and testing](2026-11-23-guarantees-and-testing.md)). Still parked; **un-park at the start of M3**, with the query API. See [the M2 findings](2026-11-23-m2-findings.md).

## 2026-11-23: tracing lambdas with symbolic proxies

A second front end for pure, branch-free dialects: call the lambda with symbolic values and record a hash-consed expression graph, as Candela's `src/fx.js` does. It cannot branch, so it cannot replace parsing for game lambdas. Un-park when M2's shader dialect is designed.

> **Corrected 2026-11-23 (M2):** the trigger fired (the shader Dialect was designed) and the answer is to stay parked. M2 used the parser as its one front end, and the fields programs are not branch-free: `grep -c -E '\bif \('` finds 5 in `programs/uv-remaps.js`, 4 in `programs/domain-warp.js` and 1 plus 3 `for` loops in `library.js`, so a tracer that cannot branch could not have taken them as written. Un-park only for a pure, branch-free Dialect that wants an expression graph. See [the M2 findings](2026-11-23-m2-findings.md).

## 2026-11-23: a dream-code checker for phase 1 of the workflow

This checks example programs (the "dream code" a model writes before any dialect exists) against themselves. It checks the subset, harvests the grammar through a recording proxy, builds a provisional environment from the examples' own declarations, and lowers in an "open world" mode that turns unknown intrinsics into a wishlist with joined signatures. Ben wants it ("a fascinating addition"). Design: [a dream-code checker](2026-11-23-dream-code-checker.md). It is parked only because it belongs to the kit's workflow, not to M1 or M2. Un-park when M3 is planned, alongside H4.

## 2026-11-24: a program record in the kit core

A uniform node list (id, kind, declared data, span, phase, owned Kernels) that Dialects fill in, with edges derived from Kernel effects plus edges implied by slot types (a slot taking a table and returning a table). The proposal's §5.2 "Declarations" promised it. Parked because it falls out of a generated Grammar builder, which sees every call; designing it ahead of that builder would shape it around three hand-written versions. The counter-argument: a record with opaque `data` is an index, and a `nodes()`/`edges()`/`resolve()` protocol each Dialect implements may be as good and cheaper; the evidence to settle it is two consumers (who reads or writes P, what is downstream of a param; resolve an address to a span) written over all three Dialects. Un-park when the minimal Grammar's generated builder exists and a consumer (the lab API's addresses, a graph view, the query API) needs a uniform node list. Not a generic DAG: DMG's graph is cyclic and a field's is a star. See the M3 plan's revision blocks and job leaves RJtpuF and UWVq0O.

## 2026-11-24: a pass manager and H11

A way for a Dialect to add a pass above the core, gated by the verifier and the differential check. Parked because nothing consumes an optimization yet (the JS backend is DMG's only backend). Un-park when the Kernel queries have a real client and a backend wants a transformation; H11 is "not tested" in M3 until then. This extends the 2026-11-23 query and pass API entry, whose un-park trigger ("start of M3") fired and was answered: queries only, and only with a client (rewrite `kit/emit/glsl/capabilities.js` on them, or the data Dialect's "which params does this lambda read"). Job xMYcAM.

> **2026-11-25 ([the M3 findings](2026-11-25-m3-findings.md)):** half the trigger fired. The queries have a client, since the GLSL capability check reads `kit/query` (`cbe32a0`). No backend wants a transformation yet, so this stays parked.

## 2026-11-24: re-declaring DMG through the Definition API

The kit has no DMG Grammar: `kit/dialects/dmg` is only the Environment, derived from declarations extracted from the original builder; the builder (about 145 lines) and `compile()` (about 230) live in the original HTML, and the delivery decisions forbid copying them. Re-declaring DMG means writing a DMG builder from scratch (9 injected globals, `art` templates, the nested `board(b => ...)`, `timer`'s optional middle argument, aliases, fragment merge order, `bake`). It is M3's largest possible leaf and the place an API would bloat. Parked until the minimal Grammar is proved on fields and the data Dialect. The M1 survey (126/111/7/4/4), goldens and differential run read lambdas from the original builder, so they are regression checks, not H4 evidence; pointing them at a generated builder's record would make them evidence. Job Ieojrm.

## 2026-11-24: a kit boundary, a generic differential harness, and a packaged distribution

Move the Dialects out of `kit/`, define what `kit/` exports, package START.md, API.md and `hello` with the kit as a distribution, and generalize `kit/harness` (which runs only fields Programs) to compare any Dialect's Kernels across targets. Needed for a clean H5 reading ("it had to read kit source" is measurable only against a package) and as H11's differential gate. Parked until the docs exist and the pilot gives a reason; the pilot uses the interpreter alone. Job dLBHp7.

> **Extended 2026-12-04 (Bench as its own repo):** Bench, the language, will want its own repo: it serves exports with no workbench (terminal tools, plugins, Xcode projects), as LoadHigh is its own. Its toolchain is mostly `kit/ir`, `kit/interp`, `kit/emit` and `kit/lir`, which the Dialects also lower into, so the split moves those too and the kit then vendors Bench. Not now, while Bench is a draft with no parser and changing fastest. Meanwhile, give Bench its own folder, and add a test that refuses any import from workbench-only modules (`page`, `run`, `define`, `view`), so the split is a move. **Un-park the split when** a second consumer exists (a C export used outside Workbench, or a Bench CLI), Bench's first edition freezes, or its tests strain the 30-second suite budget.

## 2026-11-24: SQL as an emit target

Emit a SELECT from a data-Dialect table pipeline, golden-tested, with no engine and no dependency: the proposal's §6 "target plugin" meaning of SQL, and a second backend for the data domain. SQL is not an input language (Ben, 2026-11-24). Parked as optional; un-park when the data Dialect's operators are in place and a second backend is wanted. Job dOwNtu.

> **Corrected 2026-11-24 (M3 plan):** the dream-code checker entry above says to un-park "when M3 is planned, alongside H4". The M3 plan takes the cheap half: the fresh-agent trial's checker script (job lMNmIB) loads a candidate Dialect and prints each violation with a code and a fix, and is `check` v0. The harvest and open-world lowering half stays parked until the generated builder can be run in an open mode.

## 2026-11-24: the GLSL target's kernel shape is hard-coded, not declared

`emitGlsl` (kit/emit/glsl/index.js) requires a kernel taking one `vec2` plus uniforms, computes `uv` from `gl_FragCoord`, and writes `vec4(color, 1.0)`. The slot's *name* (`pixel`) is the fields Dialect's, but "a fragment shader is a function from a position to a color" lives in the backend rather than in the Dialect's `targets.glsl` declaration. Parked because there is one shader Dialect and Ben's ruling is not to build for what does not exist yet. **Un-park when** a second shader Dialect or slot needs another mapping (textures, a vertex stage, a different output), or the Definition API's target declaration is opened for another reason.

## 2026-11-24: a C compiler in the page, to check emitted C

Compile the kit's emitted C inside the artifact (Zig or clang built as wasm, or TinyCC), run it, and compare with the reference interpreter. Parked because no C backend exists yet, a full compiler is about 10 MB or more against the 16 MiB page limit, and the same check runs with a native compiler wherever there is a shell (Node, CI). Un-park when the C export target exists and its check must run in the page itself; try TinyCC first, for size. See [backend direction](2026-11-24-backend-direction.md).

## 2026-11-24: Linux in wasm (unkernel) as an opt-in sandbox

Embed [unkernel](https://github.com/pithings/unkernel) so a workbench can run foreign native tools in the page: a tiny fixed toolset (TinyCC, SDCC) to check output, or a real shell for the in-page agent. Not a backend: its user programs run on an aarch64 emulator, well behind the wasm we emit. Parked because, inside an artifact, it cannot install packages (no fetch to other hosts), takes about 14 MB of the 16 MiB limit, runs one CPU (no `SharedArrayBuffer`), and its kernel is GPL-2.0, which sits badly with the delivery decisions' business-friendly aim. Un-park when a workbench needs a foreign tool no wasm port provides, and the size limit, the fetch rule or the licensing question has moved. See [backend direction](2026-11-24-backend-direction.md).

## 2026-11-24: a construct's own code for a bad opening argument, before B004

A construct cannot refuse a bad opening argument with its own code: the opening is matched against its specs when the construct opens, so a value of the wrong shape is the builder's generic `B004` before any check runs, and a construct `check` sees only what matched. The data Grammar works around it by making the view's table an `opt(ref)`, so that a lambda in the name's place reaches its construct check (T007) instead of B004. Building it means an `opens` hook (or a per-spec `check`) that runs before shape matching and may replace B004 with the Dialect's code; it is not trivial because the record keys, B002 and the instance name all come from the matched opening. Parked by job NrXepo (gap 5): one workaround in one Grammar, and it works. **Un-park when** a second Grammar needs a construct-specific refusal for an opening's shape, or a dogfood trial shows B004 misleading an author at an opening.

## 2026-11-24: a child construct's own helper slots

A child construct has every method of its parent, so a `fn` or `const` slot on both `program` and `table` is D010 (trial 3's agent B wanted table-local helpers). Parked because module-scope helpers and the root's `.fn` already give one place for a helper, and per-construct scoping would add a second name lookup to the free-name rule. Un-park if a Dialect needs helpers whose names differ per construct instance, or a fresh-agent trial asks for it again ([trial 3](2026-11-24-definition-api-trial-3.md), finding 2).

## 2026-11-24: a convention whose return names a member of the construct's state

A lambda that returns a string meant to name a column (`.y(() => $.metric)`) type-checks as `str`, so a nonsense column is accepted (trial 3's agents A and B). A convention could return `ref(<state namespace>)`, an enum built from the state's names, and lowering would check each returned literal (and a param's options) against it. Parked because no shipped Dialect needs a run-time-chosen column, and it needs string enums in the core types. Un-park when a Grammar ships a run-time column choice or a chart slot ([trial 3](2026-11-24-definition-api-trial-3.md), finding 3).

## 2026-11-24: a ref that may not name its own instance

A slot `ref` that refuses the instance it sits in (a transfer from account `a` to account `a`), or `ctx.instance` in a slot check so an author can refuse it. One of three agents in the [API pilot](2026-11-24-api-pilot.md) asked (agent A, gap 4); a slot check can already find the instance as `ctx.program.<construct>.at(-1)` (API.md pitfall 6). Parked because one agent asked and a workaround exists. Un-park if the stateful fresh-agent run (`3Cd9hb`) or a later trial asks for it again.

## 2026-11-24: a default value for an optional slot

A `default` on a `once` slot, so the record carries the value when the slot is not called (the budget sheet's horizon defaults to 12). One of three agents in the [API pilot](2026-11-24-api-pilot.md) asked (agent C, gap 5); `environment` or `init` can fill a missing value today. Parked because one agent asked and the workaround is one line. Un-park if the stateful fresh-agent run (`3Cd9hb`) or a later trial asks for it again.

> **2026-11-25:** the H5 run hit it again (agent F: `tick` 1/60, `seed` 0); still parked (Ben, decision `MpZZsU`).

> **2026-11-25, the [H5 rerun](2026-11-25-h5-rerun.md):** asked again by E and F.

## 2026-11-24: may a cave's `.carve` read another part's output?

The composition checker's open question: `scripts/compose-trial/docs/cave.md` says the cave re-runs when its `.seed()` lambda reads another part's output (`game.out`), but does not say whether `.carve` may. Parked by Ben (2026-11-24) because no composition rerun is scheduled. Un-park when one is, and settle it before it runs ([composition trial](2026-11-24-composition-trial.md)).

## 2026-11-24: harden the module-scope scan, or replace it with a real parser

The review of `c189880` found that the scan in `kit/parse/blank.js` and `toplevel.js` can still be misled into vouching for a closure as a top-level helper that reads the wrong binding (B012 passes, nothing reports it): a line comment, regex or string ends only at `\n`, not `\r`, U+2028 or U+2029; and one wrong regex-or-division guess whose span holds a backtick swaps template text and code for the rest of the file (a label after a statement with no `;` or after `if (a)`, `export default /re/`, `extends /re/`, `1./2`, `++/re/.lastIndex`). `toplevel.js` is also quadratic on long whitespace inside a declaration (80k newlines: 102 s). Probes, a fuzzer and a TypeScript-parser oracle are in `local/rev-c189880-probes/` and `local/rev-c2845ca-probes/`. The options were to patch the lexer and add a bracket-balance guard plus the oracle as kept tests, or to vendor acorn and rebuild the scan on its AST. Parked by Ben (2026-11-24): every trigger is input an agent is unlikely to write, and the scan is close enough for agent-written code. **Un-park when** a misread turns up in practice (a trial, a pilot or a user's Program), and fix that case at the source; weigh acorn again if a second one does.

> **Ruled again (Ben, 2026-11-25):** still parked, after three review rounds in two days on the method-key scan (`kRYm3Y`, `wLPEcG`, `ocy5OI`) all found by adversarial reviewers, none by an agent's Program. Reviews will keep finding holes in either design, so they are not the trigger; a misread in practice is. Known gaps are listed in kit/parse/README.md.
>
> **Un-parked (Ben, 2026-11-25):** acorn is now vendored for the package import check (see [the package trial findings](2026-11-25-package-trial-findings.md)), so the scan in `blank.js` and `toplevel.js` is rebuilt on acorn's tree (leaf `VsPb2e`, done 2026-11-25: blank.js and the lexical scan are gone, `ocy5OI` is fixed, and `JYmuWM` stays open because a Runtime Lambda holding a query callback and a build-time callback holding a lambda have the same tree shape). The lambda parser (`lexer.js`, `parser.js`) stays, because it is sound and its diagnostics are tuned for agents. Watch for a reason to replace it too: a soundness bug, a feature acorn would give for free, or maintenance cost.

## 2026-11-25: narrowing the Runtime Subset per Dialect, or deriving it from the targets

A Dialect declaration that makes the shared Runtime Subset narrower (no `==`, no strings, no arrays, no `**`, reserved global names), which six blind hidden particles rejects need (r21b, r21c, r21s, r21u, r21l, r21n; [trial 4](2026-11-25-definition-api-trial-4.md)). Parked by Ben (2026-11-25): those bans are the sheet's taste, and hardware limits are already per-target capability refusals and store rules, so the six are out of H5's scope instead. The version worth building, if any: derive the narrowing from the intersection of what a Dialect's declared targets can compile, so an author learns of a GLSL refusal while writing, with no new API. **Un-park when** a Dialect author asks to learn of a target's refusals at authoring time, or a second domain's sheet needs a narrower subset for a reason other than taste.

> **2026-11-25:** the H5 run hit it again (agents C, E, F; the seven excluded rejects); still parked (Ben, decision `MpZZsU`).

> **2026-11-25, the [H5 rerun](2026-11-25-h5-rerun.md):** this is now the main reason agents write their own parsers. A, B, C and D enforced it, three of them with a tokenizer or parser of 320–560 lines, and E and F named it. It is Ben's call in the rerun's "For Ben". **Ruled the same day:** still parked; the H5 brief now tells agents to report such a refusal instead of building it.

## 2026-11-25: machine-checked guarantees in Lean, for the kit and for whole Programs

Ben's thought (2026-11-25): the Dream Code and the kit may make some bugs structurally impossible, and we could prove it. The design is unusually close: Kernels are small, first-order, typed, effect-annotated and total (bounded loops, no recursion), so each translates to a Lean `def` whose termination Lean accepts unaided; build-time code ends in a plain record, so what the builder made can be checked as data (translation validation), not the JS that made it. What falls out with no author effort: theorems about the kit, proved once and inherited by every Program — **no Program reaches an effect its slot does not grant** (the handle rule, D022 and `may` make an object-capability discipline: no privilege escalation), **no emitted shader holds an instruction its target lacks** (the LIR's capability refusals), termination, frame conditions, determinism from a seed, a worst-case bound on one tick's work, order independence for whole-number totals (not for fractional ones: float addition is not associative, which is why the target's compare mode decides that). What needs an author: invariants across ticks (pool ≤ cap, `life` ≥ 0, an account reconciles), stated once per Dialect, each Program's proof obligations then generated and closed by an agent, with the Lean checker as a gate that does not weaken as candidates multiply (Manuel's warning about sampled checks). Two costs: the host (a Dialect's run semantics: the tick loop, the pool, snapshots) is foreign JS today, so whole-system properties are unprovable until it can be written in Bench; and Lean 4 has no mature IEEE model, so proofs are over reals (rounding left out) or an IEEE model is ours to build. Parked: H5 and M4 come first. **One decision to keep the door open now:** when host imports or a run-once space are designed, a Dialect's run semantics must be writable in Bench (lowered, interpreted, translatable), with foreign JS the exception. **Un-park when** H5 and M4 have landed, with the smallest experiment: emit Lean over rationals for the particles reference's Kernels, let the Dialect state one invariant (`life` stays ≥ 0 after `update`), and see whether an agent proves it for all 27 hidden accepts unaided.

**One model, in Lean** (Ben asked, 2026-11-25). No separate paper model to prove against: two models drift, and nothing checks that they agree (the serialization-seam rule; WebAssembly's mechanizations found errors in its paper semantics). Lean is the mathematics; render notation from it for people. Inside Lean, a deep embedding (the IR and its evaluator, differentially tested against the reference interpreter) for theorems about the kit, a shallow one (each Kernel a Lean function) for per-Program invariants, and a proof that the two agree.

**Lattices, already present and worth naming.** The kit has them implicitly: type `join` and `strictJoin` (kit/ir/types.js; the strict one a deliberately partial join), effect sets under union with a caller's containing its callees', `may` patterns as a hierarchy (`write` ⊒ `write Plant` ⊒ `write Plant.vel`), whole-program inference as a fixpoint over a finite-height domain, binding time as the two-point lattice of binding-time analysis; totals are CRDT-like (a commutative monoid, a grow-only counter, not idempotent, so not a lattice). Declaring types, effects and binding time as lattices with monotone operations turns the proofs into standard ones (inference terminates by finite height, effect containment is monotonicity). Two more could earn a place: information-flow labels in Denning's style (data from user input never reaches a network import, as a typing rule), and join semantics for M4's seams and clocks (an order-free merge at a snapshot). Interval analysis is its own entry, below.

## 2026-11-25: interval analysis over Kernels (abstract interpretation)

A range for every number in a Kernel, computed over the interval lattice: a color channel in [0, 1], `life` ≥ 0 after `update`, a list index in bounds, an f32 that cannot overflow, an emitter inside the bounds. Bounded loops mean no widening is needed (the hard part of Manuel's dataflow framework, which the consult rightly left out), at the cost of following each loop to its bound. It would serve three goals at once: domain invariants checked with no author (the Lean entry's "falls out" list grows), better refusals (an out-of-range value found while writing), and wasm passes (removing bounds checks, choosing integer widths). Parked with the Lean entry above (Ben, 2026-11-25), but it can come first. **Un-park when** a wasm backend is planned, or a Dialect wants a range invariant checked without a proof.

## 2026-11-25: lambda slots that take only an arrow written in place

The particles sheet refuses a lambda given through a variable or as source text (hidden r22l); a lambda slot accepts a named top-level arrow or a string today, and the builder sees only the function value, so telling the forms apart needs the file's text at the call. Three H5 agents asked for `lambda(conv, { inline: true })` ([project/2026-11-25-h5-run.md](2026-11-25-h5-run.md)). Parked (Ben, 2026-11-25, decision `MpZZsU`): rare, and r22l is out of H5's scope. **Un-park when** a second Dialect needs it, or the host gains call-site source spans that make it cheap.

> **2026-11-25, the [H5 rerun](2026-11-25-h5-rerun.md):** four of six agents (A, B, C, D) enforced it by matching source text; D's version refuses an inline lambda identical to an uncalled helper.

## 2026-11-25: handles that are never passed whole

API.md lets a handle be passed whole as any call's argument, so `h($)` and `h(counters)` type-check where the particles sheet refuses them (refusals 21 and 25). Two H5 agents asked for a handle flag, "never passed whole" ([project/2026-11-25-h5-run.md](2026-11-25-h5-run.md)). Parked (Ben, 2026-11-25, decision `MpZZsU`). **Un-park when** a hidden program or a second Dialect needs it, or the narrower Runtime Subset (above) is designed, which would decide it with the same mechanism.

> **2026-11-25, the [H5 rerun](2026-11-25-h5-rerun.md):** one agent (B) enforced it with a regex.

## 2026-11-25: Program-level UI

A Program adding its own tiles beside its package's (the data Dream Code's `.view(…)`), so a notebook-like Program can chart its own results. The UI DSL draft is package-level only. Parked by Ben (2026-11-25, UI DSL question 3): no workbench needs it yet. **Un-park when** a workbench (data-tools is the likely first) needs per-Program views that a package's tiles cannot give. **Trigger met 2026-11-27** by the sequencer studio sketch (controls and shapes a Program declares; [the sketch feasibility findings](2026-11-27-sketch-feasibility-findings.md)): the declared-controls draft (`sSgaWG`) says whether Program-declared controls are in its stage.

> **2026-11-27 (declared Controls, leaf `FhnOhO`): what this stage covers.** A Control's `each(record)` declares one keyed instance per construct of a Program (four operators, four knobs), a Program's own stage shapes are draw ops with an `id` that the pointer reaches, and a `view` component draws another Draw output of the part in a tile. What stays parked is a Program adding whole tiles of its own (`.view(…)` beside its package's), which no workbench needs yet.

## 2026-11-26: 3-D (rotation, a scene seam, a 3-D renderer)

What exists: `point3`/`vec3` seams, `dims: 3` frames, per-axis edges composed through inverses. What's planned, in order: (1) **rotation in edges** (a rigid transform, so two parts that disagree about up, or a camera at an angle, can be related); (2) a **`Scene<max>@<frame3>` seam**: instances of declared meshes with a transform and a material, plus a camera and lights, under `Draw`'s rules (a declared max, conversion by frame, renderer profiles); (3) a **3-D renderer** that projects a scene to an `Image@px` a 2-D root draws (needs `LUSPEC`'s sampler and the `Image` seam); materials as `fields` Kernels. Per-pixel 3-D (a raymarched SDF) already works as a `fields` Kernel and needs only the `Image` seam to cross a wire. Design notes: [the draw-list draft](2026-11-26-draw-list-draft.md), Parked. Parked by Ben (2026-11-26: "plan for it but no need to do it now"). **Un-park when** a 3-D Dialect is wanted, or a 2-D composition needs a part that disagrees about axes by more than a flip.

## 2026-11-26: Event maxes derived from a Program

A runtime's `events` maxes are fixed numbers, so a package that pushes one record per declared emitter, say, must declare its worst case, and S116 compares two strangers' worst cases. A max could instead be a function of the built record (`events: { out: { <port>: (record) => <n> } }`), sized per composition. Parked by Ben's ruling 7 (2026-11-26): an overflow policy on the wire (`{ overflow: "keepLast" | "keepFirst" }`) is the composer's fix for now, and fixed maxes keep S116 simple. Un-park when a trial shows a policy losing events a composer needed, where a Program-derived max would have sized the queue to fit. Evidence so far (2026-11-26, leaf `UTdvE6`, [the runtime relay](2026-11-26-runtime-relay-findings.md)): both bounce authors declared a 64-ball worst case (128 and 256 records a step) for three-ball Programs, so every wire from bounce meets S116; one composer used `overflow: "keepLast"` and lost nothing it needed, so the condition is not met.

## 2026-11-27: an anchored frame edge (place one picture on another without computing the offset)

A `.frame` edge form that computes its offset from the two extents, such as `{ scale: 1, anchor: "top" }` (the top frame's extent at its own size, centered along the top of the other's). All three blind legs of the layer dogfood ([findings](2026-11-27-layer-dogfood-findings.md)) asked for it independently: each computed `offset: [16, …]` as (192 − 160) / 2 by hand, which goes stale when the level's width changes, and `"fit"` scales the panel, which a picture of text cannot take (a conversion never scales a `text` op's glyphs). Parked because it is a `.frame` question for every wire, not the layer's, the layer works without it, and its vocabulary (which anchors, a margin, per-axis) wants more cases than one HUD. Un-park when a second composition places one picture on another, or when the layer-build rerun of the M4 compose leg asks for it again. Ben confirmed parking it on 2026-11-27 ("let's leave it parked for now"). **Un-parked later the same day** (Ben: "I guess we should design the anchor API"), after both closing layer legs asked again (5 of 5 blind composers): now leaves under `XlXLSp`. **Built** the same day (leaf `QqirvU`: `anchor` per axis or as a pair `{ from, to }`, kit/compose README "An anchored edge"); this entry is history.

## 2026-11-27: derived outputs beside run state (an image, an audio block)

An output that is a function of the record, the params and a small piece of state (a sample count, a block index), held outside the checked, frozen, hashed state, as a Draw list already is. A progressive render's accumulation buffer cannot be state: hashing 512² × 3 numbers takes about 120 ms a commit and `checkState` refuses a `Float32Array` (`node scripts/feasibility/B7flF7-hash-probe.mjs`, `…/B7flF7-state-probe.mjs`). Parked because it is the foundation of the GPU pipeline and the audio runner below, and neither is scheduled. Evidence: [the sketch feasibility findings](2026-11-27-sketch-feasibility-findings.md), gap 3. **Un-park when** the path tracer, the virtual camera or the synth is scheduled.

## 2026-11-27: a GPU image pipeline (WGSL emitter, float targets, passes, an Image seam)

A WGSL emitter from the LIR (GLSL growing the same features as the fallback); declared kernel shapes beyond uv → RGBA8 (a pixel and a sample index, compute over a buffer); float render targets with ping-pong accumulation; several passes (accumulate, denoise, tone map); storage buffers for scene data; an Image stage and seam; a host GPU runtime choosing WebGPU, then WebGL2, then JS in Workers; and a statistical cross-target comparison, since GPU output differs by vendor. WGSL as an emit target fits the kit; WGSL or SAGA as the authoring language does not (it would lose the interpreter and the CPU twin). Size L. Parked until a sketch that needs it is scheduled; it also meets the 2026-11-24 "declared kernel shape" entry's trigger. Evidence: [the sketch feasibility findings](2026-11-27-sketch-feasibility-findings.md), gap 4. **Un-park when** the path tracer, the virtual camera or GPU-rendered lens charts are scheduled; first probe WebGPU in a Chromium artifact (M0 checked WebKit only).

> **Ben, 2026-11-29:** the spectral path tracer is to be built on the GPU, not as a CPU-only package first, and is deferred for now. The view contract's dogfood proves gluing with a reduced Virtual Camera instead (a CPU ray trace through a Lens Bench lens, with wavelengths on the wire): [the view contract draft](2026-11-29-view-contract-draft.md), "The dogfood". So this entry and "derived outputs" un-park together when the path tracer is scheduled.
> **Open (Ben, 2026-11-29, no preference):** whether the GPU path tracer targets WebGL2 (a fragment-shader imaging pipeline, which kit/emit/glsl already emits for) or WebGPU (a compute pipeline, which needs the WGSL emitter). The integrator leans WebGL2 first, WebGPU second, unverified: settle it with probes when scheduled (float render targets and accumulation in WebGL2; WebGPU inside a Chromium artifact; Safari's float canvas).
>
> **Ruled (Ben, 2026-12-03):** WebGL2 for now. WebGPU stays a possible second emit target, so passes and buffers are declared without assuming WebGL.
> **Ben, 2026-11-29 (asked, and ruled the same day: "Yep, sounds great"):** the path tracer's kernels are written in Bench, so one checked definition gives the CPU twin (the oracle, the pixel debugger, the fallback) and the GPU shader, as the fields pipeline does. Consequence: for a GPU Virtual Camera the Lens Bench trace must be Bench too, not trusted runtime JS, so CPU tier stage 4 (Library functions the runtime calls) un-parks with the path tracer. Scene data on the GPU (a Program's objects as arrays a kernel reads) is the least understood piece.
> **Ben, 2026-11-29:** the GPU tier may eventually also need vertex buffers and vertex programs beside fragment programs (geometry drawn on the GPU, not only a full-screen kernel). No workbench needs them yet; when the kernel shapes are designed, leave room for a vertex stage and its buffers rather than fixing the shape to a pixel kernel.

## 2026-11-27: an audio runner (an AudioWorklet, the audio clock as master)

A sink (`.play(<part>.out.<audio>)`), a runner in the worklet keeping kit/run's contract (init and step, stamped Events, a seeded rng, an input log, replay) with 128-frame block steps checked and hashed per block, the audio clock as the workbench's master, overload that sheds voices instead of slowing time (a change to the clocks ruling for audio parts), an `Audio<channels>@<rate>` seam that lives only in the worklet, and a mixer part like `layer`. Per-sample instants on kit/run are unwise (memory grows about 17 MB/s); per-block steps are affordable (`node scripts/feasibility/K4CaKm-growth.bench.js`). Size L. Evidence: [the sketch feasibility findings](2026-11-27-sketch-feasibility-findings.md), gaps 3, 4 and 6. **Un-park when** the FM synth or the sequencer is scheduled; first probe an AudioWorklet in an artifact (`addModule(blob:)`, `new Function`, `structuredClone` in the worklet scope, `resume()` on a gesture) and Web MIDI in a Chromium artifact.

## 2026-11-27: a file export contract ("a package offers a file")

A declared action that makes a file from state on demand (a name, a MIME type, bytes) and a host button that saves it through the artifact's `downloads` capability. The writers are package runtime code from first principles: `.glyphs` (an OpenStep plist), UFO as a store-only zip, a static or variable TTF, a Radiance `.hdr`, a PNG. Size S–M. M0 verified a text `save()`; binary is untested. Evidence: [the sketch feasibility findings](2026-11-27-sketch-feasibility-findings.md), gap 4. **Un-park when** Grotesk, or an export from any workbench, is scheduled; first probe a binary `save()` in an artifact.

## 2026-11-27: Draw's vocabulary past DMG (paths, real fonts, scaling text, units, several views, x/y charts)

> **Dissolved 2026-11-29, not parked** (Ben's ruling that the view is the web; [the view contract draft](2026-11-29-view-contract-draft.md), Rulings 1). The kit has no picture vocabulary to extend: Draw is deleted (`907449e`). Paths, fonts, scaling text, units and several views are the web's, in a package's view. Nothing here un-parks it; an x/y series readout, the one item that was never Draw's, would be a new entry. The text below is as it was written.

A `path` op with move, line, quadratic and cubic segments, several contours and a fill rule (the GAMEBOY profile refuses it); text drawn from a font's glyph outlines at a size that scales (today one 8-unit `mono` font that never scales); stage units and zoom (today one unit a pixel); more than one shown Draw output; a transform or group op (the draw-list draft parked it); and an x/y series chart component (today `plot` is a time history). Each S–M. Font metrics must be data, never measured by the host (it breaks replay). Evidence: [the sketch feasibility findings](2026-11-27-sketch-feasibility-findings.md), gap 5. **Un-park when** Grotesk, Book or the lens bench is scheduled; the `path` op serves all three and the path tracer's profiles.

## 2026-11-27: timeless workbenches (a run of demand parts only)

A run with no tick or frame part makes no instant (kit/run/README.md, "Not built"), so a workbench with no time (Grotesk, Book, the language playground, the lens bench) needs a fake frame part. A demand-only run would make an instant on each rebuild or input. Size S. Evidence: [the sketch feasibility findings](2026-11-27-sketch-feasibility-findings.md), gap 6. **Un-park when** any timeless workbench is scheduled.

## 2026-11-27: data across packages, and shared libraries

Kernels never cross a seam, and a package may import no other (`kit/API.md`, "Dialect imports", not built). So a scene (for the virtual camera), a font (Grotesk into Book) or a lens crosses as a data seam of a closed, declared vocabulary, and code both sides need (intersection, shading, spectral math) has no shared home. Options: duplicate it per package; kit-level shared Libraries; or Dialect imports. A decision for Ben. Size M–L. Evidence: [the sketch feasibility findings](2026-11-27-sketch-feasibility-findings.md), gap 7. **Un-park when** a combination workbench (virtual camera, Book with Grotesk, the sequencer with the synth) is scheduled.

## 2026-11-27: growing Bench (Library files, generics by specialization, ported math)

Library entries as real `lib/*.js` files instead of strings (S); generics by specialization, lowering a Library function once per distinct call signature instead of refusing two types as L014 (S–M); agents porting GLSL noise, SDF and color code, each checked by the harness against its `ref` (S per port, license checked); then subset growth as needs arrive (fixed-size mutable local arrays, struct returns: M each). QuickJS was weighed and rejected: its bytecode is untyped, tied to one engine version and has no spans or list maxes, and it would be a dependency. Evidence: [the sketch feasibility findings](2026-11-27-sketch-feasibility-findings.md), "The General question". **Un-park when** a workbench's Library needs one function at two types, or a port of existing math is wanted.

## 2026-11-27: a host-side text engine (parser generator, editor stage, wasm encoder)

For the language playground: a parser generated from a Grammar's data (a packrat PEG interpreter or LL(1) with conflict reports, M), errors at the farthest point the parse reached (S), an editor stage (a textarea over a highlighted `<pre>`, with text as the run's input rather than its source, M), and a wasm encoder from the binary spec (M; already M6 on the roadmap). Bench cannot parse text: no string index, `length`, list stores or growing lists (`node scripts/feasibility/kuwxBq-probe.js`). Evidence: [the sketch feasibility findings](2026-11-27-sketch-feasibility-findings.md). **Un-park when** the language playground is scheduled.

## 2026-11-27: live arguments through a rebuild

A write-back's release changes a Program's literal, so the rebuild that follows changes the record's content key and restarts the part once (Ben's ruling 12 on the controls draft): a synth's held notes cut when a knob with `to` is released. Live arguments would keep a part running through such a rebuild, carrying its state across when only an argument the runtime reads live changed. It is a kit/run change the declared Controls stage did not make. **Un-park when** a workbench whose part must not restart on a commit (an audio-rate synth, a long simulation) is built, or a dogfood leg names the restart as a blocker.

## 2026-11-27: outside inputs making instants beside a running clocked part

Since `916b2fd` (issue `qsEYlW`), an outside input (in, pointer, page control, param, rebuild) makes an instant for the demand parts it reaches, but only while no tick or frame part is running (kit/run/scheduler.js, `nextInstant` and `reachesDemand`). Beside a clocked part, demand parts step at that part's instants. That holds S116: it sizes a reliable wire from a demand producer into a clocked consumer by counting the clocked instants, and one instant per input could push past the consumer's max (N002). Parked by Ben, 2026-11-27 (issue `1qtKOe`): keep it as is until a workbench needs it, and be ready to add it. **Un-park when** a workbench needs a demand part to answer an input faster than its clocked neighbor's rate: a synth voice beside a 60 Hz visualizer that must take MIDI at its device stamps, say, or a demand render whose latency the clocked tick bounds badly.

How to add it, cheapest first:
1. **Per part, not per run.** Let an input make an instant for a demand part whose outputs reach no clocked part over a reliable wire. S116 is untouched, because such a part feeds nothing it sizes. The scheduler change is local: replace `nextInstant`'s "no clocked part running" guard with a per-part reachability check computed once from the wires. This likely covers the first real need.
2. **Declared input rates.** A Control or device declares a max rate (a MIDI port, a gamepad's poll), and S116 counts the input instants a clocked consumer's period can hold, from that rate and the producer's per-step max. It needs a rate field in the UI declaration and a kit/compose change.
3. **A policy instead of a bound.** A demand producer that inputs can wake counts as unbounded in S116, so its wires into a clocked consumer need `{ overflow }` or `keepLast`, as page wires already do. It is the simplest rule, but it makes every such author choose a policy.

Instants for delta records past a step's max, and for records on a delayed wire in a demand-only run, are the same family; kit/run's README ("Not built") lists both.

## 2026-11-29: the delivery flow (how a workbench is fed)

The [delivery decisions](2026-11-23-delivery-decisions.md)' flow and rulings: a repo link with an agent paragraph, a prebuilt wrapper fetched and never read, a single file that runs from `file://`, in-page model access. Ben (2026-11-29): the flow must not depend on one route (a host's dropdown of DSLs, an uploaded package, or "use these two repos to make a lens DSL" in Claude.ai), the host may be served or pulled into an Artifact, and none of it is needed to build the core. Parked so the core works first ([the drift review](2026-11-29-drift-review.md), ruling 4). **Un-park when** a whole-workbench leg plays end to end on the page (the Lens Bench leg) and the next step is getting it to a second user.

## 2026-11-29: aspheric surfaces for the Lens Bench

Ben (2026-11-29): the lens DSL starts with spherical elements and flats, "but eventually I think it should support a simple class of aspheres that would allow more complex designs via the optimizer." The likely class is the even asphere (a conic constant plus a few even-order terms of the radius), the industry's common form. Its ray intersection has no closed form: an iterative solve, either a fixed count of Newton steps (Bench, statically bounded) or a loop to tolerance (the CPU tier's `loop` need), which makes it a test of the tier as well as of the Lens package. Ben asked (2026-11-29) whether the solve can run on the GPU: it can and should. Rays are independent, a fixed Newton count is Bench and GLSL-friendly, and the optimizer's merit function and finite-difference Jacobian are batches of independent traces; only its small linear solve stays on the CPU. Two blockers: the GPU path today is uv → color only (feasibility gap 4: float targets, other kernel shapes), and GPUs lack f64, so trace in f32 and refine the figures that need nanometers (OPD, wavefront, MTF) in f64 on the CPU, compared within a tolerance as emitted GLSL already is. Parked because the Lens Bench leg's bar is spherical designs (Sonnar, Double Gauss). **Un-park when** the Lens Bench leg passes its bar and its optimizer (damped least squares, the feasibility findings' Lens paragraph) is scheduled.

## 2026-11-29: a device package (a Game Boy, an e-ink screen) and its limits in the loop

> **Updated 2026-11-29: the checks named below are now gone.** The profiles' limit checks (S401 in kit/compose, J040 to J042 in kit/draw) were deleted (`932a60a`, `907449e`). Nothing in the kit checks a device's limits today.

A device as a package whose input seam is the hardware's own interface (tile data, a background map, at most 40 sprites, palettes) and whose pure part computes the native framebuffer for its view, with fixed limits as seam types, Program-determined limits as Grammar checks, and run-dependent limits (10 sprites a scanline, e-ink ghosting) as diagnostics stamped with the run's time. The kit would add a derived buffer output (the 2026-11-27 "derived outputs" entry) and a part's own run-time diagnostics. Parked by Ben's ruling of 2026-11-29: it proves device-constrained design, not gluing DSLs, which is the stage's goal. The cost of parking: the Game Boy renderer profile's limit checks (S401, J040 to J042) retire with Draw and nothing replaces them. Design: [the view contract draft](2026-11-29-view-contract-draft.md), "Devices". **Un-park when** a device-constrained workbench (the DMG game on real limits, an e-ink reader) is scheduled.

> **2026-12-10 (session 88):** the limits half now has a home: target profiles carry limits ([the target profiles design](2026-12-10-target-profiles-design.md), stage 5 `3suVrF`). A Game Boy device package follows ESP32 there, as the second emitter.

## 2026-11-29: a workbench as a part of another workbench (nesting)

A composed workbench placed as a part in a larger one, with its own outputs and inputs, and more than one copy of it. Parked by Ben (2026-11-29, [the spike's](2026-11-29-workbench-as-a-dialect-spike.md) question 4): one copy already works by flattening with a helper in the glue, and no sketch needs two. Two copies fail today because a part's name comes from its own Program (S101); the fix is a name or prefix given by the composition, through kit/compose, kit/run, the log and `why`, of unknown size. **What would un-park it:** a workbench that needs several copies of an inner composition (a sequencer with one FM synth per track), or the direction Ben named when parking it: "one potential way this will go is pretty meta: creating a workbench for different workbench designs", where a workbench is itself the thing a Program describes.

## 2026-11-29: a wall clock source, for a timeless workbench that needs real intervals

Under `.clock("none")` every input is stamped "now", so T counts a millisecond per input and is an input count, not seconds (leaf `y0oBwd`, commit `9e35c53`). A third clock source, something like `"wall"`, would stamp each input with real time since load, so a part could tell a drag's speed or a double-click. Parked (Ben, 2026-11-29, on the integrator's recommendation: "Okay sounds good for now"): none means nothing moves time but an input, and no workbench needs intervals yet. **What would un-park it:** a workbench with no animation whose parts need the real time between two inputs.

## 2026-11-29: paint on demand under clock none

A page whose run has no clock still asks the host for display frames, to paint and to flush previews once a frame; they are not the run's clock. Drawing only when an input arrives would stop the idle frame loop of a static page, at the price of reworking how previews batch. Parked (Ben, 2026-11-29: "Okay sounds good for now"): the record says what drives time, not when the screen repaints. **What would un-park it:** a measured idle cost that matters, on a phone or inside an artifact.

## 2026-11-29: one record holding a pointer's position, phase, wheel and modifiers

**What:** a view that takes the pointer sends a declared Control's record, and a Control is of one kind ([`kit/define/ui/controls.js`](../kit/define/ui/controls.js), `CONTROL_KINDS`: buttons, toggle, number, vector, color, choice, text, pick, points, triggers). No kind is one record of where the pointer is, whether it went down, moved or came up, the wheel and the keys held with it. The `pointer` input kind carried a phase, a position, the wheel and modifiers together, and was deleted (`932a60a`); its `hit`, the drawn thing under the pointer, is now the browser's.

**Why parked:** the deletion gave it up and no living package needs it: a press, a point and a handle drag each have a Control or a Grip. A kit Control kind is a contract agents use, so it wants a client and a dogfood. Not tried: how far a package gets with several Controls sent from one gesture.

**What would un-park it:** a workbench whose part must see one gesture whole (painting with a brush, a lasso, a canvas of its own with wheel zoom that the run replays), or a blind leg that invents the record.

## 2026-11-29: a picture as data an agent can read in Node

**What:** a Draw output was a typed list in the run, so a test or a checker in Node could read what was shown, count it and compare it. Now a `render` view gives a string of markup, which the kit's render check parses and calls well formed ([`kit/view/README.md`](../kit/view/README.md)) but which says nothing of where things land, and a custom element gives nothing outside a browser. No check in Node sees a picture; it is read by eye.

**Why parked:** Ben's ruling that the view is the web (2026-11-29) gives up a kit picture vocabulary on purpose. What a view decides nothing about is already data (state, outputs, reads, Grips), and a picture's looks were never checked by the old lists either. Not measured: how often a clean check passes a broken page (two of four blind pages did in [the view dogfood](2026-11-29-view-contract-dogfood-findings.md), before render views and their check).

**What would un-park it:** blind legs whose pages pass every check and are wrong by eye in a way a reading of the markup (or a headless browser's layout) would have caught; or an agent loop with no browser that must judge its own picture.


## 2026-11-29: an edit that adds or removes a call

**What:** write-back overwrites a literal that is already in the Program's text (a Grip, a bound input, `wb-edit`, an action's edits). Nothing appends or removes a call, so a thing a person adds or deletes by hand (a note on a piano roll) lives only in the run's state: an Apply, or any rebuild, drops it, and a reload loses it ([the piano roll legs](2026-11-29-piano-roll-leg-findings.md), where both legs listed it).

**Why parked:** the deletion's legs were out to test the picture, and building what a leg asks for was out of scope. Writing a new call needs rules write-back does not have (where it goes, how it is formatted, what names it), and is a contract agents use.

**What would un-park it:** an editing workbench whose work is the Program (a sequencer, a layout, a diagram), where losing a hand-made change is a failure and not a limit.

## 2026-11-29: a framed view that shows part of a wide frame

**What:** a framed view is fitted whole, or with `fit: "width"` fills the width and scrolls down. A long timeline in a frame therefore shrinks, so it cannot keep a readable size and have Grips and the frame rule. An unframed view scrolls sideways and has neither ([the piano roll legs](2026-11-29-piano-roll-leg-findings.md): both read the docs so and went unframed).

**Why parked:** no living package needs a framed wide picture. Not tried: whether CSS inside a framed view's own markup can get there.

**What would un-park it:** a timeline, waveform or track workbench that needs Grips or a stack on a picture wider than its cell.

## 2026-11-29: The workbench's own agent, in the page

Ben, 2026-11-29: the page will eventually auto-adopt Claude's agent when hosted as an Artifact, and otherwise fall back to an API-key flow (a key pasted into the front end, or drawn from `.env`). Its tool is `window.wb` ([the lab draft](2026-11-29-lab-api-and-cli-draft.md), section 6). Parked: the CLI and the page face come first. To settle then: where a pasted key is held, and that a published page never ships a key from `.env`. Un-park when the page face is built.

## 2026-11-30: the S301 scan skipping Runtime Lambdas

**What:** the S301 handle-test scan reads text, so a lambda's own two-level field named like a handle's side (`s.view.<field>` tested or compared) is refused, in a workbench file and in an example that holds Programs. A fix was built (branch `parked/s301-lambda-scan`, issue `NmpuY9`): the scan takes what `run` was handed and skips the functions build-time code cannot call. Not merged (integrator's decision, session 24): about 400 lines of heuristics in a guard against silent wrong behavior, one shape that lets a real handle test through, and workbench code that now runs before it is refused. Instead the diagnostic says to rename the field. **What would un-park it:** a package that has to name state or a param that way, or a blind leg that is stopped by it.

## 2026-11-30: Bring the Lens Bench trial's Sonnar back as an example

The 2026-11-29 blind Sonnet leg's Lens Bench (a Sonnar f/2 and a Double Gauss, `scripts/lens-trial/runs/2026-11-29-sonnet/`) draws with the retired Draw, so it is a record only. Bringing it back means rewriting its drawing as a view, with its surface table as a panel, in `examples/`. **Parked** by Ben (2026-11-30): "it can hold. It's enough to know we can do it." **Un-parks** if a showcase example is wanted, or panels need a real, non-game test.

## 2026-11-30: the default environment as a workbench Program (`1TmpOf`)

The default environment written as a workbench Program shipped with the kit, which a person can copy and change; a design previewed by switching the page to it; the preset chooser; and a second, very different environment (a page showing a text and its output only) over the same core. The design it builds on is [the core design](2026-11-30-core-design.md); the diagnostics tool, `createCore` and `defineTool` are built. Parked by Ben (2026-11-30, session 29) to build a thin end-to-end slice first. **Un-parks it:** someone needs a second environment.

**Next instead** (Ben, same day): a thin end-to-end slice. As the integrator proposed it: in a Claude artifact, a person asks for something, an agent writes a workbench Program from two or three packages, and it runs and can be edited; no book. This lifts the hold on [the delivery flow](#2026-11-29-the-delivery-flow-how-a-workbench-is-fed) as far as that slice needs. It needs a plan before any building.

## 2026-12-01: a standard library for Bench (string, date and math helpers)

**What:** reusable helpers shipped with the kit as a library, likely starting with string, date and math helpers. A tree or AST helper is not planned: an AST stays a data structure a package writes with the primitives (an arena of records with a kind tag and child indices).

**Why it is parked:** Ben (2026-12-01) ruled that the kit and Bench get primitives first (strings readable in the CPU tier, growable lists of records, item stores, a map; see the strings design draft), and standard library functions are examined afterward. A library needs a shared-library mechanism, and packages cannot import each other yet (the "Dialect imports" gap).

**What would un-park it:** the primitives landed, and a second workbench writing the same helper a first one did (a parser's character classes, a date format), or a ruling on shared libraries.

## 2026-12-01 Examples that showcase impressive use cases

Ben (2026-12-01): we do not need to keep every blind leg, but he eventually wants the examples to highlight impressive use cases. Today's examples are trial sketches (the survey, render and drag folders prove seams; the legs' Lens Bench, Grotesk, playground and synth prove the kit is writable), not showcases. **Why parked:** the pressure ladder and the Ask loop come first, and a showcase needs a person to choose what impresses. **Un-park when** the Ask loop has real use, or Ben picks a use case; then curate `examples/gallery` (a staging area) into a few showcases, each with a short why-it-matters line.

> **Un-parked (Ben, 2026-12-02):** he wants the kept examples reasonably demo-feature-complete, fully functional for people to experiment with (Grotesk: all its parameters and the full alphabet, not a handful). Filed in `job` under `q7rHHO`; completeness is a pass on each rung, after the seam is proven.

## 2026-12-04: platform exports (Game Boy via LoadHigh, audio plugins, Xcode projects, terminal tools)

Export a fixed composition as a static schedule on a platform written once per target: emit LoadHigh for the Game Boy (Ben's preference), C plus a plugin platform for CLAP, VST3 or AU, C plus a generated Swift layer in an Xcode project downloaded as a zip, and C for terminal tools. Design: [the Bench foundations](2026-12-04-bench-language-foundations.md), section 11. Parked because no C or wasm export exists and Bench (C3) is not settled. **Un-park when** the C export lands (for the plugin, Xcode and terminal routes) or Bench's sized integers and list capacities are ruled (for LoadHigh). The first probe: hand-write one composition's export (the FM synth as a CLAP plugin) to test the static-schedule claim.

> **2026-12-10 (session 88, Ben):** ESP32 comes first, as one emitter (C) on a second architecture: stage 5 `3suVrF`, [the target profiles design](2026-12-10-target-profiles-design.md). **The Game Boy (emit LoadHigh) un-parks when stage 5's dogfood closes**, to test a second emitter with hard refusals (no floats, 8 KiB of work RAM), its own limits and a device's display model; it adds the needs the SM83 lacks (an unnarrowable 32-bit `int`). Found building stage 5's limits (2026-12-10): every list is a pointer to a heap block in the LIR's layout, even a `[<T> max <n>]`, so a target with no heap needs a layout that inlines capped lists before its memory can be known up front.

## 2026-12-04: the two JS hot spots (render check rebuilds; kit/define stack traces)

The [frame profile](2026-12-04-frame-profile.md) found two spots where people wait on the JS kit. First, the render check rebuilds the whole workbench once per view send value (82 to 86% of grotesk's load and a 370 to 440 ms hold per commit; job `yqyQzR`). Second, kit/define reads a stack trace per builder call (half of each rebuild, about 18x worse with `wb`'s `data:` URLs; job `2Flw3c`). **Why parked:** Ben ruled the JS DSL and its kit retire into one Rust core ([delivery decisions](2026-11-23-delivery-decisions.md), *One Rust core*), and both spots sit in code that retires. The Rust design must not repeat them: it judges send values without a rebuild per value, and it takes call sites from spans rather than from a runtime stack. **Un-park when** the JS gallery has to stay in daily use for several more sessions while the port runs, and its load time gets in someone's way.

## 2026-12-05: reading a glob's file by a data name

The stage 2 dogfood's playground legs looked up a grammar file with `grammars[String(l)]`: the glob map is keyed by stem text and the language is a `Lang` from a JSON file, two kinds that share text. A typed lookup (a glob map keyed by a name kind declared from it, and a conversion between kinds that share text) would remove the string. Parked: one lookup in one task, and a stem is data that is text, so rule 3 is not broken; the conversion is a new rule. **Un-park** when a second task joins two name kinds by their text. ([findings](2026-12-05-stage2-dogfood-findings.md), item 5.)

## 2026-12-05: `to` port families, `.wireEach` and `.leave` in Bench workbenches

kit/workbench lets a holder Program declare one Event output per input of another part it names (a `to` family), with `.wireEach` and `.leave` to cover its members (S124 to S127). **Why parked:** no gallery workbench uses one; only kit tests do. The Bench workbench carries over the input per declared name (`each`), which the survey needs ([the stage 4 design](2026-12-05-workbench-files-in-bench-design.md), 2.9). **Un-park** when a package being ported to Bench needs a holder that sends to each part it names.

## 2026-12-05: a package Program holding another Program (`program()`, `handle()`, `ctx.programs`)

The JS kit lets a Grammar hold other Programs and read their ports in its check. **Why parked:** no gallery package does; in Bench the workbench's `part` field is the one holder of Programs ([the stage 4 design](2026-12-05-workbench-files-in-bench-design.md), 2.9). **Un-park** when a package's check must read another Program's ports, which would also need the reflection that design's 2.1 option C names.

## 2026-12-06: a wire that computes (a Bench lambda on `.wire`)

`.wire(from:, to:, map: (<r>) => <expr>)` would lower like any Program lambda, so the no-JavaScript reason for kit/workbench's rule is gone. **Why parked:** Ben ruled no, for now (2026-12-05, Call 2 of [the stage 4 design](2026-12-05-workbench-files-in-bench-design.md)): wires stay data that `wb show` prints, a package's ports stay its contract, and a composer's rule goes in a small package ([kit/bench/WORKBENCH.md](../kit/bench/WORKBENCH.md), `[wb.no-compute]`). **Un-park** when composers write one-line glue packages again and again, or a conversion that is no scale (decibels) keeps coming up.

## 2026-12-06: unit algebra inside module code

`f64 @ <F>` times `f64 @ <G>` checked by the core, as F#'s units of measure. **Why parked:** Ben took Call 1's option A (2026-12-05): tags are erased inside module code and compared only on ports (MODULES.md, `[frame.erased]`), since the need lives at ports. **Un-park** when a package's bugs are unit bugs inside its own code (a renderer mixing pixels and cells).

## 2026-12-06: an output per declared name, and a default per input of a port per declared name

kit/workbench's `each` families also made one Event output per declared name, and gave every member of an input family the port's `default`. The Bench spec carries only inputs, and a value input per name has no default of its own: `[<Name>: <T>?]` reads `none` unwired and the step writes the fallback (MODULES.md, `[port.each-required]`). **Why parked:** no gallery workbench wires an output per name, and the survey's site default fits `?? <fallback>`. **Un-park** when a package being ported needs one output per declared name, or the dogfood writes the fallback badly.

## 2026-12-06: frames related inside a package, and frames declared against a unit

kit/define let a package relate its own frames (`edges(record)`, computed from the built record). In Bench only units take `in` (MODULES.md, `[frame.unit]`); a package frame is related only by a workbench's `.edge`, and cannot be declared as a unit's space (`frame <F>: 2 in <unit>`). **Why parked:** no gallery package relates its own frames, Ben ruled that a package's own frames take explicit edges, and an edge computed from a record is a computation, not data. **Un-park** when a package must place one of its frames in another of its own (a page in a sheet), or composers write the same `scale` to a unit edge over and over.

## 2026-12-06: units with an offset (temperatures) in the `units` package

The `units` package holds scales only: length, time, mass and angle against SI bases. A temperature in degrees Celsius against kelvins needs an offset, and a unit has no origin (`[frame.unit]`), so it is no unit. **Why parked:** no gallery package measures temperature, and a temperature as a position is a package's 1-D frame (`point1 @ <F>`) related by `.edge` with an offset. **Un-park** when two packages that measure temperature are wired together.

## 2026-12-06: a wire option to opt in to kit/seam's leniencies

kit/seam dropped a producer's extra fields, filled a consumer's defaulted field the producer lacks, and let a list into a larger `max`. Bench's seams match exactly, both ways (wb-run's `seam`, session 53; [kit/bench/WORKBENCH.md](../kit/bench/WORKBENCH.md), `[wb.wire-fit]`), so each is refused (S202, S204). A wire option could opt in, as data `wb show` prints. **Why parked:** converting loses or invents data, and a pair should connect both ways or neither; `.rename` and `.set` cover the named cases. The survey already meets it: its site's `taken` record carries `at`, which the tally's `mark` does not take. **Un-park** if composers hit exact matching often (the stage 4 dogfood is the first test), or a ported package cannot change its port to match.

## 2026-12-06: optimizing compiled Bench (fast primitives, then optimization passes)

Ben (2026-12-06): "eventually optimize the primitives as much as we can, and then we want some compiler optimization passes." Compiled Bench already runs at 1.17x to 1.85x warm JavaScript ([the parity findings](2026-12-06-compiled-bench-parity-findings.md)), under slice 1's 3x bar, and the checks and step charges cost 4% or less. The order Ben gave: first the primitives (the math imports such as `sin`, which JavaScript inlines and compiled Bench calls through an import, the likely cause of fm's larger gap but unmeasured; list and string runtime calls; the allocator), each priced with `scripts/interp-speed/time.mjs` before and after; then passes over Bench IR or the LIR (inlining, constant folding, hoisting loop-invariant loads, removing copy-on-write copies a use proves dead), each gated by the parity tests against bench-eval. **Start from [go-go-golems/compiler-toolkit](https://github.com/go-go-golems/compiler-toolkit/)** (Ben, 2026-12-06): Manuel's toolkit compiles C to wasm very fast with the compiler running on an ESP32 itself; study its passes and how it keeps compiling cheap before designing ours, since our first-run cost is compile time too. Separately, the first run after an edit pays about 25 ms in WebKit to check, lower, encode and instantiate (same findings): that is latency a user feels, and is profiled first. Parked because slice 1's bar is met and slice 2 (maps, sets, Bytes, hooks compiled) must land before the forms worth optimizing all compile. **Un-park when** slice 2 (`hgMskr`) is done, or when a workload a user runs misses its speed bar.

> Corrected 2026-12-06 (study56, [the toolkit study](2026-12-06-compiler-toolkit-study.md)): the toolkit does not compile C to wasm. It is a TypeScript library for writing compilers (IRs, passes, rules, lowerings, provenance); its applications target RV32, SQL plans and CUDA. It runs on an ESP32-P4 under QuickJS, but slowly (53 s for one Game Boy region on the chip). What to take from it is in the study, with the leaves; the study also found compiled PEG's 300x is the primitive bridge (two bridged `slice` calls copying whole arguments), not compiled code.

## 2026-12-06: the custom element, a view drawn by JavaScript

A view whose package ships a JavaScript module that draws it (Canvas, WebGL, a view's own state, a list that changes under a focused input): kit/API.md's "escape hatch". Stage 3 keeps it as the one loud exception and builds none of it: [VIEWS.md](../kit/bench/VIEWS.md) `[ui.unlowered]` says how one would be declared (`unlowered view <view>: "<file>.js"` in the `ui` block, listed by `wb check` on every run as code that lowers to no backend). **Why parked:** AGENTS.md rules out a lasting JavaScript escape hatch (a renderer is computation), none of the gallery's 51 views uses one (only the `examples/views` test fixture does), and an image node and a GPU surface (both built) cover the pictures markup cannot draw. **Un-park when** a package needs Canvas that neither the image node nor bench-gpu's surface can give, or a view needs state of its own that a Control cannot hold; first ask whether the kit's vocabulary should grow instead.

## 2026-12-06: keyed Controls (`each`), one Control per item

kit/define's `each: (record) => [{ key, … }]` made one instance of a Control per entry, each with a `key` field and its own `to`, so the generated controls view and a view's gestures could play one knob per operator. [VIEWS.md](../kit/bench/VIEWS.md) drops it: with typed key paths a view binds each item's own target, `bind(p.<field>[<i>].<field>)`, so no keyed instance is needed, and a smaller API serves the same views. **Why parked:** no Bench package needs per-item Controls off screen; the JS reason (a `to` was text, so an item's target needed an instance) is gone. **Un-park when** a package needs one Control per item to be played by keys, MIDI or the generated controls view (a per-operator CC on the FM synth, say), or the dogfood writes per-item knobs awkwardly.

## 2026-12-06: the Run pane's sections and Diagnostics as Bench panels (page chrome fork A3)

What: draw part of the Rust page's chrome (the Run pane's sections, Diagnostics) as Bench panels from a kit package, while the frame (dock, editor, key routing, status) stays Rust. Why parked: Ben ruled A1 (chrome in Rust, delivery decisions 2026-12-06) so the first page slices need no new view features and keep the editor core free of programs. Un-park when the panes are stable and the view vocabulary can draw them, as a dogfood of panels on real chrome ([the page core plan](2026-12-07-page-core-plan.md), fork A).

## 2026-12-07: logged package tests in Bench (kit/page's H006 to H008)

What: a Bench package declares a test as a log of inputs with expectations about the run (kit/page's logged tests, `openTest` paused at the failing instant). Why parked: wb-package carried only `examples` and `refusals`, and a run expectation needs a Bench design of its own. The page's Tests row checks examples and refusals ([the page core design](2026-12-07-page-core-design.md), question 11). Un-park when a package needs a test of run behavior, not only of checking.

## 2026-12-07: recovering a run from a state snapshot instead of a replay from the start

What: the editor core keeps a recent checkpoint's state (bench-rt's canonical bytes) beside the run's log, so that a fresh run worker restores it and replays only the log after it. Why parked: recovery is the path for a bug (a watchdog or a panic), and a replay costs what the run cost. Ten minutes of a synth at 8 blocks a second replays in under 0.2 s natively, and at 375 blocks a second in 2.3 to 7.7 s (`cargo run --release -p wb-run --example replay_cost`; [the page core design](2026-12-07-page-core-design.md), question 2). Un-park when a recovery replay measured in the page passes about 2 s for a workbench people use.

## 2026-12-07: audio wires, inputs and more channels

What: what the audio draft (kit/bench/MODULES.md "Audio out (draft)", WORKBENCH.md `[wb.audio]`) leaves out. It covers an audio output wired into another part's audio input (an effect, a mixer: today one output is heard and it cannot be wired), more than two channels, sound coming in (a microphone, a file played through a part), and stamping a key at the device's timestamp plus a fixed lead, so every key is heard with the same delay (Call 2 of the draft, option b). Why parked: the FM synth needs one stereo output played live, and each of these is a contract of its own: a wire of blocks between two audio rates, a channel count in the type, a capture permission, and a lead that must stay at least the ring's depth. Un-park when a workbench mixes or processes the sound of another part, needs sound in, or when someone listening finds the key-to-sound wander (up to one block) audible.

## 2026-12-07: actions beyond one part (a workbench's own actions, an action reading the log)

What: an action that reads several parts (an export of a whole composed scene), a workbench file that declares actions of its own, and an action that reads the run's input log (an export of a performance as MIDI). The actions draft (kit/bench/VIEWS.md "Actions (draft)") gives an action one part's state and Program and nothing else. Why parked: Lens Bench, the PEG playground and the FM synth each export from one part, and a workbench file has no `ui` block to declare one in. Reading the log puts the run's history into package code, which today only the kit replays. Un-park when a workbench needs a file made from more than one part, or a recording of what a person played.

## 2026-12-07: Page core size follow-ups (size63)

Duplicate drop glue (`Checked` held 4 times, `Parsed` 3, `Run` 2; perhaps 5 to 10 KB gzipped), `run_cli` linking every wb-commands verb into the page (193 KB raw), `Debug::fmt` (54 KB raw), and `opt-level = "s"` for the page wasm (a speed trade-off). Details: project/2026-12-07-page-core-size-attribution.md. Parked by Ben's ruling (2026-12-07): no size work until the first finished workbench. **Un-park:** the first finished workbench, as one targeted size pass.

## 2026-12-07: stepping a view's render in the Debugger pane

What: a `ui` view's render as a call the Debugger pane steps (`debugger::Call::View`), as the leaf `KzxoGR` asked. Why parked: bench-ir lowers functions and hooks, not `ui` block entries, so the IR interpreter has no form of a view to step (`Call::View` answers that, and the picker does not list views). The Lens Bench views call top-level functions (`sectionExtent`, `surfaceNodes`) a function call can reach, but a view's own body cannot be stepped. Un-park when bench-ir lowers `ui` entries (the render check in wb-ui would then lower them too), or when a person needs to see why one view node came out wrong and the helper functions do not show it.

## 2026-12-07: images and samplers in `gpu` functions

**What:** a `gpu` function that reads a texture (`sample`, `imageSize`), the image half of fields' coverage sketch and any workbench that shades a photograph. **Why parked:** the `image` node has landed (2026-12-09, [VIEWS.md](../bench/VIEWS.md) `[image.node]`: a `Bytes` of RGBA a view draws on a CPU canvas), but a `gpu` function still has no sampler to read it with, and the first slice's `R002` covers the shapes it would need. **What would un-park it:** a workbench that needs a texture (a `gpu` function that filters a photograph the Program holds as `Bytes`) (the path tracer's accumulation buffer is the likely first). Then: an image type in the checker, a sampler row in the uniform table, `texture()` in the LIR and a parity case that reads one.

## 2026-12-07: multi-pass rendering and accumulation on the GPU

> **Un-parked 2026-12-17 (Ben):** the ladder's rung 4 legs accumulated on the CPU only; a GPU version needs this. Leaf in `job` (GPU accumulation and textures, design first); the sampler and data-texture entries below and the data-texture sketch are its siblings.

**What:** render targets the next pass reads, ping-pong accumulation (a path tracer's running mean), several passes (accumulate, tone map, denoise). A `gpu` function today is one fragment shader that draws one rectangle per frame, with no memory between frames. **Why parked:** no workbench needs it yet; the 2026-11-27 "GPU image pipeline" entry holds the design notes and Ben's rulings (WebGL2 first). **What would un-park it:** the spectral path tracer or the virtual camera being scheduled, which also un-parks that entry. The GPU LIR needs no change for a second pass (a pass is another `main` of the same module, as `emit_framed` is); the page needs float render targets and a pass graph in the ABI.

## 2026-12-07: WGSL and compute for `gpu` functions

**What:** a second emitter from the GPU LIR to WGSL, and compute kernels (a buffer in, a buffer out). **Why parked:** Ben ruled WebGL2 and GLSL ES 3.00 first (2026-12-03); the LIR carries no GLSL idiom, so a WGSL emitter can read it, but nothing needs compute. **What would un-park it:** a workbench whose kernel is not a per-pixel function (a particle step, a histogram, a scatter), or WebGL2 failing a target the page must run on. The first check on un-parking is that the emitter's guarded helpers (`wb_pow`, `wb_mix`, the shift mask) have WGSL spellings that hold the same tolerance.

## 2026-12-07: a uniform buffer or texture for captures past the uniform limit

**What:** a capture that does not fit 224 fragment `vec4` rows (R008) goes into a uniform buffer object or a data texture instead of being refused. **Why parked:** the largest capture built (Lens Bench's `[Optic max 16]`, drawn by the parity script's `lens` and `chart` cases) fits under the 224 rows, so no real workbench has hit the limit; R008 says what is the largest and to hold fewer. A buffer path adds a second upload route and a second layout (std140 blocks, texture fetch) to prove against the interpreter. **What would un-park it:** a real capture that R008 refuses (a large scene list, a lookup table), or a driver whose limit is under the 224 GLSL ES 3.00 promises.

## 2026-12-07: `u8`, `u16` and `i16` on the GPU

**What:** the small integer types in a `gpu` function, now refused R002. **Why parked:** GLSL ES 3.00 has no types narrower than 32 bits, so each operation would need a mask or sign extension written into the shader to keep Bench's wrap and trap results, and no `gpu` function met in the dogfood wanted one (they use `int`, `u32` and a mask). **What would un-park it:** a `gpu` function that must share a packed byte or 16-bit field with CPU code (a decoded image, a packed palette). Lower the type as an `i32` or `u32` with the mask after each operation, and hold it by the test-only GPU-LIR interpreter against the IR interpreter.

## 2026-12-07: the `[gpu.*]` ids as rules

**What:** MODULES.md's "GPU functions" entries (`[gpu.word]`, `[gpu.traps]`, `[gpu.whole]` and the rest) and VIEWS.md's `[gpu.surface]` and `[gpu.surface-attrs]` are written in plain brackets, so `coverage_modules.rs` and `coverage_views.rs` do not count them; only `[decide.gpu]` is a bold rule, with an `ok` and a `bad` test. **Why parked:** the close leaf's job was `[decide.gpu]` and the refusal codes; each `[gpu.*]` entry needs its own `ok!` and `bad!` pair, and most of what they say is already tested by R code in `crates/bench-gpu` and `crates/bench-ir/tests/it/gpu_slots.rs`. **What would un-park it:** a second author of `gpu` functions drifting from the text, or the next change to the subset (it is where a rule with no test would first lie).

## 2026-12-08: timeline stage 3: structural edits stay on the timeline

**What:** stage 3 of [the timeline design](2026-12-02-timeline-holds-the-program-design.md): an edit that starts a new run today (parts, wires, wire options, the layout, the clock) stays on the timeline instead of ending it, so a scrub back crosses it. Was leaf `kokio4`. **Why parked:** Ben (2026-12-02) wants it but called it not necessary, and the v1 triage (project/2026-12-08-v1-triage.md) left it out of v1; stages 1 and 2 accept the timeline ending with the page saying so. **Un-park when** a workbench's work is its structure (a modular synth's cables, a scene's parts) and a person loses history they wanted by rewiring, or Ben asks for it.

## 2026-12-08: lab CLI leftovers: `wb why` and `wb --browser`

**What:** what the Rust `wb` does not have from [the lab draft](2026-11-29-lab-api-and-cli-draft.md) leaves 5 and 7 (were `Wluweo`, `pFSFUQ`): `why`, which explains a value at an instant by the inputs and code that made it; and `wb --browser`, hit tests, screenshots and the console of a real page through sleepy (macOS, optional). `wb play` already records, replays and takes inputs, `wb bench trace` and the Debugger pane trace, and `wb preview` draws a view. **Why parked:** v1 asks that a model build a workbench that runs (the v1 triage, project/2026-12-08-v1-triage.md); check, play, preview and the in-page agent cover that path, and neither was asked for by a guide leg yet. **Un-park when** guide trial legs (`2Hklyq`) ship workbenches that pass `wb check` and still break in the page, or keep asking why a value is what it is.

> **2026-12-22:** `wb fuzz` was parked here too; it is active work in `job` (`Ehivxg`).

## 2026-12-08: typed gesture payloads in the `view` package

**What:** the `view` package's `Gesture` and `Drag` declare their payloads `String` (`send(control: String, record: String)`, `set(target, value: String)`, `play(..., shows)`) while holding the real value: only the `view` package may interpolate a type parameter, and bench-eval makes that interpolation the value itself ([VIEWS.md](../kit/bench/VIEWS.md) "What does not check yet"). Replace it with a typed payload (an opaque kit type the core reads, or the record carried as its own field type through a generic `Gesture`) and retire the special case in the checker and bench-eval. Was issue `Ee8oso`. **Why parked:** only the interpreter draws views, and it honors the special case; nothing v1 ships lowers a view. **Un-park when** views lower to another backend (compiled Bench or wasm draws a view), or a second package needs to interpolate a type parameter.

## 2026-12-08: indexed constant maps in the LIR image

**What:** since the fix for the dangling constant-map index (0c7b6a2d), an immortal (count 0) map or set in bench-lir is scanned on every lookup, so a large constant table costs O(n) per read. Build the index into the constants image at lowering time, with a hash identical to `hash.rs` and pinned by a parity test. Was issue `HNw3H8`. **Why parked:** speed only, and no profile shows it. **Un-park when** a profile of a real workbench shows constant-table lookups.

## 2026-12-08: a compiled step's fixed cost and state hash

**What:** a compiled step that does nothing costs 5.9 us against the tree walker's 2.6 us, and hashing a compiled state 7.7 to 7.9 us per KB against 2.85 (a 1 MB state: 8.09 ms a step), because of per-step bridge work (the allocator, the layout recomputed per call, the port codec) and a hash that loads items one at a time ([the slice 2 measurement](2026-12-07-bench-wasm-slice2-measured.md); `node scripts/interp-speed/step-time.mjs steps`). Cache the layout per session and hash the compiled state's bytes in one read. Was issue `JhY210`. Kin to "optimizing compiled Bench" (2026-12-06), which is about the code compiled, not the bridge. **Why parked:** a step with real arithmetic is 2.5x to 10x faster compiled, and UI-paced runs spend microseconds a frame; v1's bar is that the page holds up on the M1, which `6y6R0U` checks. **Un-park when** a workbench with small steps at a high rate or a large state misses its frame on the M1, or a profile of the page shows the bridge or the hash.

> Update 2026-12-09 (leaf `RoO1sH`): the page no longer hashes every step (it hashes at checkpoints, rebuilds, a stop and the end; [wb-run's README](../crates/wb-run/README.md), "Hashing at checkpoints"), so the 8 ms a step of a 1 MB state is paid about once a second, not per step. The hash's own speed (the per-item load) is still this item's, and matters at each checkpoint, in `wb play` (per step by default) and in the parity suite.

## 2026-12-08: the GLSL guard prelude tied to its transcriptions

**What:** `crates/bench-gpu/tests/it/guards.rs` checks Rust transcriptions of the GLSL guards (`wb_pow`, `wb_sqrt`, …) against bench-math, but the emitted prelude text (`src/glsl/prelude.rs`) is tied to them only by goldens, which bless whatever was emitted. Generate the transcription and the GLSL from one table, or compare the emitted guard lines to the formulas. Was issue `a9CW1W`. **Why parked:** a test weakness, not a known defect, and `scripts/gpu-parity` now runs real shaders in a browser against the interpreter, which catches a guard that a parity case reaches. **Un-park when** a guard bug is found in a browser, or the prelude next changes (the WGSL emitter, backlog 2026-12-07).

## 2026-12-08: lineage, why a thing was made

**What:** an idea from Manuel's compiler work (shown to Ben 2026-12-08; the idea only, no code, per the delivery-decisions ruling): a debugger that answers "why was this emitted" for each instruction, with its source line and the history of passes that touched it ("created by lower; licm: arg 0 set to %88; licm: moved to join4"). Two forms for us. (1) **The compiled engine:** every LIR instruction carries a `SrcSpan` (today only a trap site does, `crates/bench-lir/src/lir.rs`) and a history each `Pass` (`pass.rs`, already named data) appends to; `wb` or a pane prints it. (2) **The page, the larger win:** the same question for what a person sees: a drawn element, a state value or a sound traced to the view line that drew it, the `step` line that set it and the input that caused it. It serves the book's live links, the in-page agent ("why is the trail purple?") and agents checking their work through `wb run`. **Why parked:** not on v1's definition (`hgvI5J`), and (1) mainly helps us and a compiler-teaching workbench. **Un-park when** the book design (`8CrETp`) wants a "reveal the line behind this figure" link, `QhbqGq` (`wb run`) is designed and could report why alongside what, or a compiled-engine bug costs a session to trace.

## 2026-12-08: book link verbs wished for in the trial

`reset` (the Program's own literals back), a pane's tab (`show?pane=<pane>&tab=<tab>`), `reveal` by key path, several `set`s as one undo step, `open` of a `preview`, and a link form for a `.record` Control. Wished for by single legs of the book trial ([findings](2026-12-08-book-trial-findings.md)); parked to keep the verb table small. Un-park a verb when a second workbench's book needs it.

## 2026-12-08: design questions from the A/B guide trial

From [the A/B findings](2026-12-08-guide-trial-ab-findings.md), "What the dream languages wanted" and "For the main thread" item 4: `wb preview --png` drawing views, not only panels (9 legs could not see their page); lambdas in record list items and lambdas that read state (per-part behavior, blocked by A032); presentation chosen per Program; several Programs in one page. Parked: each is a kit design question, not a guide gap, and the guide fixes come first. Un-park one when the arm A rerun after the guide fixes (n of at least 6) still shows legs blocked on it.

## 2026-12-08: the Workbench page as an artifact type (sibling content files)

Leaf `c2okgM`: the page reads its Bench files from sibling content files listed in a manifest and saves edits back, so an artifact made from Ben's Workbench type runs a model's `.bench` files. Parked by Ben's Fork 1 ruling (session 71, [bootstrap design](2026-12-08-wb-bootstrap-design.md) "Forks for Ben"): Claude.ai uses the CDN loader, which needs no type, and Claude Code publishes the bundled page. Un-park it if the Claude.ai probe (`VWtpYA`) shows the CDN loader cannot run in an artifact.

## 2026-12-09: CLI control of a live page in a real browser (`wb run --live`)

`wb` serves the bundled page on loopback with a token and sends `wb run`'s commands to it in Safari, Chrome or sleepy; designed in [the live page control design](2026-12-09-live-page-control-design.md) (leaf `JeBOAg`, canceled). **Parked** by Ben's ruling (2026-12-09): the browser's host capabilities are guaranteed by our own tests (leaf `tPzlDR`, host conformance), not by an agent double-checking, and a native backend in Chapter 2 may make the browser a secondary target. **Un-park if** a class of browser defect proves untestable by the conformance suite and agents keep shipping it, or a person needs to script a real page by hand (the design's Script pane).

## 2026-12-09: the hosted public demo page

The example workbenches on a public page, with the in-page agent on the visitor's own API key (leaf `DvQsZm`, canceled; design and taste calls in `project/2026-12-09-hosted-demo-design.md`). **Parked:** Ben ruled on 2026-12-09 that v1 ships without it. **Un-park:** after the v1 release, when Ben answers the design doc's taste calls (address, key storage, default model, "Start from scratch").

## 2026-12-09: Dream Code first, then revise into Bench (a hypothesis to test)

Ben's hypothesis: the guide's workflow could start with the model writing Dream Code, a fluent builder DSL in JavaScript of its own design, for a few example Programs, before it reads the rest of the guide; then it reads Bench's rules and revises the Dream Code into the full language. Two aims: the model's thinking is not narrowed by our API and language design, and it gets a chance to revise after it has generated examples. The JS is a sketch the model throws away, never runtime code, so the "no lasting JavaScript escape hatch" ruling is not touched. **Parked:** a hypothesis, not a direction (Ben). **Un-park:** when the guide trial runner (`scripts/` guide trials, leaf `2Hklyq`) next runs blind legs: add an arm that does Dream Code first, judged qualitatively against the plain arm (the language each designs, how much the revision changed, where the guide misled them). Related, older: the dream-code checker entry above (2026-11-23).

## 2026-12-09: A node count before every pane tree is built

`chrome::panes::show_bar` refuses a state whose tree would pass the pane's id range *before* it builds it, on
`bar_nodes` (leaf `Ty07Wu`), because building 600,000 rows took about 4 s to arrive at the same refusal.
`show_diagnostics` and `show_run` still build the tree and let `wb_ui::view::View::show` refuse it.
**Parked:** the leaf named the bar, and the other two are bounded by what they are handed —
`diagnostics` takes only `MAX_ROWS` 500 entries and `result` cuts a table at its own `MAX_ROWS` 200 — so the
unbounded inputs are the bar's file list alone; and each builder would need its own node count the way
`bar_nodes` is one, a second definition to hold to the builder's. **Un-park:** a state that reaches one of them past the range (a checker that reports thousands of
findings in one job, a result whose render is huge), or a third pane with an unbounded list.

## 2026-12-09: the page merges a buttons Control's sources into one record

**What:** a `.buttons` Control's record is one source's snapshot of every button (`wb-ui`'s `KeyState`, `controls_hold::Held` and
`devices::gamepad_records` each spell every field), so the run's log holds the last source's word: a pads record releasing `latch`
while a key holds `tap` says `tap: false`, and the `step` reads `tap` up though the key still holds it. The page's own answer is
right since leaf 1D6wCS ([by source](2026-12-09-button-holders-by-source.md)): each button is held by a source, and it is on while
any source holds it. What is left is the record sent: merge the sources' state (the three states the page already keeps) into one
record, and send it when the union changes.

**Parked:** the merge is a change to what the run receives, which touches the log, `Named`, the branch machinery and wb-core's
`Held`, not one crate's hold table; and the only thing wrong today is a workbench with two sources on one buttons Control at once
(a keyboard and a gamepad), which no founding example has. **Un-park:** a workbench played by two sources on one Control at once
(a piano on keys and a pad), or a `step` whose `bool` field is read as a state rather than an edge.

## 2026-12-09: Chapter 3, native-feeling apps

**What.** Ben, 2026-12-09: once Chapter 2's native compilation lands, the next chapter enables native-feeling apps, perhaps by a more comprehensive UI definition, or a separate App UI DSL that maps cleanly to SwiftUI and other platforms. The open choice (main thread's framing): grow VIEWS.md with semantic nodes (list, navigation, form, toggle) that render natively and on the page, or a separate app UI language beside the workbench's views. Controls are already semantic (`.toggle`, `.number`, `.choice`, `.file`), which may be the seed. Each shape is dogfooded with non-game apps against two drafts, and names a platform beyond SwiftUI it must map to.

**Why parked.** It needs native compilation (Chapter 2 stages 3 and 4) and a native window (stage 6) first.

**What would un-park it.** Stage 4's C export shipping; stage 6's design should read this entry, since its native window shows whether drawing Bench's own views is enough.

## 2026-12-09: scaling and placing an image node

`image(<w>, <h>, <rgba>)` draws at its own size, scaled down to fit and never up (VIEWS.md `[image.draw]`); a view that wants a 160 by 144 emulator frame at 3x must repeat each pixel in the Program, and an image has no rectangle in a frame's units, no `key`, `title` or gestures. **Why parked:** the first leaf served three pictures (a 256 by 256 heat map, a filter's output, an emulator's frame) with the plain case, and a scale attribute is a design question (an `Attrs` argument, as `surface` takes, against a `scale:` of the case) best asked of a real workbench. **Un-park when** a workbench draws an image at another size than its pixels, or must put one in a frame; then give `image` an `attrs` the way `surface` has (`x`, `y`, `width`, `height`, `key`, `title`) and a CSS size.

## 2026-12-10: native libraries a workbench cannot reimplement (ffmpeg and the like)

A Program never links a library. It reaches one through a host **call** whose result is logged (converge agreement 2: keyed by function, provider version and arguments), large outputs as a `Blob`, so a replay reads the log and needs no library. Each place provides the call in its own way: the browser's own APIs in the page (WebCodecs for video), a native function in the C platform layer for `wb` and the C export, a simulator headless. **Ruling (Ben, 2026-12-10):** for now these are kit-curated capabilities, each added by us with a page path, a native path and a simulator. Later, a workbench may supply its own native provider, **declaratively**: it declares that it gains host capabilities and/or a platform, the same way the host details are declared, and a place that cannot offer them refuses up front as it refuses any missing capability. Package code stays pure Bench (the no-escape-hatch ruling); foreign code compiled to wasm in the page stays out. **Why parked:** no workbench needs one yet; video is stage 6 at the earliest. **Un-park when** a workbench needs a library the kit does not curate, or stage 6 designs video: design the declaration then.

## 2026-12-11: telling a key's click from a pointer's after an Escape mid-drag

Since `4d99223c`, Escape cancels a held drag in the page; a release back over the handle then counts as a click, because the core takes every click as a pointer's and `wb_abi::Event` carries no click count. **Why parked (Ben, 2026-12-11):** Escape is not observable in Safari, so the gesture is not worth engineering further. **Un-park when** a person hits the stray click, or a click's source is needed for another reason.

## 2026-12-11 An offline audio verb (`wb audio render`)

What: a verb that drives a real `.audio` Program headless for N seconds into a WAV, so a render reuses a page's instrument instead of a rewrite. Why parked: it is a design fork (what stands in for the clock and ring, where note events come from; stage 2's fixture verbs might supply them), and the rerun's fm-render legs wrote a WAV in Bench at difficulty 2; Ben chose a `wav` package first (2026-12-11, project/2026-12-11-stage-3-dogfood-findings.md item (f)). What would un-park it: someone wants to render an instrument they already built on a page.

## 2026-12-12: the page loads a native `wb-run-record` (leaf `h0Lwd8`)

What: a page-core entry (and a drop or load gesture) that takes a `wb-run-record` file, so a record a C export wrote replays in the page. Today a native record replays through `wb bench play --replay` on tree, wasm and c (the verb layer the page links); `wb-wasm` has `live_record` (writes) and no loader, and `play log=` of a native habit log left the page at T=0 (**cause found 2026-12-12 and fixed: not pacing and not the native record: recovery replay opened its run with empty package sources, so any Program that `use`s a file package never replayed, the page's own logs included; `onOW3d`**). **Why parked (Ben, 2026-12-12):** the test is whether it helps the agent debug runtime environments and check correctness. It does not: the headless replay already compares the end hash and every checkpoint on three engines, in a test or a loop, and a page adds only drawing, which a record does not exercise; browser-only differences are `tPzlDR`'s. A person-facing "load a run log" is not how most apps work and nobody has asked. **Un-park when** a person needs to watch a device's or a field report's run in the page (stage 5's ESP32 is the likely first case), or when the page's replay and the headless one are seen to disagree. The stage 4 dogfood criterion `Djs`'s page load is met by a one-off check, not a feature.

## 2026-12-12: conformance on browsers beyond WebKit and Chromium (Firefox, iOS Safari, a real artifact iframe)

What: running the host conformance suite (`tPzlDR`, [the survey](2026-12-12-host-conformance-survey.md)) on Firefox, on iOS Safari and inside a Claude artifact's sandboxed iframe. **Why parked (Ben's lens, 2026-12-12: does it help the agent debug or check correctness?):** the agent cannot drive them here: Firefox is not installed, iOS Safari needs a device and an artifact iframe cannot be opened by a script (the artifact probe, [findings](2026-12-08-claude-ai-probe-findings.md), was run by hand). The suite's engine interface keeps a third engine to one function. **Un-park when** a defect is reported on one of them that sleepy and Chromium do not show, or a driver for it exists for another reason.

## 2026-12-12: audio device layer (latency, underruns under load, the real sound card)

What: a conformance check of how the page's audio ring behaves under machine load and against a physical output (latency, underrun counts, glitches). **Why parked:** it does not help an agent check correctness: `scripts/page-cadence` already measures the pull cadence and underruns on demand, and a headless browser has no sound card to hold the result against, so a pass would be a claim about nothing. The audio conformance leaf covers what is checkable: the samples the worklet plays equal the blocks the core made. **Un-park when** a person reports crackle that the cadence probe does not reproduce, or a headless capture of a real output device becomes possible.

## 2026-12-14: the rest of Unicode, and locale-honest formats

Normalization, grapheme clusters, display width, accent-aware sort, full and locale case mapping, `\p{…}` classes, word segmentation, locale number and date formats. Parked: Ben ruled text stays small (2026-12-14, [the stage 5 plan](2026-12-12-stage-5-text-calls-plan.md)); Unicode alone is many times the size of the project. Un-park, one feature at a time, when a real Program cannot be written without it; for a locale's answer, the shape to try first is a host call.

## 2026-12-14: what the first ESP32 platform leaves out

A store for `persist` fields (NVS), files given to a Program, `Decode`/`Encode`, a composed workbench, a wall clock of the device's own, sensors beyond one temperature reading, Wi-Fi. Parked: none of them helps an agent debug the runtime or check correctness, the test of [the ESP32 platform plan](2026-12-14-esp32-platform-plan.md); the screen and touch are a decision leaf there, not this entry. Un-park, one at a time, when a real workbench cannot run on a device without it.

## 2026-12-14: a C record does not say it was cut short by the run's buffer

A `memory` trap now writes no `stopped`, because a replay has no buffer to fill and would diverge (leaf `YafZPz`). The caller gets `WB_TRAPPED`, but the record alone looks like a run that ended there, and the format has no field for the reason. Un-park if a record from a device is read without its console log and the missing reason misleads.

## 2026-12-15: chapter 2 stage 7, devices and streams

MIDI out, the microphone as a stream (`max` is the credit, `last <n>` for a source that cannot pause) and location, on a native platform. Stage 7 of the converge table; its dogfood is a sequencer driving an external synth (examples/sequencer-studio is the natural first user). Parked: the page already plays audio and stage 0 probed Web MIDI and `getUserMedia`; a native device platform needs stage 6's window platform first, and no workbench asks for it yet. Un-park when sequencer-studio (or a workbench like it) must drive a real synth, or stage 6 ships and wants a microphone.

## 2026-12-15: chapter 2 stage 8, network and others

> **Partly un-parked (Ben, 2026-12-21):** calls out (fetch, a model, a tool, a timer, approval) are live work under `2LFMpF`, and a little server in Bench is wanted later (a design leaf there). **What stays parked here is other people:** `room`, a shared `db`, a synced store ([the ruling](2026-12-18-network-and-agent-workflows-design.md), section 9).

> **Requirement (Ben, 2026-12-18):** any network-oriented persistence (a shared `db`, `room`, a synced store) needs a conflict story before it is designed or built: what two writers get, what a replay does with other people's writes (they arrive as logged inputs in an order no one controls), and what the host guarantees on a concurrent write (unprobed: [the stage 8 design](2026-12-18-network-and-agent-workflows-design.md) section 10). No design now; the first step is a probe of the artifact `db` and `room`. Per-person `host.store` is safe today because one person is its only writer (last write wins, `[host.store-places]`).

`fetch` where the host allows it, `room`, a shared `db`, `sample`, `mcp`. Stage 8 of the converge table; its dogfood is a shared whiteboard in an artifact. Parked: network inside an artifact is limited by the host, not the kit, nothing in the examples needs it, and it wants its own design pass (the capability set from stage 2 is the base). Un-park when a workbench needs to talk to another person's page or a service.

## 2026-12-16: macOS export, two quit edge cases and a dead workaround

A review found that a save requested while the Open panel is up leaves a Quit hung with no dialog showing (forced from code; a person would need Save on a large picture, then Command-O), and that SIGHUP (closing the launching terminal) kills the app with an empty record. `applicationShouldTerminate:` also still cancels an attached sheet, which the 2026-12-16 ruling (a save dialog blocking Quit is correct) makes unnecessary. Parked: Ben, quitting is not a complicated problem. Un-park when someone hits either one, or when `platform_macos.m`'s quit path is next edited.

## 2026-12-17: extension seams for packages (an open `Step` union, a wrap hook, a visibility between `pub` and `export`)

What it is: three agents asked to extend the carried CAD package (a point and ray query, a torus step, mirror and array steps) all edited it in place for the new steps, and two of three for the query; the language gave them no way to add a case to another package's union (E001), wrap a function (no mechanism), reach a `pub` item (A005) or declare a `pub language` outside the builder's package (A067). Their wishes: open unions or a shape registry, a `wrap` hook, `Solid.from(material:, steps:)`, a visibility level between `pub` and `export`. Evidence: [the extension note](2026-12-17-package-extension-dream-code.md).

Why parked (Ben, 2026-12-17): packages are treated as freely writable, with origin, license and hash handled by leaf `uU1Bpx`. An open union also removes the exhaustive `match` (A022) that made the in-place edits safe and guided, and a registry or wrap hook of function values cannot lower to the GPU or C backends, which lower a closed list.

What would un-park it: an agent or a person needing an extension they cannot make by editing (a delivered or locked package, or a license that forbids modifying it), or the same edit to a closed union recurring across unrelated packages. The question to bring then is how an extensible shape table can coexist with closed-list backends (a Fable-high design review was offered, not run).

## 2026-12-18: reaction-diffusion and other history-reading shaders (a surface that reads its own previous frame)

**What:** a `gpu` surface whose picture depends on the previous frame's output (reaction-diffusion, a fluid step), not on a mean of independent passes. **Why parked:** the GPU textures and accumulation design ([the design](2026-12-18-gpu-textures-and-accumulation-design.md), option O3) defines accumulation as a derived output over passes 0 to n-1, so history is not Program state; O4 would add it at the cost of pacing the GPU to the clock and a whole-log reference. **What would un-park it:** a workbench that needs a surface to read its own last frame. Ben has not ruled on the design yet (section 11).

## 2026-12-21: from the stage 8 design (outside text as a type, sequential syntax, larger stores, MCP both ways)

Filed with [the stage 8 ruling](2026-12-18-network-and-agent-workflows-design.md); each has its own trigger.

- **Outside text as a tracked type (T2).** Why parked: a language feature of unknown size. Un-park on a leak the guards at the sinks miss, or when a leg of stage 8 slice 5 lets outside text choose where a write goes (Ben, 2026-12-21: not now; [the paper dogfood](2026-12-21-stage-8a-paper-dogfood-findings.md) found all four legs saying it would have caught no bug, though none wrote code with it).
- **Sequential syntax rewritten to a state machine (F3).** Why parked (Ben, 2026-12-21: not now): three of four paper legs would rather write it, all four would rather review the state machine, and none could say what a reload does to it. Un-park on slice 5's legs, shown both styles before they build.
- **A store past 64 KiB for a workflow's archive.** Un-park when an assistant's memory does not fit.
- **A workbench offered as a tool to an outside agent** (an MCP server over `wb run`'s verbs). Un-park when asked for; read the server design first.
- **A native MCP client for `wb job`.** Un-park when a workflow outside an artifact needs a tool.

## 2026-12-21: numeric packages `solve` and `curves`, a matrix type and an array type

What: `solve` (dense solves, least squares, root bracketing, quadrature) and `curves` (Catmull-Rom, Bezier, table lookup), slices 4 and 5 of [the numeric toolkit](2026-12-21-numeric-toolkit-design.md). Why parked (Ben, 2026-12-21): `space`, `march` and `chance` come first. Un-park when their dogfood, or a trial task, writes one of these by hand.

A matrix type or operators on records: decided against for now. Un-park if a dogfood leg composes matrices in the wrong order, or nests three or more calls where a paper writes one product. An array type like numpy's: un-park on a task whose data passes what lists hold within the step budget.

## 2026-12-21: the core pads a spilled GPU list to its max on every frame

What: `uniform_words` in the page's core still builds words for a captured list's full `max` each frame (and does it twice, for the words and for the texels), although since `2c92ef3b` only the rows the count needs are sent and uploaded. For a max of 100,000 `f32` that is about 400 KB built per frame for a list of 10. Why parked: nothing has measured it as slow, and the draw and upload, which were the larger cost, are fixed. Un-park when a profile of a page with a large `max` shows it, or when `crates/wb-ui/src/surface.rs` is next opened for speed.

## 2026-12-22: a parallel map over pure functions (several CPU cores)

What: a way to run one pure function over many items on several cores, for sweeps and offline renders. A Program's run uses one core today; `gpu` functions cover per-pixel work only. Bench has no shared mutable state, so the items cannot race; what needs a rule is which trap is reported when several items trap, and how the step and cell budgets are shared, so that the answer is the same on every engine and any number of cores. Why parked: no workbench or trial task has been too slow for lack of it, and `--engine c` is the first thing to try. Un-park when a real sweep or render is still too slow on `--engine c`.

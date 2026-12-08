# Plan: one Rust core, and the JavaScript kit's retirement

*2026-12-04, session 45, by rustplan for the main thread. Implements Ben's ruling of the same day, [*One Rust core*](2026-11-23-delivery-decisions.md) (the last entry). Inputs: [the Rust/wasm spike](2026-12-04-rust-wasm-spike-findings.md), [the lowering spike](2026-12-04-bench-lowering-spike.md), [the native-definitions design](2026-12-04-bench-native-definitions-design.md), [the stage 1 plan](2026-12-04-bench-stage1-plan.md) and the READMEs of every `kit/` module. A design doc; nothing here is built.*

## The goal

Everything the system needs lives in one Rust codebase, built two ways from the same libraries: **one wasm module** the page loads, and **one native executable, `wb`**, for the terminal. The web app shrinks to a thin JavaScript layer that wires the DOM and web APIs to the core and decides nothing. Packages are written in [Bench](../kit/bench/LANGUAGE.md). The JavaScript DSL (packages as JS builders that kit/parse reads through `String(fn)`) and the JS kit built around it retire. They are not translated. The founding and gallery workbenches are rewritten in Bench.

Done when the gallery artifact is the Rust page running Bench workbenches, `wb` is the Rust binary, and `kit/`, `scripts/wb` and the JS gallery packages are deleted.

**Served beyond the founding examples** (DMG, fields, data): Lens Bench (numeric, view-heavy) is the first workbench end to end. The PEG playground (strings, recursive unions) and the FM synth (audio, events) are the next contracts. Every leaf below names which of them it must serve.

## What the kit holds today, sorted

Each JS module is a **need** (the function must exist in Rust, and the module is its behavioral reference until it retires), **replaced** (Bench's own design covers the function differently), or **retired** (the JavaScript path needed it, and nothing does after). Sizes are JS lines without tests.

| Module (lines) | Verdict | In Rust, by function | Reference while both exist |
|---|---|---|---|
| bench (1,647) | need | lexer, parser, diagnostics shape | the JS parser: goldens, tree for tree |
| define (11,644) | replaced | builders, names, labeled args, ranges, `language` hooks, ports, files, `Param` (design §2); call sites come from spans, never from a run-time stack | none: the design doc and the stage 2 spec |
| parse (1,927), lower (4,549) | retired | (JS lambdas read through `String(fn)`) | — |
| ir (1,954), interp (752), query (225) | replaced | Bench IR, its interpreter and queries ([lowering spike](2026-12-04-bench-lowering-spike.md)); `Span`, `Trap`, budgets and `Need` carry over as designs | kit/ir's trap and budget shapes |
| emit/js (part of emit 952) | retired | CPU code runs inside the wasm (interpreted, then compiled: spike `cpu-speed`) | — |
| lir (1,101), emit/glsl | need | Bench IR's GPU subset to the LIR to GLSL ES 3.00 | kit/lir, kit/emit/glsl, kit/harness's tolerance figures |
| harness (1,251), debugger (637) | need | interpreter against GPU readback; step trace of one pixel or one call | their READMEs and cases |
| dialects (1,559) | replaced | fields, data and DMG rewritten as Bench packages | their examples' observable outputs |
| seam (668), build (470) | need | structural seam compare and frame math; content keys, revisions, build events (sha256) | their tests' cases, as goldens |
| run (3,805) | need | scheduler, clocks, events, ports, replay and hashes, later history | its README's invariants; seeded runs |
| workbench (2,493) | need, re-expressed | the composition check over a workbench written in Bench (design stage 4) | its codes and composed record |
| package (1,574) | need, narrowed | manifest, files map, content hashes, bundles; no JS module loading | its manifest rules |
| core (2,044) | need | texts and history, diagnostics, test results, the session, the timeline | its invariants |
| page (8,006 with host) | need, split | decisions (dock model, Controls, Grips, key routing, the run on frames) in Rust; DOM wiring in the thin layer | host behavior, screenshots |
| view (2,769), panel (2,717) | need | the view protocol (gestures, frame rule, update in place), the panel solver, the render check, which judges send values by type and range, never by rebuilding the workbench per value | their READMEs and checks |
| wb (2,020) | need | the verbs as a library under both the CLI and the agent | `scripts/wb` output rows |
| agent (1,042) | need | prompt, request state, undo; the tool per decision `agent-tool` | its invariants |
| zip (80) | need | store-only zip writer | its byte-level tests |

The two parked hot spots must not come back: the render check judges a view's send values from their declared types and ranges (and caches by text and value when it must run), and a builder call's site is the span the checker already holds.

## Architecture

### The workspace

A Cargo workspace at the repository root (`Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml` pinning the toolchain and the `wasm32-unknown-unknown` target), crates under `crates/`, the thin layer under `web/`. Each crate is a library with a README in the house shape (API, invariants, codes, Traps), made when its first leaf lands:

| Crate | Concern |
|---|---|
| `wb-base` | `Span` and the UTF-16 offset map, the diagnostic shape (`code, severity, message, tip, range, loc, edits`), the code registry, an insertion-ordered map, canonical JSON write and read, sha256, a seeded RNG |
| `bench-syntax` | lexer, parser, a typed AST in an arena |
| `bench-check` | names, types, flow, modules (stage 2); the checked tree |
| `bench-eval` | the reference interpreter over the checked tree; build-time evaluation (its values, traps, budgets and primitives are `bench-rt`'s) |
| `bench-math` | Bench's own math, ported from V8's fdlibm, so native and wasm agree bit for bit (the JS references within a tolerance: Ben, 2026-12-04, session 47) |
| `bench-rt` | *(Added 2026-12-04, session 47, by [the IR design](2026-12-04-bench-ir-design.md).)* The run-time value, traps, budgets, every core primitive and the two value encodings, shared by bench-eval and the IR interpreter. *(Landed 2026-12-04, leaf 9AFXVg: bench-eval moved onto it; `Engine`, the canonical binary form and the JSON form are in.)* |
| `bench-ir` | Bench IR: lowering, verifier, printer, interpreter with a trace hook (the debugger reads it) *(Landed 2026-12-04, leaf C78yWx: the interned type table, the node arenas, the printer and the verifier; lowering and the interpreter follow.)* |
| `bench-gpu` | the LIR and the GLSL emitter *(Closed 2026-12-07, leaf `4Czla0`: GPU LIR, lowering, proof-backed trap refusals, verifier, GLSL ES 3.00 emitter with line map and uniform table, the parity comparison; findings: [the close findings](2026-12-07-bench-gpu-close-findings.md))* |
| `wb-package` | manifests, file maps, hashes, bundles, zip |
| `wb-run` | the scheduler, seams and frames, build keys *(First pass landed 2026-12-05, leaf DlGHRP: one Program's run, its clock, ports, params, seeded `Rng` and `Time`, the run log and replay by state hashes, natively and in wasm; the timeline, seams and build keys follow.)* |
| `wb-workbench` | the composition check |
| `wb-ui` | the node vocabulary, DOM patches, gestures, Controls, Grips, the panel solver, the render check |
| `wb-core` | texts, history, diagnostics, tests, the session, the timeline, the page chrome's model |
| `wb-agent` | prompt, requests, undo |
| `wb-commands` | every `wb` verb as a function: input in, rows and an exit code out |
| `wb-abi` | the boundary: messages in, output frames out, panic capture; generates `web/abi.js` |
| `wb-wasm` (cdylib), `wb-cli` (bin `wb`) | the two thin executables: exports and argv, nothing else |

`wb-wasm` and `wb-cli` wire; they hold no decision. Anything `wb-cli` does beyond reading argv and files and printing is a bug in it, and the same for `wb-wasm` beyond exports.

### The boundary

From the spike: **whole pipelines run inside the wasm; only flat values cross.**

- **In:** source text as UTF-16 code units (copied in from the DOM's strings), text edits as a range and its replacement, events (key, pointer with the target node's id, timer, a view's gesture), fetched bytes, and the model's replies.
- **Out:** one output frame per call, read by the thin layer from wasm memory. It holds DOM patches (create, set attribute, set text, move, remove, by node id), diagnostics with UTF-16 ranges, GPU jobs (shader source, uniform values, draw), pixel buffers, audio buffers, requests to the host (fetch, store, sample, download), and a panic message if there was one.
- **Trees never cross as objects.** The page chrome and every view are DOM patches the core computes; the thin layer applies them.
- **One definition.** The frame's layout is defined once in `wb-abi`, and `web/abi.js` (the decoder) is generated from it; a test fails when the committed file is stale. This is the house rule on one struct across a serialization seam.
- **Text.** Inside the core, source is UTF-8 `String`; it is decoded from UTF-16 on the way in, where a lone surrogate becomes a diagnostic, and every range is mapped back to UTF-16 on the way out, in `wb-abi`. The editor and the CLI speak UTF-16 columns, as the JS kit does. (The spike parsed `&[u16]` directly; its lone-surrogate mismatch is the reason to decode once at the edge.)

### The thin layer

`web/` holds: `boot.js` (instantiate the wasm, sibling or inline), `dom.js` (apply patches; forward events by node id), `text-input.js` (the editor's textarea: forward edits and selection; draw the highlight spans the core sends), `gpu.js` (compile, set uniforms, draw, read back, as told), `audio.js`, `host.js` (fetch, storage, `claude.use("sample")`, `downloads`), `abi.js` (generated), `index.html` and `host.css`. Its rule: **every branch in it is about the browser, never about the workbench.** A review greps for workbench words in `web/` and refuses them. The page chrome (dock, panels, diagnostics list, timeline, editor bar) is computed in Rust as nodes, like a view; only its stylesheet is static.

### Views and the GPU

"The view is the web" stands: the host is a browser and the thin layer draws what the core decides. "No lasting JavaScript escape hatch" stands and is completed: a renderer is computation, so a view's render is Bench, returning nodes the core turns into patches (decision `view-vocab`). A JS custom element stays the one loud exception, as AGENTS.md rules. GPU work is Bench `gpu` lambdas lowered through Bench IR to GLSL ES 3.00 in Rust; JS only submits. WGSL waits until a workbench needs compute or storage buffers (then a WGSL emitter beside GLSL, from the same LIR).

### Rules that bind every leaf

| Rule | Why |
|---|---|
| Zero crates unless Ben approves one (`crates`) | the house rule on dependencies; the spikes showed zero-crate builds compile in about a second |
| Nothing observable depends on std's `HashMap` order; use `wb-base`'s ordered map or `BTreeMap` | Bench maps are insertion-ordered, and replay hashes must not vary by run |
| No float result from std's `sin`, `exp`, `pow`, `hypot`: call `bench-math` | std's math differs between native and wasm (and libm's `hypot` differs from V8's) |
| A panic is a bug: the core never panics on any input; fuzz tests say so | a wasm panic aborts the instance, and the page must restart it |
| Logic is tested natively; wasm-only tests cover the boundary alone | native tests are faster and debuggable; the boundary is where wasm differs |
| TDD, red first: a new test fails by assertion against a stub (`todo!()` or a wrong value), not by not compiling | a compile error tests nothing |
| A ported behavior is tested against goldens the JS reference wrote | parity without running Node inside `cargo test` (below) |
| Diagnostics keep their codes where the meaning carries over; new codes go in `wb-base`'s registry | agents and docs cite codes |

## Testing and tooling

**The Rust gate** joins the pre-commit hook beside today's (decision `crates`): `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, a release wasm build of `wb-wasm` with its gzipped size checked against `crates/wb-wasm/SIZE` (fails more than 10% over), and `node --test web/` for the thin layer and one boundary smoke test that loads the built wasm. `npm run typecheck` and `npm test` stay until the JS kit is deleted, and shrink as modules go. Slow Rust tests are `#[ignore = "prerelease"]`, run by `npm run test:prerelease` beside the JS ones.

**The budget.** Today: 30 s for `npm test`. Proposed: the same 30 s for the Rust tests' run time on a warm build, with build time measured and reported apart; the hook warns past 30 s for each half. Clean builds should stay small with zero crates (the parser spike: 1.1 s clean release; a whole core of perhaps 60,000 to 100,000 lines is estimated at 20 to 60 s debug and 40 to 120 s release with LTO; to be measured by `scaffold`). LTO only for publish builds; a `wasm-dev` profile without it for the gate.

**Parity while both exist.** A script, `scripts/parity/`, runs a JS reference over a corpus and writes JSON goldens under `crates/<crate>/tests/golden/`; Rust tests read them. The goldens are committed; regenerating them is a deliberate act with a diff to read. When the JS reference retires, its goldens stay as fixtures. For the parser the corpus is the trial legs, the test inputs and the seeded mutation fuzz the spike used (all 426 inputs plus mutants). For the examples, parity is the observable output on seeded scripted runs: text, value outputs and normalized view markup, not byte-equal state hashes, because the Bench rewrites choose their own state.

**The CLI** is exercised by integration tests that run the built binary on fixture files and check stdout rows and exit codes (the house table in `project/agents/cli-design.md`).

**Worktrees.** One target directory per worktree, not a shared `CARGO_TARGET_DIR`: cargo locks a target directory for the length of a build, so parallel agents sharing one wait on each other, and with zero crates a clean build is cheap. `scaffold` measures a clean build in a fresh worktree; if it passes 90 s, revisit (a shared directory with dispatch that staggers builds, or `sccache`, which is a tool Ben would approve). Fan-outs of more than three building agents set `CARGO_BUILD_JOBS` so they do not starve each other. Stale worktrees each hold a target directory: delete them at integration.

## Artifact delivery

Today a workbench is a prebuilt wrapper HTML and up to 487 sibling files (the gallery, against a 511-file cap). After: `index.html`, `core.wasm`, the handful of `web/` files, and each workbench's `.bench` sources and assets: tens of files, not hundreds.

- **Published:** a sibling `core.wasm` loaded with `instantiateStreaming` (the spike's check page showed all three ways work in an artifact).
- **Downloaded:** one self-contained HTML with the wasm inlined as base64 and the sources as text, which works from `file://` (delivery decisions: "Artifacts must survive download"). `wb bundle` builds it in the terminal, and the page builds the same file from the bytes it already holds, with the same Rust code.
- **Size.** The parser alone was 95 KB gzipped (71 KB at `opt-level=z`), against 16 KB of JS. Proposed budget: **1 MB gzipped for the whole core**, checked in the gate from the first slice, with per-crate `opt-level = "z"` for cold crates (chrome, agent, commands) and speed for hot ones (eval, IR, run). Ben rules if the slice's projection says the budget will not hold.

  > **Ruled 2026-12-06 (Ben, session 54): no size constraint for now.** The compiled engine took the core from 499,429 to 1,126,041 bytes gzipped, past the 1 MB budget. Ben: "The size is okay; let's not constrain ourselves at this point. We can always find ways to optimize in the future, or we just accept that this face-meltingly good system is 2MB or whatever." `crates/wb-wasm/SIZE` stays as a tripwire for unexpected jumps (more than 10% over fails), not a budget; trimming is future work, not a gate.
  >
  > **Ruled again 2026-12-06 (Ben, session 59):** the live views took the core from 1,224,180 to 1,876,884 bytes gzipped (+53%: wb-ui, wb-run and the render check now link into both instances). Ben: still a reasonable size; keep it as one module, keep working to bring the size down, and revisit (for example by splitting the editor core's instance from the run worker's) if it cannot be contained and grows much beyond 2 MB.
  > **Ben, 2026-12-04 (session 47):** 1 to 2 MB gzipped for the whole bundle is an easy yes; keep it as small as possible. The page slice measured 367 KB for about 22,000 lines, projecting to about 1.65 MB at 100,000 (`project/2026-12-04-page-slice-findings.md`).

  > **Ben, 2026-12-04 (session 48): the page's engine is the IR interpreter with heap frames** (an explicit frame stack, no host recursion), so it holds the full depth budget in any browser and can pause, step and yield. Wasm compilation comes later and need not be real-time: it can run ahead of time (at publish or export), not while the person types. Measured the same day with `?trace` on a 10,000-line file (174,505 characters, `target/page-slice/long10k.html`, Safari): event to DOM 14 / 16 ms (median / p95), wasm call 4 / 5 ms, worker to page 8 / 10 ms, apply frame 2 / 2 ms; under the 37 ms key-trip budget.

## Order, and why

1. **Foundations** (`scaffold`, `crates`). The workspace, `wb-base`, the gate and the toolchain policy, so every later leaf lands under the same rules.
2. **Bench's core in Rust** (stage 1 moved over): syntax with the JS parser as oracle, then the checker in two leaves, the interpreter, math, the three ports and a blind leg against the real checker through the native `wb`. This is the language everything else is written in, and it has a JS oracle only at the parser.
3. **The first page slice** (`slice`), as soon as the interpreter runs: a Bench file edited in the page's textarea, checked and run inside the wasm, with diagnostics inline and the result of a chosen function shown by its type (text, a table of records, a plot of a list of `vec2`). It proves the boundary, the thin layer, the text model, the build, both delivery forms and the size, on Lens Bench's tracer. It needs no stage 2. Spikes `worker` and `editor` run beside the core work and feed it.
4. **Bench modules** (stage 2) and **Bench IR**: the stage 2 spec, the module checker, build-time evaluation, the package format, then a blind leg writing a package (one non-game leg). IR design and lowering run in parallel, since the interpreter serves until the IR is needed for speed and the GPU.
5. **The run and the workbench**: the scheduler and the composition check, with workbench files in Bench (design stage 4). Ordered before views because a view reads a running part's snapshot.
6. **Views and the page** (design stage 3): the view vocabulary (after Ben's `view-vocab` ruling and a dogfood), the panel solver, the render check, Controls and Grips, then the Core, the chrome, the timeline and the debugger. The page reaches the first workbench: **Lens Bench**, end to end.
7. **The agent**, once a workbench runs in the page (needs `agent-tool`).
8. **GPU and compiled CPU**: the GLSL path for `gpu` lambdas (for fields), and compiled CPU code if spike `cpu-speed` says the interpreter is too slow (for the FM synth's samples).
9. **The examples**, in the order Bench can express them (below), then **the retirement**: delete the JS kit, `scripts/wb`, the JS gallery and `spike/rust/`.

**What Bench must express before each rewrite:** Lens Bench needs stage 2 (builders, names, `language` hooks, `Param`), views and Grips. Fields needs a `gpu` slot type and the GLSL path. The FM synth needs Event ports and union-merged inputs (design §2.10), audio buffers out and, likely, compiled CPU. Data needs names that carry types (`name <Name><T in …>`, design §2.8 rule 6), the hardest part of stage 2. The playground needs nothing beyond stage 2 (strings, recursive unions, maps). DMG, the largest, needs Events, entities as records in state, and the timeline; it goes last.

## What retires when

| Retires | When (leaf) |
|---|---|
| `spike/rust/` | the Rust parser and tracer port pass their parity (`syntax`, `ports-eval`) |
| `kit/bench` JS parser and its tests | the Rust checker passes the corpus and the goldens are frozen (`ports-eval`) |
| the partial JS checker worktree | after `check-types` takes its test cases |
| the old gallery artifact | the Rust gallery republishes at the same URL (`examples-rest`) |
| everything else in `kit/`, `scripts/wb`, the JS packages in `examples/` | one deletion when the last rewrite lands (`retire`): the JS page runs the JS gallery until then, so no module can go earlier without breaking it; no new feature goes into the JS kit in the meantime |

## Bench stage 1 (`8DjqPl`), replanned

The Rust pipeline **starts from the spike's parser** (tree parity already shown) but rebuilds its tree as a typed AST in an arena, which the spike names as the real design, and builds the checker in Rust directly. The JS parser is the oracle through goldens. There is no JS checker: the oracle for checking is LANGUAGE.md's rule ids, the corpus and the tests.

| Leaf | Now | Becomes |
|---|---|---|
| `DispwK` spec | done | stands: LANGUAGE.md is host-neutral |
| `RopLr9` parser | done | stands as the parity oracle until `ports-eval` |
| `1dS6eW` checker, types | open, claimed by check45 | cancel, superseded by `check-types` (Rust) |
| `t8mPEH` checker, flow | open | cancel, superseded by `check-flow` |
| `qRAS7D` interpreter | open | cancel, superseded by `interp` (with `wb bench` in the native CLI) |
| `tGGCIc` three ports | open | cancel, superseded by `ports-eval` |
| `w13zBP` blind leg | open | cancel, superseded by `blind-checker` |
| `hWhmFx` math library | open | cancel, superseded by `math`, which moves earlier: native and wasm must agree on bits from the first port |
| `66euya`, `2dW008` | done | stand: Bench's own IR is ruled |

**The partial JS checker** (`.claude/worktrees/agent-abfcac391eb93463e`, `kit/bench/check-*.js`, about 2,600 lines, untracked and unreviewed): not finished and not reviewed. Its use is as a quarry: its test files (`check-calls`, `check-names`, `check-numbers`, `check-values`, `check-tree`, `check-corpus`) hold cases that `check-types` translates into Rust tests (each checked against LANGUAGE.md, since nobody reviewed them), and `checked.d.ts` and `core-lib.js` are reading material for the checked tree and the prelude table. Then the worktree is deleted.

After import, the main thread cancels those six leaves with the mapping above, and adds a corrected-in-place note to the top of the stage 1 plan pointing here.

## Decisions this plan makes (passed over, and when the other would be right)

| Call | Passed over | When the other would be right |
|---|---|---|
| Workspace at the repo root, crates by concern under `crates/` | a `rust/` subfolder | if the JS kit were staying; it is not, so Rust is the project |
| Start from the spike's parser, rebuild its tree as a typed arena AST | port the JS parser afresh; keep the spike's JSON-shaped tree | afresh: never, parity is shown; JSON tree: never, the spike measured its cost |
| No JS checker; checking is held to the spec and tests | finish the JS checker as an oracle | if two independent checkers were wanted for differential testing |
| Goldens written by Node scripts, read by `cargo test` | run JS from Rust tests | never: it ties the Rust gate to Node |
| UTF-8 inside, UTF-16 at the edge, mapped in `wb-abi` | UTF-16 throughout, as the spike did | if editor-sized texts were large enough for the mapping to cost (not plausible) |
| The page chrome computed in Rust as nodes, like a view | chrome in JS; chrome written in Bench | JS: never (decisions in the adapter); Bench: once stage 3 views are mature, as dogfood |
| GLSL first, WGSL when a workbench needs compute | WGSL first | if WebGPU were needed for the first GPU workbench |
| Per-worktree target directories | one shared `CARGO_TARGET_DIR` | if clean builds pass 90 s (measured by `scaffold`) |
| Example parity by observable outputs | byte-equal state hashes | never: the rewrites own their state shapes |
| One deletion at the end for the JS kit | retire module by module | if the JS gallery were dropped before its rewrites |

## The leaves

Imported 2026-12-04 as its own root tree, `Osq4lu` (not under `q7rHHO`: it is now the project's main line of work). The tracker is the plan from here; change leaves with `job edit`.

> **Decided by the main thread at import:** the toolchain leaf (`crates`, `aYk7e0`) took its recommendations rather than waiting for Ben. Zero crates; the Rust gate as listed under *Testing and tooling*; a 30 s budget for warm Rust test run time, with build time reported apart; and a 1 MB gzipped budget for the core. These follow the house rules already in force, and none of them is a taste question. A crate that a later leaf finds unreasonable to write is still a question for Ben.

```yaml
tasks:
  - title: 'One Rust core: the kit in Rust, the JavaScript DSL retired'
    desc: |
      Ben ruled 2026-12-04 (project/2026-11-23-delivery-decisions.md, "One Rust core"): everything the system needs moves into one Rust codebase, built as one wasm module for the page and one native `wb` executable, with a thin JavaScript layer for the DOM and web APIs. The JavaScript DSL and the JS kit retire rather than being ported; packages are written in Bench (kit/bench/LANGUAGE.md). The plan, its architecture, rules and order: project/2026-12-04-rust-core-migration-plan.md. Done when the gallery is the Rust page running Bench workbenches and kit/, scripts/wb and the JS packages are deleted. Serves Lens Bench, the PEG playground and the FM synth beyond the founding examples.
    children:
      - title: 'Ben rules on the Rust toolchain policy: crates and the gate'
        ref: crates
        labels: [decision]
        desc: |
          Why: the house rule is to avoid dependencies and ask Ben before adding any, and the pre-commit gate and its 30 s budget are AGENTS.md rulings. Every Rust leaf builds under whatever this settles.

          What Ben decides. (1) Zero crates as the default (recommended; the spikes used none and built in about a second). Candidates weighed and not recommended now: wasm-bindgen (the boundary is a few raw exports and a generated decoder), naga (WGSL validation; revisit when WGSL lands), rustybuzz (text shaping; the browser measures text, and the CLI keeps the panel's monospace bound), sha2, a deflate crate and proptest (each small enough to write: sha256, store-only zip and PNG, a seeded fuzzer). (2) The Rust gate in the hook: cargo fmt --check, cargo clippy -D warnings, cargo test, the wasm build with a size check, node --test web/, beside npm test and typecheck until the JS kit goes. (3) The budget: 30 s of Rust test run time on a warm build, build time reported apart. (4) The 1 MB gzipped size budget for the whole core.

          Nothing builds until this closes; scaffold can start in parallel and adjust.
        criteria:
          - Ben's ruling on each of the four questions is recorded in project/2026-11-23-delivery-decisions.md
      - title: 'Rust foundations: the workspace, wb-base and the gate'
        ref: scaffold
        desc: |
          Why: every Rust leaf needs one workspace, one diagnostic shape and one gate. Laid first so the parallel leaves after it share them.

          What: a Cargo workspace at the repo root (Cargo.toml, rust-toolchain.toml pinning the toolchain and wasm32-unknown-unknown, crates/ for libraries, web/ for the thin layer later), target/ in .gitignore. The crate wb-base: Span with the UTF-8 to UTF-16 offset map; the diagnostic shape (code, severity, message, tip, range, loc, edits) and a code registry; an insertion-ordered map; canonical JSON writer and reader; sha256; a seeded RNG. The gate as the plan says (project/2026-12-04-rust-core-migration-plan.md, "Testing and tooling"), added to .githooks/pre-commit as Ben rules in the crates leaf; #[ignore = "prerelease"] tests run by npm run test:prerelease. scripts/parity/ with its first job (any small golden) so the pattern exists. Update AGENTS.md's Stack paragraph and project/README.md's worktree notes (target directory per worktree, CARGO_BUILD_JOBS on wide fan-outs).

          Measure and record in the leaf's note: a clean debug and release build of the workspace in a fresh worktree, and the warm hook's time. If a clean build passes 90 s, say so: the plan's per-worktree target directories get revisited.

          Already decided: zero crates unless the crates leaf says otherwise; nothing observable uses std HashMap order; sha256 is ours. Serves every workbench; no workbench vocabulary in wb-base.
        criteria:
          - cargo test, clippy and fmt pass in the hook, shown by a commit that ran it
          - wb-base's sha256 matches published test vectors and the JSON writer round-trips kit/build's canonical form, shown by tests
          - The clean-build and hook timings are recorded in a note
      - title: 'Bench in Rust: the core language parsed, checked and run'
        desc: |
          Bench stage 1, moved from the JS plan (container 8DjqPl, project/2026-12-04-bench-stage1-plan.md) into Rust. Its open leaves are canceled in favor of these. The JS parser in kit/bench is the parity oracle; there is no JS checker.
        children:
          - title: 'bench-syntax: the lexer and parser in Rust, held to the JS parser'
            ref: syntax
            blockedBy: [scaffold]
            desc: |
              Why: everything reads the syntax tree. The spike (spike/rust/bench-parse, its README) already ported the JS parser with tree parity on 426 inputs; this makes it the product.

              What: crates/bench-syntax from the spike's code, with its tree rebuilt as a typed AST in an arena (the spike's README names this as the real design; its tree was JSON-shaped) and source held as UTF-8 with spans mapped to UTF-16 by wb-base. Diagnostics keep the JS codes E001 to E021 and their messages. A test-only JSON dump of the tree in the JS parser's shape, compared against goldens that scripts/parity writes from kit/bench's parseBench over the corpus (scripts/bench-lang-trial/legs), the strings kit/bench's tests parse, and the spike's seeded mutation fuzz (seed 12345, 4,000 mutants). A lone surrogate in source is a diagnostic at the boundary, not a parser concern. Fuzz test: the parser never panics.

              Seams: wb-base. Do not touch kit/bench. When this lands, spike/rust/bench-parse is deleted.
            criteria:
              - Every golden matches the Rust parser's dump, shown by cargo test
              - The fuzz test runs 4,000 mutants with no panic
              - spike/rust/bench-parse is deleted
          - title: 'bench-check: names, declarations and types'
            ref: check-types
            blockedBy: [syntax]
            desc: |
              Why: the checker is what makes Bench Bench ("if the checker accepts a program, it runs"). This half needs no flow analysis and produces the checked tree the interpreter reads.

              What: crates/bench-check. Name resolution across a file and its use'd files (the core is a prelude: own declarations and imports shadow its names, core.<name> reaches them, a clash between two sources is refused until qualified or renamed with as); declarations in any order, mutually recursive; the number types with literals taking their place's type, no mixing, widening exact; strings, Char, lists with max, maps, sets, tuples, vectors, optionals, function types with fails, records, enums, recursive unions, aliases; a call on a value resolved by its first parameter; generic calls inferred in two phases as LANGUAGE.md decides; match exhaustiveness; the core library as a typed built-in table overloaded by first argument. Output: the checked tree, every expression typed and every call resolved. Each rule tested pass and refuse, citing its LANGUAGE.md id; codes in the crate's README.

              Already decided: no JS checker exists or will. The unreviewed JS attempt in .claude/worktrees/agent-abfcac391eb93463e is a quarry: translate the cases in its kit/bench/test/check-*.test.js into Rust tests, each checked against LANGUAGE.md first; read its checked.d.ts and core-lib.js for ideas only. Then the main thread deletes the worktree.

              Out of scope: narrowing, definite assignment, returns, inout, failure (check-flow). Serves optics and PEG: the corpus's optics and PEG files must check.
            criteria:
              - Each typing rule in LANGUAGE.md has a passing and a refusing test with its code
              - The corpus files that parse also check, or each refusal is listed with the rule broken
          - title: 'bench-check: flow'
            ref: check-flow
            blockedBy: [check-types]
            desc: |
              Why: the rest of the guarantee. Narrowing is how Bench opens optionals (no if let, Ben's ruling), and the inout and failure rules make a value language safe without references.

              What: narrowing of locals, parameters, field paths and map reads by != none and == none, through &&, else and early exits, ended by assignment; all-paths returns; definite assignment; inout marked at both ends, the caller's place a var or inout, the overlap rule; failure (try only in a function failing with the same type, fail as an expression of any type); lambdas read but never assign outer variables, and are not stored. Each rule tested pass and refuse with its LANGUAGE.md id.

              Seams: bench-check only.
            criteria:
              - Each flow rule in LANGUAGE.md has a passing and a refusing test
              - The corpus's refusals are each listed with the rule broken, none a checker bug
          - title: 'bench-math: Bench''s own math, the same bits everywhere'
            ref: math
            blockedBy: [scaffold]
            desc: |
              Why: LANGUAGE.md promises the same bits on every backend. Rust's std math differs between native and wasm, and the tracer spike matched JS only once hypot used V8's algorithm. Ported from V8's fdlibm, Bench's math agrees with native, wasm and the JS references at once, which is what lets the ports be held bit for bit.

              What: crates/bench-math with every math function LANGUAGE.md lists (sin, cos, exp, pow, hypot, …), ported from V8's ieee754 sources (fdlibm-derived; note their license in the README). Goldens from scripts/parity: V8's Math over a wide seeded sample, each function bit-exact. Nothing else in the workspace calls std's float math.
            criteria:
              - Every math function in LANGUAGE.md matches V8 bit for bit on its golden sample, natively and in a wasm build, shown by tests
          - title: 'bench-eval: the reference interpreter, and wb bench in the native CLI'
            ref: interp
            blockedBy: [check-flow, math]
            desc: |
              Why: the oracle every later backend is compared against, the build-time evaluator stage 2 needs, and the first runtime the page slice uses.

              What: crates/bench-eval over the checked tree: value semantics (copy on assignment; copy-on-write optional), integer overflow traps, wrapping and saturating operators, truncating /, % with the dividend's sign, f32 rounding, trapping conversions; strings by code point; printing a float as JavaScript's String does and {x:.n} as toFixed (ties away from zero on the exact value: Rust's own {:.n} rounds half to even, so this needs its own routine; -0.00 kept); the library functions; failure values; traps with a span and budgets for steps and depth (kit/ir's trap.js shape and DEFAULT_BUDGET); top-level lets computed once. Then crates/wb-commands and crates/wb-cli with `wb bench check <file>` and `wb bench run <file> <fn> [<json args>]`, following project/agents/cli-design.md, tested by running the binary.

              Serves optics (f64 bit exactness, inout) and PEG (recursive unions, maps, strings).
            criteria:
              - Each run-time rule in LANGUAGE.md has a test
              - wb bench check and wb bench run work on corpus files with the house exit codes, shown by CLI tests
          - title: 'Bench in Rust eval: three ports run and match their JavaScript originals'
            ref: ports-eval
            blockedBy: [interp]
            desc: |
              Why: the stage's definition of done. The trials ported real kit code to Bench on paper; this runs them.

              What: the best leg's port of each task (scripts/bench-lang-trial/task-optics.md from legs/round7/optics-sonnet; task-peg.md from legs/round5; task-calc.md from round3 or round4), fixed to LANGUAGE.md (the size of each fix is a finding), run by `wb bench run`, compared to goldens the JS originals write: optics bit for bit on at least 1,000 rays, the PEG runner's trees and failures, the calculator's results. Slow comparisons are prerelease tests. Findings in a dated doc in project/.

              When it closes: freeze the parser goldens, delete kit/bench's JS parser and tests, delete spike/rust/optics, and correct kit/bench's README to point at the crates.
            criteria:
              - The optics port matches the JS tracer bit for bit on at least 1,000 rays, shown by a test
              # Corrected 2026-12-04 (Ben, session 47): the JS version is not a perfect oracle for floating point. Against JS the port is held within a stated tolerance, each larger difference explained; bit-exactness is held Bench to Bench (native, wasm, later the IR interpreter). Leaf u4I3xT's criterion is reworded.
              - The PEG and calculator ports match their originals on their task files' cases
              - A findings doc lists every change each port needed
              - kit/bench's JS and spike/rust are deleted
          - title: 'Bench in Rust: a blind leg against the real checker'
            ref: blind-checker
            blockedBy: [ports-eval]
            desc: |
              Why: the dogfood ruling (AGENTS.md): fresh agents use it before stage 2 builds on it, and the checker's messages are the thing under test.

              What: task-optics.md again with a fresh Sonnet and a Haiku leg (never Opus), given LANGUAGE.md, the task, and a check.sh that runs the native `wb bench check`, told to iterate until it passes. Read their output by hand: which diagnostics misled them, which fixes were missing, how many runs. Fix the messages (TDD) and record it in a dated doc. Process: project/dogfooding.md.
            criteria:
              - Both legs' files pass wb bench check, or the findings say why not
              - A findings doc names each misleading diagnostic and its fix
      - title: 'Spike: the core off the main thread, in an artifact and from file://'
        ref: worker
        blockedBy: [scaffold]
        desc: |
          Why: the wasm runs whole pipelines (builds, checks, runs), and a long build on the main thread freezes the page; the house principle is async by default. A Web Worker solves it if artifacts and file:// allow one; otherwise the core must work in slices and yield.

          Question: in a published artifact and in a downloaded single file opened from file://, does a Worker start (from a sibling file, a blob URL, a data URL), and can it instantiate the wasm (sibling, inline bytes)? What does a message round trip cost against a direct call, for an output frame of typical size? Effort: one short session; throwaway code under spike/.

          What each answer changes: Worker everywhere: the core runs in it and the thin layer posts messages (the slice builds that way). Worker nowhere: the core gets a budgeted, resumable call (returns "more to do") and the thin layer schedules it. Mixed: both, chosen by a capability test in boot.js (the only branch allowed, being about the browser). Record in a dated doc.
        criteria:
          - A dated doc records each way tried, in an artifact and from file://, with the round-trip cost, and recommends one
      - title: 'Spike: the editor on DOM text with the text model in the wasm'
        ref: editor
        blockedBy: [syntax]
        desc: |
          Why: the editor is where people wait, and the rule is that the thin layer holds no decisions. The spike findings proposed that text input stays on DOM text (IME, selection, accessibility come free) while the wasm owns the text model and history. Unproven: latency, IME, undo grouping and highlighting through the boundary.

          Question: a textarea over a highlight layer, each input event sent as a UTF-16 range and replacement; the wasm applies it, reparses, and returns diagnostics and highlight spans. Measure keystroke-to-highlight on the optics file and a 10,000-line file; try IME composition (Japanese, emoji), undo grouping decided in the wasm (the textarea's own undo turned off), and a paste of 1 MB. Throwaway code under spike/, using bench-syntax.

          What each answer changes: under a frame on 10,000 lines: the slice builds it this way. Over: reparse incrementally, or debounce highlighting (decided in the core). IME broken: a contenteditable host or the browser's undo kept, which would be a decision for Ben. Record in a dated doc.
        criteria:
          - A dated doc gives keystroke-to-highlight times on both files, IME results and the undo approach, and recommends one
      - title: 'The first page slice: Bench in the page through the wasm'
        ref: slice
        blockedBy: [interp, worker, editor]
        desc: |
          Why: the first thing end to end in the page through one wasm and the thin layer. It proves the boundary, the text model, delivery and size before the big work builds on them, on Lens Bench's tracer (non-founding).

          What: crates/wb-abi (the output frame: DOM patches, diagnostics with UTF-16 ranges, host requests, panic message; defined once, with web/abi.js generated from it and a staleness test), crates/wb-wasm (exports only), web/ (boot.js, dom.js, text-input.js, host.js, abi.js, index.html, host.css), and enough of the page model in Rust to draw: an editor with a .bench file, diagnostics in place, a picker of the file's functions with no parameters, and the chosen function's result shown by its type (text for scalars and strings, a table for a list of records, an SVG plot for a list of vec2 or of pairs of numbers). The plot is generic, not optics code. Built as the worker spike recommends. A panic shows its message and restarts the core with the text kept. `wb bundle` writes the single-file HTML (wasm inlined as base64), and the page offers the same file as a download, built by the same Rust code.

          Already decided (the plan's "Architecture"): whole pipelines in the wasm; flat values only; UTF-8 inside, UTF-16 at the edge; no workbench word in web/; zero crates. Measure: gzipped size with a projection to the whole core against the 1 MB budget (tell Ben if it will not hold), output-frame encode and apply cost, cold start.

          Out of scope: modules, workbenches, views (later leaves).
        criteria:
          - The optics port, edited in the page, shows its diagnostics in place and plots its spot diagram, in a published artifact and in the downloaded file opened from file://, shown by screenshots
          - A grep test finds no workbench vocabulary in web/, and abi.js's staleness test passes
          - Size, frame cost and cold start are recorded in a note, with the budget projection
      - title: 'Bench modules and Bench IR in Rust'
        desc: |
          Design stage 2 (project/2026-12-04-bench-native-definitions-design.md, sections 1 to 2.12) built in Rust, and Bench's own core IR (project/2026-12-04-bench-lowering-spike.md). Modules replace kit/define's JS builders; the IR replaces kit/ir.
        children:
          - title: 'Bench stage 2: the modules spec in LANGUAGE.md'
            ref: spec2
            blockedBy: [blind-checker]
            desc: |
              Why: the module checker needs one spec that tests cite, as stage 1 had. The modules reference is still a trial draft.

              What: promote scripts/bench-lang-trial/drafts/modules7/modules.md into LANGUAGE.md (or a sibling MODULES.md, the builder's call) with a stable id per rule, plus the edge-rule table from the round 7 findings (project/2026-12-04-bench-round6-and-modules-probe-round3-findings.md, last section). List every spot ambiguous to an implementer; settle small ones in the text, flag the rest for the main thread. Fold in what blind-checker's findings change.
            criteria:
              - Every rule of modules7 is in the spec with an id (diffed by hand), and the round 7 edge table is settled or flagged
          - title: 'bench-check and bench-eval: modules, build time and packages'
            ref: modules
            blockedBy: [spec2]
            desc: |
              Why: this is what a package is made of. It replaces kit/define (11,644 lines of JS builders) with checked Bench.

              What: in bench-check and bench-eval: builders (every field form in design §2.4), name kinds declared by fields and read without failing, labeled arguments, number ranges, the language block and its six hooks, check returning a list with describe, site paths, ports as step parameters and out fields, file constants, Param, namespacing; build time: every top-level let and check evaluated once, builder values frozen. crates/wb-package: the manifest, the files map, content hashes, bundles and the zip writer (kit/package and kit/zip are the references for the manifest rules and the zip bytes). A Program's call sites are the spans the checker holds: never a run-time stack (the parked kit/define hot spot).

              Serves the FM synth, the playground and the data workbench: the trial legs' module files (scripts/bench-lang-trial/legs/modules*) must check, or each refusal is listed with its rule.
            criteria:
              - Each module rule in the spec has a passing and a refusing test
              - The trial legs' module files check, or each refusal names its rule
              - wb-package's zip matches kit/zip's bytes on its test entries, shown by a golden
          - title: 'Bench stage 2 dogfood: a blind leg writes a package'
            ref: blind-modules
            blockedBy: [modules]
            desc: |
              Why: the dogfood ruling, and "serve more than the founding examples": before the package design freezes, fresh agents write one against the real checker, with a non-game leg.

              What: Sonnet and Haiku legs (never Opus), given LANGUAGE.md, the module spec, a task (the playground's PEG language and a numeric tool, neither a game) and a check.sh running the native wb. Read by hand; change the design, not the legs; record in a dated doc (project/dogfooding.md).
            criteria:
              - A findings doc records each leg's difficulty, guesses and misleading messages, and what changed
          - title: 'Bench IR: the design pass'
            ref: ir-design
            blockedBy: [check-flow]
            desc: |
              Why: the lowering spike found kit/ir means JavaScript, so Bench gets its own core IR; Ben ruled it (2dW008, then the Rust ruling). Its types, nodes and traps need a design before code.

              What: a dated design doc: the named type table (integer widths, tagged and recursive unions, maps, sets, Bytes, Char), nodes, trap kinds (overflow, divide, convert added), needs, lambda specialization with the defunctionalization fallback, copy-on-write, and the nine spec gaps the spike lists (resolve each in LANGUAGE.md or flag it). Since the run lives in the wasm, the value encoding at kit/run's seam the spike asked for becomes the encoding of values in the output frame and in replay logs. Stop for Ben only at a philosophical fork. Opus.
            criteria:
              - A dated design doc covers each item above, and each spec gap is resolved in LANGUAGE.md or flagged
          - title: 'bench-ir: types, lowering, verifier and interpreter'
            ref: ir
            blockedBy: [ir-design, interp]
            desc: |
              Why: the IR is what the GPU path and compiled CPU code read; the tree-walker stays the oracle.

              What: crates/bench-ir as ir-design says: types, verifier (a failure is a kit bug), printer, lowering from the checked tree (monomorphization, lambda specialization, try, inout, ??, method calls written out), and an IR interpreter held to bench-eval on the corpus and the three ports, traps and step counts included, with a per-node trace hook for the debugger. A seeded random-program generator if it fits (foundations §5). Expect two sessions; split with job split if needed.
            criteria:
              - The IR interpreter matches bench-eval on the corpus and the three ports, traps and steps included, shown by tests
              - The verifier passes on everything lowering makes, and fuzzed programs never panic it
      - title: 'Spike: is interpreted Bench fast enough, or must the core compile to wasm?'
        ref: cpu-speed
        blockedBy: [ir]
        desc: |
          Why: the JS kit runs hot code as emitted JavaScript; the Rust core runs Bench in an interpreter until something faster exists. The FM synth renders per sample and Lens Bench traces thousands of rays per drag. Whether the IR interpreter is enough decides whether the core must generate wasm modules at run time (an IR to wasm emitter, a module instantiated by the thin layer and sharing the core's memory).

          Question: the optics port and a per-sample FM voice through the IR interpreter, timed against the JS originals and the hand-written Rust tracer spike. Then: does an artifact allow WebAssembly.instantiate of generated bytes (its CSP: wasm-unsafe-eval), and from file://? Effort: one session; a throwaway emitter for one function is enough to time.

          What each answer changes: within 3x of JS: no compiler now (backlog entry). Slower, and generated wasm allowed: a compiled-CPU leaf (bench-wasm, through the memory LIR of the CPU tier draft, reference counting per foundations §6). Not allowed: a faster interpreter (register bytecode) instead. Record in a dated doc.
        criteria:
          - A dated doc gives the timings and the CSP answer, and recommends one path
      - title: 'The run and the workbench in Rust'
        desc: |
          The scheduler (kit/run), seams and frames (kit/seam), build keys (kit/build) and the composition check (kit/workbench), with workbench files in Bench (design stage 4). These are needs: their READMEs are the behavioral reference.
        children:
          - title: 'wb-run: the scheduler, seams and build keys'
            ref: run
            blockedBy: [modules]
            desc: |
              Why: every workbench runs on it, and the page and the CLI's play share it.

              What: crates/wb-run, a Bench package's run: clocks, init and step through bench-eval (later the IR), Event and value ports with per-step maxes and union-merged inputs (design §2.10), seeded runs, the run log, replay with state hashes (sha256 over a canonical value encoding from ir-design, or a provisional one replaced when it lands), the later history and text edits on the timeline, scripted inputs and taps. Seams compared structurally with frame conversion (kit/seam). Content keys, revisions and build events (kit/build). The behavior and invariants are kit/run's, kit/seam's and kit/build's READMEs; their tests' cases become goldens where the meaning carries over.

              Serves the FM synth (events, sample clock) and Lens Bench (a run with no clock).
            criteria:
              - A replay of a seeded run gives the same hashes, natively and in wasm, shown by tests
              - Each invariant in kit/run's README that still applies has a test, and each dropped one is listed with why
          - title: 'wb-workbench: workbench files in Bench and the composition check'
            ref: workbench
            blockedBy: [run]
            desc: |
              Why: a workbench is several packages' Programs together; design stage 4 makes the workbench file Bench, with the composition builder a Bench builder and held Programs as typed fields.

              What: the workbench builder in Bench (parts, wires, show, clock, page) and crates/wb-workbench's check: every wire planned as data, the composed record kept beside the built one, the codes kit/workbench's README lists where their meaning carries over. Then `wb check`, `wb play` and `wb show` in wb-commands over a workbench file, rows as scripts/wb prints them today where they still apply. Design what the design doc leaves open at stage 4 first, in a short dated doc, stopping for Ben at a philosophical fork.

              Serves Lens Bench plus the virtual camera (the designed-camera composition) as the first two-package workbench.
            criteria:
              - wb check, play and show run on a two-package Bench workbench, shown by CLI tests
              - A dated doc records the stage 4 decisions made
      - title: 'Views and the page in Rust'
        desc: |
          Design stage 3 (UI declarations) and the page. The view is the web: the core decides, the thin layer draws. A renderer is computation, so views are Bench (subject to Ben's ruling in view-vocab).
        children:
          - title: 'Ben rules: views written in Bench, returning typed nodes'
            ref: view-vocab
            labels: [decision]
            desc: |
              Why: AGENTS.md rules a renderer may not be JS, while the native-definitions design kept views JavaScript as the UI exception, and job liDGLz asks how view render becomes lowerable. With the JS kit retiring, a view's render must be something the core runs.

              What Ben decides. Options: (a) recommended: a view's render is a Bench function from the snapshot to typed nodes (elements by tag, attributes, text, gesture attributes as typed values, an image of pixels, a GPU surface), which the core diffs into DOM patches; tags and attributes checked against a table, so the render check reads gestures without running anything. (b) A Bench function returning markup text, parsed by the core: closest to today's render views, but stringly typed. (c) A canvas draw list only: simplest, but it gives up HTML, text selection and accessibility, against "the view is the web". In every option a JS custom element stays the one loudly declared exception.

              Waits on this: views, and through it every example rewrite.
            criteria:
              - Ben's ruling is recorded in project/2026-11-23-delivery-decisions.md and in job liDGLz
          - title: 'wb-ui: views, panels, Controls, Grips and the render check'
            ref: views
            blockedBy: [view-vocab, workbench, slice]
            desc: |
              Why: every workbench shows itself through views, and the gallery's examples need Controls and Grips.

              What: crates/wb-ui as view-vocab rules: the node vocabulary in Bench's prelude, the diff to DOM patches, the paper, gestures and the four view events, the frame rule, Controls and Grips with key paths (design §2.7), the panel solver (kit/panel's layout and problems; text widths from the browser in the page, batched through the boundary, and the monospace bound in the CLI), `wb preview`. The render check judges each send value from its declared type and range, and runs the render only when it must, cached by text and value: never a workbench rebuild per value (the parked hot spot; project/2026-12-04-frame-profile.md). Then a dogfood: Sonnet and Haiku legs write views for Lens Bench and one other non-game task (dogfood ruling).

              Serves Lens Bench (cross-section, spots, Grips on radii) and the playground (a tree view, marks in source).
            criteria:
              - Lens Bench's views as Bench draw in the page and pass the render check, shown by screenshots and tests
              - The render check runs no rebuild per send value, shown by a test counting builds
              - A dogfood findings doc records the legs' experience and what changed
          - title: 'wb-core and the page: texts, history, chrome, timeline and debugger'
            ref: page
            blockedBy: [views]
            desc: |
              Why: the workbench page is the product; today it is kit/core, kit/page and kit/page/host (about 10,000 lines of JS). Its decisions move to Rust, its DOM wiring to web/.

              What: crates/wb-core: the texts and their history (each package's version included), diagnostics, test results, the session and the timeline with scrub and seek, as kit/core's README and invariants describe; the page chrome as nodes (dock and tiles, the Run view, diagnostics, editor bar, package files, status line, Actions) computed like a view; key routing; the run on the frames the thin layer forwards. The debugger: step one call or one pixel through bench-ir's trace hook, shown as a view (kit/debugger is the reference). Downloads through the host's downloads, zipped when refused, decided in Rust. web/ grows only by browser wiring.

              Serves Lens Bench and the FM synth (audio buffers out, Web MIDI in through the thin layer).
            criteria:
              - Lens Bench runs in the Rust page with editing, undo, diagnostics, timeline and debugger, shown by screenshots and tests over wb-core
              - Each invariant in kit/core's README that still applies has a test
      - title: 'Ben rules: the in-page agent''s tool after the JS kit'
        ref: agent-tool
        labels: [decision]
        desc: |
          Why: the ruled tool today is one eval over a JS wb object (project/2026-11-29-lab-api-and-cli-draft.md, section 6): the model writes JavaScript that the page runs with new Function. With the kit in the wasm, a JS wb object would be a JS facade over it, and model-written JS would keep the page's privileges (kit/agent's README says so).

          What Ben decides. Options: (a) recommended: the tool takes wb commands, the same verbs and rows as the native CLI plus apply and edit, run inside the wasm; one grammar for terminal agents and the page's, nothing evaluated. (b) Keep eval over a thin JS facade of the core: today's prompt carries over, but it keeps a JS surface and new Function. (c) One tool per verb: rejected before for models that write code well.

          Waits on this: agent.
        criteria:
          - Ben's ruling is recorded in project/2026-11-23-delivery-decisions.md
      - title: 'wb-agent: the in-page agent over the Rust core'
        ref: agent
        blockedBy: [agent-tool, page]
        desc: |
          Why: asking for a change in the page is part of the workbench; kit/agent (1,042 lines) is its reference.

          What: crates/wb-agent: the prompt (within MAX_PROMPT_BYTES), request state (shown, gone, canAsk), the tool as agent-tool rules, writes one at a time, undo by request, the error table. The thin layer only calls claude.use("sample") with the prompt and the tool, and forwards each tool call and its answer through the boundary. kit/agent's invariants are the tests' list. Serves any workbench: the prompt names no package.
        criteria:
          - A request through a stand-in sample edits a Bench workbench, is undone, and each kit/agent invariant that still applies has a test
          - The Ask view works in a published artifact, shown by a screenshot
      - title: 'bench-gpu: gpu lambdas to GLSL, held to the interpreter'
        ref: gpu
        blockedBy: [ir, views]
        desc: |
          Why: fields (founding) and any per-pixel view need shaders, and AGENTS.md rules package code must lower to any backend.

          What: crates/bench-gpu: Bench IR's GPU subset to the LIR (integer arithmetic added) to GLSL ES 3.00 with a line map, refusals with codes (kit/lir's R001 to R006 where they carry over); a gpu slot type checked against the summed needs before lowering (design §2.8 rule 7); GPU jobs in the output frame, submitted by web/gpu.js, read back on request. Parity: a browser-driven script (from scripts/shader-diff) compares readback against the IR interpreter within kit/harness's declared tolerances. The pixel debugger steps a pixel's CPU form.
        criteria:
          - The fields examples, rewritten as Bench, render within tolerance of the interpreter, shown by the parity script
          - Each refusal has a test with its code
      - title: 'Ben picks which examples come across, in which order'
        ref: examples-pick
        labels: [decision]
        blockedBy: [blind-modules]
        desc: |
          Why: every example is rewritten, not translated, and Ben wants examples to showcase (keep the best per task); some sketches may not be worth a rewrite.

          Recommended order, by what Bench can express (the plan's "Order"): Lens Bench (with the virtual camera), fields, the FM synth, the playground, data, Grotesk, the page-layout setter, the sequencer studio, the survey, render, views and drag examples, DMG last. Recommended to drop: the two strings sketches and the glue probe (trial products, already covered by the playground and the composition check).
        criteria:
          - Ben's list is recorded on this leaf and examples-rest is detailed from it
      - title: 'Lens Bench in Bench: the first workbench end to end'
        ref: lens
        blockedBy: [page]
        desc: |
          Why: the first rewrite, and the evidence that the whole path holds. Lens Bench is non-founding, numeric and view-heavy, and its tracer is already a Bench port.

          What: examples/lens-bench rewritten as Bench packages (lens and the virtual camera), to its COMPLETE.md (examples/gallery/lens-bench/COMPLETE.md); compared with the JS version on scripted seeded runs by observable outputs (spot positions, MTF values, view markup normalized). Record what Bench made harder or easier in a dated doc.
        criteria:
          - Every COMPLETE.md item works in the Rust page, shown by screenshots
          - Observable outputs match the JS version on the scripted runs, or each difference is explained
      - title: 'The remaining examples in Bench'
        ref: examples-rest
        blockedBy: [lens, examples-pick, gpu]
        desc: |
          A placeholder to detail with job edit once examples-pick rules: one leaf per example or pair, each to its COMPLETE.md, compared by observable outputs with the JS version, in Ben's order. The FM synth's leaf waits on cpu-speed's answer. When the gallery's entries are rewritten, rebuild the gallery artifact from the Rust page and republish it at the same URL.
        criteria:
          - Each picked example runs in the Rust gallery, and the gallery artifact is republished at its URL
      - title: 'Retire the JavaScript kit'
        ref: retire
        blockedBy: [examples-rest, agent]
        desc: |
          Why: the ruling's end state, and Ben's preference for a smaller surface: once the Rust core covers everything, the JS mechanism goes.

          What: delete kit/ (keeping only what moved: LANGUAGE.md and docs re-homed beside the crates), scripts/wb, the JS packages in examples/, the JS-only scripts that test them, typescript and the npm test half of the hook, node --test kept only for web/. Rewrite AGENTS.md's Stack paragraph and What to read, when table (crates/<crate>/README.md instead of kit/<module>/README.md), README.md's Quick Start, kit/START.md and kit/API.md for Bench packages. Retire stale backlog entries that name the JS kit. Then the main thread runs the prerelease suite.
        criteria:
          - No JavaScript remains outside web/ and scripts/, and the hook runs only the Rust gate and web/'s tests, shown by a commit
          - AGENTS.md, README.md and the agent docs name only Rust and Bench paths, read by a reviewer
```

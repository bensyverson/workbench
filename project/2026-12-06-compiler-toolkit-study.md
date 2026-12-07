# Study: Manuel's compiler toolkit, and why compiled PEG is slow

Design research for leaf `hmeV71` and the backlog entry "2026-12-06: optimizing compiled Bench" (study56, session 56). Two questions: what [go-go-golems/compiler-toolkit](https://github.com/go-go-golems/compiler-toolkit) and the compiler workbench it came from can teach our compiled Bench (bench-ir to bench-lir to bench-wasm), and why the PEG port runs compiled at 200 to 370 times warm JavaScript when simple programs run at 1.17 to 1.85 times.

## The short version

**The PEG slowdown is the primitive bridge, not compiled code.** Two bridged `slice` calls make 97% of the time: the literal test slices the *whole input's* code units (`c.units.slice(i, i + want.count)`), and the bridge's codec reads every argument whole, so each literal test copies the 10,779-unit input (at 400 statements) and the parse is quadratic in its length; `truncate` slices a `[Node]`, which the codec reads and rebuilds as whole subtrees. Rewriting just those two lines in a copy of the port takes compiled PEG from 4,284 to 106 µs a statement (40x), with the same result. What is left is about 11x JS, and still about 60% bridge (a fixed ~300 ns per bridged call, 180 calls a statement). Frame width costs no speed (742 to 494 locals: no change), and copy-on-write makes no copies at all. Section "The PEG slowdown" has the numbers and commands.

**The premise about the toolkit needs correcting.** The backlog says the toolkit "compiles C to wasm very fast with the compiler running on an ESP32". It does neither: it is a TypeScript library for writing compilers (IRs, passes, rewrite rules, lowerings, provenance), and its applications compile a typed language and Game Boy code to **RV32**, plus SQL to plans and an index notation to CUDA. It does run on an ESP32-P4 under QuickJS, but there it is slow: one Game Boy region took 53 s to compile on the chip, the whole game about 65 minutes (gb-riscv32, GBRV-004 stage 3 guide, section 15). What it teaches is how to make a compiler **inspectable and checked**, not how to make one cheap.

Top five takeaways, each mapped to our pipeline:

1. **Price the bridge per item, then lower the primitives the profile names** (ours; confirmed above). A bridged primitive over a list or string is O(size of its arguments), not O(work): native `slice` on lists first, then the bridge's fixed cost (layout recomputed per call, a chunk scan per word read), then the string primitives.
2. **Every stage runnable, every pass checked against the meaning** (toolkit: "one lambda, two uses"; typed app: `imageAgrees`, the `broken` pipeline). We already run every stage (bench-eval, IR interpreter, LIR interpreter, wasm) and hold them to parity end to end. To take: check *after each pass* once passes exist, so a failure names the pass, and keep a deliberately wrong pass whose catch proves the gate (the workbench's mutation score).
3. **Make the compiler's stages visible to people and agents** (typed app's `--tape --ir --ssa --stages --regs --listing`; the workbench's IR views, diffs and provenance "why" trees). We have printers for the IR and the LIR but no command that prints them: this study had to write a Rust crate to see the PEG port's LIR. A `wb bench ir|lir` command and a name section in emitted modules (the profile's "generated module" 20% is unnamed `wasm-function[N]`) come before any pass.
4. **Correctness is the gate; speed and size are reported** (compiler-toolkit's AGENTS.md: "never make byte-identical output a requirement"). Our parity tests already gate behavior; the optimization stage should report per-workload speed with `time.mjs` and never gate on emitted bytes.
5. **Reuse locals by liveness** (typed app: linear scan, one interval per local, hints). For wasm the engine allocates registers, so this buys no speed (measured), but our depth ceiling is `800,000 / (64 + 8 × locals)` frames: a linear-scan coloring of LIR locals per scalar type would lift the PEG port's 100-frame ceiling to several hundred.

## What was studied

| Repository | What it is | License |
|---|---|---|
| [go-go-golems/compiler-toolkit](https://github.com/go-go-golems/compiler-toolkit) (shallow clone, 2026-12-06) | `@go-go-golems/compiler-toolkit`, a TypeScript library: IRs as sets of ops with `eval` lambdas, fragments (`cfg`, `ssa`, `edges`, `machine`), passes, rule sets, lowerings, analyses cached by revision, a stage graph, provenance on every value. Apps: `typed` (a typed language to RV32IMF, 51 projects including a chess search and the Candela path tracer), `query` (Q1, SQL to plans), `tensor` (Tix to CUDA) | **MIT**, © 2026 Manuel Odendahl (`LICENSE`) |
| [wesen/2026-11-24--compiler-workbench](https://github.com/wesen/2026-11-24--compiler-workbench) ("IR Workbench") | where the toolkit started (the toolkit README: "started as `toolkit/` in compiler-workbench"). A framework for **checked compilation** (each step's candidate is published only if a check against its input holds), the same three languages, and an inspectable workbench in the browser: IR views, pass stages, diffs, provenance, a book of 17 chapters and an agent with one `eval` tool over the page's `sample` capability. This is most likely the "workbench" Ben means | **none** (no `LICENSE` file; GitHub reports none) |
| [wesen/2026-12-04--gb-riscv32](https://github.com/wesen/2026-12-04--gb-riscv32) | Game Boy games recompiled to RV32 and run on an ESP32-P4; the toolkit's first real user (GBRV-011: byte-identical machine code on 1,728 regions). GBRV-004 stage 3 runs the compiler on the chip under QuickJS | **none** |

Others in the org looked at and set aside: `go-go-golems/gb-riscv32` (MIT, the published twin of the above), `wesen/2026-10-28--llvm-js` (no description, not read). Clones under `/private/tmp/claude-501/s/439012054978/scratchpad/study56-src/` (a scratch directory: not durable); nothing in them was built or run.

**Reuse.** The delivery decisions rule (2026-11-23, with Ben): "take ideas, copy no code" from Manuel's unlicensed work. The toolkit is MIT, which permits copying with its notice, but the ruling's reason (no credit comment or reuse language, so the kit stays business-friendly) still applies, and our pipeline is Rust while the toolkit is TypeScript: **this study takes ideas only and copies no code** from any of the three. Copying from the toolkit would need Ben's yes and its MIT notice; nothing below needs it.

## Against our design

Our pipeline: Bench source, checked; **bench-ir** (typed IR, interpreted by the IR interpreter); **bench-lir** (three-address, structured control, one linear memory, reference counts, the prelude written in LIR, interpreted natively); **bench-wasm** (encodes the LIR one to one; the core instantiates it). See `crates/bench-lir/README.md` and [the bench-wasm design](2026-12-05-bench-wasm-design.md).

**IRs, and how many.** The toolkit fixes none: an IR is a value built by `tk.ir(name).op(...)`. The typed app has five forms: a *tape* (stack code with structured control, written by the front end), the **`typed` IR** (expression trees ending in statements, in a CFG with block parameters; locals are not SSA, and an SSA *view* is an analysis computed on demand), the **`rv32` IR** (machine ops over virtual registers), machine instructions, and the encoded image. Every IR op carries `eval`, so each stage runs. Ours has the same depth: source, bench-ir, LIR, wasm, each runnable except wasm outside a host. Their "SSA as a view, not a form" matches our three-address LIR with mutable locals; nothing argues for an SSA LIR yet.

**How it keeps compiling cheap.** Mostly it does not try: values are JavaScript objects with use lists and a provenance history, passes mutate in place, rule sets run greedily in rounds over the whole function, and `O2` is 16 passes. The cheapness it has comes from four places, and these are what to take: compile **small units** (gb-riscv32 compiles one region, not a game); compile **lazily and in the background** (only the regions the dispatcher misses, installed between frames); **cache analyses by revision** (`fn.revision` and `cfgRevision`; an analysis says which it depends on, and a stale read throws in checks mode); and a **stage graph** that recomputes only the stages after a changed one. Its costs are a warning: on the chip, `fold` and `gvn` were 76% of `O2`, and "the time goes to data: the compiler's objects, maps and sets" (GBRV-004 §15.3); the median region took 18 ms in node and the largest 446 ms (§4.3). Ours lowers the whole PEG port, IR to LIR, in 0.6 to 0.9 ms natively (`peg-counters`, below) with arenas and dense ids; passes added later should keep that representation (index-addressed blocks and locals, no per-node heap objects) and run per function, so a cached module's functions need not all be re-optimized.

**Register and local allocation, frame layout.** The typed app's backend allocates by linear scan (Poletto and Sarkar): one interval per local from first to last point it is defined, read or live (locals are not SSA), one per temporary; an interval crossing a call takes a callee-saved register; hints place parameters and call results; a spilled interval spills whole; the frame is outgoing arguments, frame arrays, spill slots and saved registers. Two passes (`promote`, `webs`) turn frame cells into locals and split live ranges. For us the wasm engine allocates registers, so the analogue is **how many wasm locals a function declares**: the engine's depth ceiling is `STACK_BYTES / (64 + 8 × locals)` of the widest function (bench-wasm README), and the PEG port's `parseExpr` declares 742 because every arm of its `match` gets its own temporaries. The arms never live at once. A coloring of LIR locals per `ScalarTy` (intervals over statement positions; a loop extends an interval to the loop's end; structured control makes this one walk) would shrink it toward its widest arm. Moving the widest arm into its own function (variant D, below) cut 742 to 494 with no change in speed, so this is about depth, not time.

**Which optimizations, in what order.** `O1` = cfg, fold, simplify, constprop, fold, simplify, dce, cfg; `O2` = O1, then licm, lvn, strength, bce (bounds-check elimination from the SSA view and a ranges analysis), subst, subst, dce, cfg; `speed` inlines two levels first and adds thread, copies, guards, subst-mem, identities and rotate. The order is the classic one: clean up the CFG, fold and simplify to a fixed point, propagate, kill dead code, then hoist and number values, then reduce strength and remove checks, then clean up again. `fold` uses the ops' own `eval` lambdas, so folding cannot disagree with the interpreter. For us that maps to bench-lir's `ops::{bin, un, convert}` (the scalar ops' meaning on bits, already shared by the interpreter): a LIR constant folder that calls them inherits the interpreter's semantics.

**How it tests correctness.** Differential everywhere: the toolkit runs 300 random programs through `O2` and lowering and compares `eval` results (`test/more.test.ts`); the typed app's `imageAgrees` runs 40 seeded cases per function (from each project's declared input ranges) in the evaluator and on the image in an RV32 emulator, with calling-convention checks at every call; a `broken` pipeline (`div-to-shift`, deliberately wrong) shows the check catches it; the workbench scores the meaning check by **mutation** (`tools/mutation-score.mjs`: mutate a pass at each site, count the mutants a gate accepts); baselines of instruction counts are *reported*, and correctness alone gates (compiler-toolkit `AGENTS.md`). Tools credit executed-instruction changes to the pass that made them (`tools/attribute.mjs`) and list hot code no pass touched (`tools/missed.mjs`). We already have the differential part, stronger in one way (four engines, counts and traps compared, not only values; 5,000 generated programs in prerelease). We lack per-pass checks (no passes yet), a mutation score for the parity gate, and attribution tools.

**The workbench side.** The compiler workbench is a page with an IR view per function, the pipeline as a list of steps marked "changed" or "no change", a diff between revisions, the register allocation as a table of intervals, the listing, a plan tree for queries, and a provenance **why tree** per entity (`from`, `via` pass, `rev`, `because`: the facts that made a rewrite valid). Its agent has one tool, `eval`, whose code runs against the workbench's own API (`wb`, `p`, `project`, `ui`, `book`), in auto, ask or read-only mode, with a snapshot and "revert to before this step" per call. Its book is 17 chapters with live projects. That is a Workbench Kit workbench in all but name, and a good **non-founding workbench** to test the kit against. What our kit would need to host one:

- **Linked text views**: a program printed per stage (source, bench-ir, LIR, wasm text), where selecting a line selects what it came from and what came from it. Needs provenance we lack: bench-ir carries source spans, but a LIR statement does not know its IR node (only trap sites carry spans). The toolkit's answer is a side table (`tk.attr`, follows a value when it is replaced); ours would be a per-function `Vec` from statement to IR span, kept by the lowering.
- **A stage list with diffs** (a pass's before and after, "no change" marked), and **tables** (intervals, per-primitive call counts).
- **Commands that print the stages**: `wb bench ir|lir` (missing today, takeaway 3), so the page, the CLI and an agent see the same text.
- A **meaning check per step** surfaced in the UI: our parity runner, run on demand for one function.

## What to take, and where it goes

| Idea | Where it lands in our pipeline |
|---|---|
| Price each primitive by the data it moves; lower natively the ones the profile names | `bench-lir/src/lower/expr_heap.rs` dispatch (one table entry per primitive, per the bridge's design) |
| Cut the bridge's fixed cost: compute each table entry's layouts once, read a block's bytes in one access instead of one call and chunk scan per word | `bench-lir/src/bridge.rs` (`Bridge::new` holds the layouts), `codec.rs` (`Codec::read`), `wb-wasm/src/compiled.rs` (`find`, `load`) |
| Print every stage on demand | a `wb bench ir` / `wb bench lir` verb in `wb-commands` over `bench_ir::print_program` and `bench_lir::print::print_program`; a wasm name section from `bench-wasm/src/module.rs` |
| Fold with the interpreter's own ops | a LIR pass calling `bench_lir::ops` |
| Analyses cached by revision, passes as named values, a pipeline as a list | a small pass runner over `lir::Func` in bench-lir (no framework beyond a name, a function and a list) |
| Check after each pass, against bench-eval, on the parity corpus | the existing parity harness (`tests/lower_*.rs`, `lir_common`), run per pass |
| Prove the gate by mutation: one deliberately wrong pass the parity suite must reject | a test-only pass in bench-lir's tests |
| Linear-scan local reuse | a LIR pass before encoding; raises `STACK_BYTES / frame_bytes` |
| Report speed and size, gate on correctness only | the optimization leaves' criteria; `scripts/interp-speed/time.mjs` |
| Compile small, lazily, cache by content | already ours (per-program cache keyed by sha256 of the printed IR); per-function caching would follow if compile time becomes the user's latency |

## What not to take, and why

- **The toolkit itself, or a port of it.** It is TypeScript; our compiler is one Rust core (2026-12-04 ruling), and the toolkit's value lies in its object graph with provenance and checks-mode proxies, which is exactly what made it slow on the P4. We want its ideas in arenas.
- **Provenance on every mutation.** Valuable for a teaching workbench, costly as a default; we would record statement-to-span maps at lowering, not a history per value, until a compiler workbench needs more.
- **Rewrite-rule DSLs and a greedy driver.** Our first passes are few and local (fold, copy propagation, dup/drop pairing); a pattern language is more surface than they need. Revisit if passes multiply.
- **Register allocation for a machine target.** Wasm engines allocate registers; only local reuse matters to us, and only for depth. A C backend later would compile with a C compiler, which allocates too.
- **SSA as the LIR's form.** Their own IR is not SSA and computes an SSA view when a pass needs it; our LIR can do the same if a pass ever does.
- **The "compiler on the device" model.** Their device compile is 48 to 66 times slower than host node and memory-bound; ours runs in the page, where the core is already wasm. The lesson taken is the reverse: keep compile cost small and per unit.

## The PEG slowdown

All timings are compiled (`--engine wasm` in the interp-speed wasm runner, node's V8) unless they say otherwise, per statement parsed, from the difference of the median times at 20 and 400 statements, as `time.mjs` measures. Load averages 2.96 to 3.95 (`uptime`, 2026-12-06, 18 cores). Absolute times move 20% between runs at this load: compare within a run. The scripts are in [`scripts/peg-profile/`](../scripts/peg-profile/README.md).

**The baseline.** `node scripts/interp-speed/time.mjs --only peg --samples 3 --skip-interp --depth 100`: JS warm 12.2 µs, compiled 3,984 µs (326x) at 12:31; JS 14.2 µs, compiled 5,198 µs (367x) at 12:39. Results equal to JS (9,801 nodes, 76,988 steps, 2,600 memo hits).

**Where the time is** (`node --cpu-prof --cpu-prof-interval 100 …time-variant.mjs …peg-base.bench …` then `node scripts/peg-profile/cpuprof-groups.mjs`): bridge 97.6% (codec and memory access 79.1%, Rust's allocator 9.8%, the bench-rt primitive itself 6.0%, layouts 2.7%); the generated module **1.1%**. The top two functions are the backend's per-word `load` (41.7%) and the codec's `get` (35.2%).

**Counters** (`target/peg-profile/release/peg-counters <dir> base 20 50 100 200 400`, the LIR engine, the same lowering): bridged calls are linear in the input, about 260 a statement (at 400: `replace` 34,000, `slice` 32,405, `startsWith` 20,802, `units` 9,201, `show` 6,800, `chars` and `String.chars` 401 each); copy-on-write copies **0** at every size (the counter can be nonzero: `tests/lower_maps.rs` sees 1 for a shared map); the LIR interpreter's time per statement grows with size (2.75, 2.82, 3.08, 3.64, 4.66 ms at 20, 50, 100, 200, 400) while the calls per statement stay constant, so the per-call cost grows with the input. Lowering IR to LIR takes 0.9 ms. The primitive table holds four `slice` entries: on `[string]`, `[Node]`, `[i32]` and `[char]`.

**Attribution by variant** (`zsh scripts/peg-profile/run.sh <dir> 3`, one run, 12:38; a cargo build overlapped its first rows):

| Variant | What it removes | µs a statement | vs base |
|---|---|---:|---:|
| base | nothing | 4,284 | 1x |
| A | the literal test's bridged `slice` of the whole input | 348 | 12.3x faster |
| B | `truncate`'s bridged `slice` of a `[Node]` | 3,745 | 1.1x |
| C | a literal's failure text when it is dropped | 3,955 | none (the text is rarely dropped: `replace` calls stay 34,000) |
| D | 742 locals in `parseExpr` down to 494 | 3,757 | within noise |
| AB | both slices | **106** | 40x faster |
| AC, ABC | | 304, 106 | as A, AB |
| ABD | both slices, narrower frame | 108 | as AB |

Same session as the 367x baseline: AB 156.8 µs against JS 14.2 µs, **11x JS**. AB's profile (`--cpu-prof-interval 50`, five runs at 400): bridge 63% (codec and memory access 35.3%, allocator 14.6%, layouts recomputed per call 11.5%, primitive 1.6%), generated module 19.9%, front end and lowering 9.7% (every `wb bench run` checks and lowers), other 7.5%.

**The bridge's price** (`micro.bench`, same run): a native loop iteration 0.8 ns; the same loop with one bridged `startsWith` on short strings **295 ns**; a bridged two-item `slice` out of a list of 10, 1,000 and 10,000 items 0.62, 14.6 and 130.5 µs. So a bridged call costs ~300 ns fixed plus ~13 ns per item of its arguments, read whole. The PEG input at 400 statements is 10,779 units, and the literal test bridges ~23 slices of it per statement (9,201 `units` calls, one per literal test, over 400 statements): 23 × 10,779 × 13 ns ≈ 3.2 ms of the baseline's 4.3; the `[Node]` slices (base minus B: 0.5 ms) and the fixed cost of ~260 calls (≈ 0.08 ms) make most of the rest.

### Hypotheses, ranked

1. **Confirmed: bridged `slice` copies the whole input on every literal test** (quadratic in input length). Evidence: variant A, 12x; the micro-benchmark's per-item cost; per-call time growing with size at constant call counts; the profile's per-word `load`. Confirms fully when `slice` on lists is lowered natively and the unchanged port's row drops to about A's.
2. **Confirmed: bridged `slice` of `[Node]` deep-copies subtrees** (the codec reads a `Node`'s `k` recursively and writes fresh blocks). Evidence: from A to AB, 348 to 106 µs (3.3x). Confirms with the same native `slice` (which copies the prefix's pointers and dups them).
3. **Likely, about half of what remains: the bridge's fixed cost**, ~300 ns a call, 180 calls a statement after A and B (≈ 54 µs of AB's 106 to 157). Its parts in AB's profile: the backend's `load` scans the chunk list behind a thread-local borrow for every word (11.2%), `layout::lay` and dropping its `BTreeMap` recomputed per call (`Codec::read` calls `layout` each time; 9.4%), Rust `malloc`/`free` for the `Val`s (12.1%). Confirm by caching the table entries' layouts in `Bridge::new` and reading blocks in bulk, then re-running `micro.bench bridged` (target: under 100 ns) and AB.
4. **Open, about a fifth of what remains: the generated code** (19.9% of AB's samples, ≈ 2x JS on its own): candidates are the allocator and reference-count traffic (`Node`, `Hit`, `MemoKey` records per rule call), map lookups that hash the rule name's string each time (`statOf` reads `st.stats[name]` up to three times per `.ref`, plus the memo lookup), and `s.units.map(...)` building a list per literal test. Not attributable yet: the emitted module has no name section, so V8 reports `wasm-function[14]`. Confirm with a name section, then the same profile.
5. **Refuted for speed: frame width.** Variant D and ABD: no change. It still caps depth (`--depth 100` is needed); that is takeaway 5's leaf.
6. **Refuted: copy-on-write copies.** Zero at every size.
7. **Refuted: string building in `noteFail`.** Variant C: no change, because the text is almost always kept. Its five `replace` calls a failure are part of hypothesis 3's call count.
8. **Measured before, small: the map index.** Never indexing was 25% slower (bench-lir README, the map-index decision); inside hypothesis 4's share.

A rewrite of the port is not the fix: the port is a fair Bench program, and a user's program will slice its input the same way. The fix is in the primitives.

> **Result, 2026-12-06 (leaf `hRb0Jg`, native `slice` on lists and `Bytes`).** `zsh scripts/peg-profile/run.sh <dir> 3` (the wasm runner built as the README says), one run at load average 19 to 20 (`uptime`, 18 cores): the **unchanged port** (`base`) 112.1 µs a statement, variant AB 108.5 µs: **1.03x AB** (the bar was about 1.2x), against the study's 4,284 µs before; every variant now sits at 105.6 to 112.6 µs because the two slices are native in all of them. Results equal (9,801 nodes, 76,988 steps, 2,600 memo hits). `target/peg-profile/release/peg-counters <dir> base 400`: bridged calls 71,605 (`replace` 34,000, `startsWith` 20,802, `units` 9,201, `show` 6,800, `String.chars` 401, `chars` 401), **no `slice`**; the primitive table has 9 entries, none `slice`. Same run, `micro.bench bridged`: 288.5 ns a call (leaf `UGO1tU`'s starting figure). A string `slice` stays bridged.

> **Result, 2026-12-06 (leaf `UGO1tU`, the bridge's fixed cost): target not met.** Per-entry shapes made once in `Bridge::new`; the args area read in one access (`codec::Window`), a string's or list's block in one (`CodecMem::read_block`, one chunk search in the page's core); a zero charge no longer touches the run block (3 accesses); the codec's maps are `BTreeMap`s (no `RandomState` per call); the page core tries the last-hit chunk first. A call of `startsWith` on two short strings went from 10 memory accesses and 13 allocations to 6 and 5 (`cargo test -p bench-lir --test bridge_cost57`). `node scripts/peg-profile/time-variant.mjs scripts/peg-profile/micro.bench bridged '[1000]' '[200000]' 1000 200000 --samples 9`, three runs after the change: **148.0, 148.6, 149.3 ns a call** (288.5 ns before, load average 5 to 14): 1.9x, not the under-100 ns target. The same run's compiled PEG (`peg-base.bench`, 20 to 400 statements, `--depth 100`): 72.6 µs a statement, from 112.1 (load 14). What is left, from the profile (`--cpu-prof-interval 50`): the chunk search per access (about 16%), the `Val` and string allocations (5 a call, 14%), `Codec::get` and the entry's dispatch; the next steps are a flat chunk table the core can index without a search, and not materializing a `Val::Str` for a primitive that only looks.

> **Result, 2026-12-06 (leaf `UGO1tU`, second half; session 57, bridge57): under 100 ns on `micro.bench bridged`.** `node scripts/peg-profile/time-variant.mjs scripts/peg-profile/micro.bench bridged '[1000]' '[200000]' 1000 200000 --samples 9`, three runs after the change at load average 38 to 41 (`uptime`, 18 cores, other agents running): **92.6, 93.5, 92.4 ns a call**, from 148 after the first half and 288.5 before it (this session's own starting figure at load 20 was 162). The same loop with the two strings given as arguments (`bridgedDyn`, new in `micro.bench`; `... bridgedDyn '["_ab","_",1000]' '["_ab","_",200000]' 1000 200000 --samples 9`): **124.1, 120.7, 126.2 ns**, which is *not* under 100: only the constant-argument loop is. Compiled PEG (`peg-base.bench`, 20 to 400 statements, `--depth 100`, load 35): **65.1 µs a statement**, from 72.6 (first half) and 112.1. What did it, in the order measured (native, one `startsWith` call, 1M calls, `cargo test --release`, load 15 to 20: 128 ns, 0 allocations, 62, 51): the codec lends a block to a closure instead of copying it into a `Vec` (`CodecMem::with_block`); the bridge keeps the strings of a finished call and reads the next call's into them (a warm call allocates nothing, from 5 allocations); a fixed-width `Mem::decode`/`encode` (a load was a `memcpy` with a length, 17% of the native profile); `Scratch::clear` as a plain loop (an iterator chain was 20%); the page core's chunk lookup as a table indexed by the address's page, replacing the last-hit guess; and, for `bridged` only, a string read from the constants image is remembered by address (`ReadCx::fixed`). What is left, by the V8 profile of `bridgedDyn` (`--cpu-prof-interval 50`): `rt_prim` itself 19% (mostly `call_prim`'s dispatch by *name*: about a dozen string comparisons, `property_of`, then `core_call_named`'s own match, 8% more in `core_call_named` and `core_str`), `Val` drop and clear 17%, the codec's string reads 20%, the window and the result store 10%. Getting dynamic arguments under 100 ns needs the primitive resolved once to an id (a change in bench-ir's `call_prim` and bench-rt's `core_call_named`, not this leaf's seams) and `Val::Str` not built for a primitive that only looks (a different primitive signature): a redesign, not a trim.

> **Result, 2026-12-06 (leaf `3C9XR8`, native `replace`, `startsWith`, `units`, `show`; session 58).** Before and after on the same compiled `peg-base.bench`, `node scripts/peg-profile/time-variant.mjs <dir>/peg-base.bench pegWork @<dir>/args-20.json @<dir>/args-400.json 20 400 --samples 5 --depth 100` (variants and args from `node scripts/peg-profile/variants.mjs <dir>`, the wasm runner built as the README says): **59.9 µs a statement before** (load average 4.9 to 5.3, `uptime`), **21.1, 21.8, 22.4 µs after** (three runs, load average 28 to 30; 16.2 to 69.5 in earlier runs while load rose from 5 to 9, so only the quiet and the loaded runs are worth citing). Same result every time (9,801 nodes, 76,988 steps, 2,600 memo hits). `target/peg-profile/release/peg-counters <dir> base 400`: bridged calls **71,605 before** (`replace` 34,000, `startsWith` 20,802, `units` 9,201, `show` 6,800, `String.chars` 401, `chars` 401) to **802 after** (`String.chars` 401, `chars` 401); the primitive table from 9 entries to 3. `show` was 6,800 of an int and, in the same count, a string and a `Char`; the string (itself) and the `Char` (a UTF-8 encode) are native too. Order lowered, by call count: `replace`, `startsWith`, `units`, `show`; all four pay (each was a bridged call of ~85 to 125 ns), and the next, `String.chars` and `chars` at 401 calls each, does not (the call count is 1% of what was). `micro.bench bridged` moved from `startsWith` to **`endsWith`** (still bridged; 84 to 85 ns a call at load 3.5, from 89.7 for `startsWith` at load 5), and `tests/bridge_cost57.rs` and `tests/ugo57_bridge_reuse.rs` with it. V8 profile of the compiled run after (`--cpu-prof-interval 50`, `cpuprof-groups.mjs`, load 28): generated module 46.9%, front end 24.2% (the profile includes the compile), idle/GC/JS 18.8%, **the whole bridge 10.1%** (Rust allocator 5.7%, codec 2.0%, layout 1.8%, primitive 0.6%); top functions `parseExpr#12` 11.1%, `rt_drop` 8.4%, `rt_release` 6.6%, `map_find_8` 2.9%. What this suggests for the planning passes (leaf `FqoENH`): reference counting (`rt_drop` and `rt_release`, 15% together) is now the largest single cost after the PEG function itself, so a pass that removes dup/drop pairs, or avoids counting values that never escape, is the one that pays.

> **Corrected 2026-12-06 (leaf `FqoENH`, [the passes plan](2026-12-06-bench-lir-passes-plan.md)).** "The whole bridge 10.1%" was wrong: `cpuprof-groups.mjs` counted every Rust allocator and layout sample as the bridge, and with 2 bridged calls a statement left, most of those samples were the compile's. The script now counts such a sample with the front end when its nearest named caller is the compile; on the same two profiles of the unchanged port (400 and 800 statements) the "bridge: Rust allocator" group goes from 15.5% and 4.0% to 1.7% and 1.1%, and the whole bridge to 2.9% and 2.8%. "Reference counting 15%" was an undercount: leaving every `dup` and `drop` out of the module takes compiled PEG to 0.52 and 0.53 of its time a statement in two runs (the plan's section "The evidence"), so counting is about half of the run, not a sixth. The earlier groupings in this section (the AB profile's allocator 14.6%) were made the same way and may include compile-time allocation too; they were not re-measured.

## Proposed leaves (not imported)

Ordered as Ben ruled: primitives first, then passes. Parent: the backlog's "optimizing compiled Bench", which un-parks when slice 2 (`hgMskr`) is done. Leaves 1 and 2 could instead ride in `hmeV71` itself, whose description already allows "native lowerings for a string primitive only where a workload misses its bar and the profile puts that primitive's bridge time as the largest cause": `slice` is a list primitive, so it needs the integrator's word.

**1. Native `slice` on lists, strings and `Bytes`.**
*Why:* 97% of compiled PEG's time is two bridged `slice`s, because the bridge reads its arguments whole; any program that slices a large list pays O(list) per call. *What:* `slice` lowered natively for lists (a new list of the range, items dup'd, cells charged as bench-eval charges them) and, if the same leaf can, for strings and `Bytes`; parity tests at every cut budget; the unchanged port's compiled row in `time.mjs`. Criteria: the bridge counter shows no `slice` calls for the port; peg compiled within about 1.2x of variant AB's figure in the same run. *Seams:* `bench-lir/src/lower/expr_heap.rs` (dispatch), `lower/own.rs` (counts), `tests/lower_bridge.rs`, `tests/lower_list_changes.rs`; `scripts/peg-profile` to measure.

**2. The bridge's fixed cost.**
*Why:* after leaf 1, ~300 ns per bridged call is about half of compiled PEG's remaining time, and every program with string primitives pays it. *What:* each primitive table entry's layouts computed once (in `Bridge::new`), not per call; the codec reads a block's bytes in one access rather than one `load` and chunk scan per word (the `CodecMem` trait may grow a bulk read); fewer allocations per call. Criteria: `micro.bench bridged` under 100 ns a call in one recorded run; the bridge's parity tests unchanged. *Seams:* `bench-lir/src/bridge.rs`, `codec.rs`, `wb-wasm/src/compiled.rs` (`find`, `load`, `read_bytes`), bench-wasm's `Backend` trait. *Risk:* the codec is shared with the entry wrapper's argument passing; a bulk read must keep its iterative box handling.

**3. Native lowerings for the string primitives the profile names next.**
*Why:* after leaves 1 and 2, the remaining bridged calls (`replace`, `startsWith`, `units`, `show` of an int) are the next cost. *What:* re-profile with `scripts/peg-profile` and the stage 2 legs' hooks, then lower natively only the primitives whose share is largest, each with parity tests; stop when a workload meets its bar. *Seams:* `lower/expr_heap.rs`, `lower/arith.rs`; bench-rt's implementations are the reference.

**4. See the compiler: print stages, name generated functions.**
*Why:* the passes stage needs every stage visible to people and agents (the toolkit's `--ir --stages --regs --listing`); today the LIR is reachable only from Rust, and a V8 profile cannot name generated functions (20% of compiled PEG is `wasm-function[N]`). It is also the first piece a compiler workbench in the kit would need. *What:* `wb bench ir <file> <fn>` and `wb bench lir <file> <fn>` printing the existing printers' text, with each function's local count; a wasm name section (function names) from the encoder, under a flag if module size matters. *Seams:* `wb-commands` (a verb beside `bench run`), `bench-wasm/src/module.rs`; the emitter version bumps if the name section is on by default.

**5. Reuse LIR locals by liveness.**
*Why:* the engine's depth ceiling is `800,000 / (64 + 8 × locals)` frames for the widest function; the PEG port fits 100 (`--depth 100`), below the host default of 372, because each `match` arm's temporaries get their own locals. Speed is not the reason (variant D: no change). *What:* a pass over each `lir::Func` that gives locals of one scalar type with disjoint live intervals the same slot (linear scan over statement positions; a loop extends an interval to its end), run before encoding; the parity suite green; the PEG port's widest frame and its compiled depth ceiling recorded before and after. *Seams:* a new module in bench-lir, bench-wasm's `frame_bytes`, `scripts/compiled-depth/`. *Open:* whether to run it in the LIR interpreter too (it should: one LIR for every backend).

**6. A pass runner over the LIR, checked per pass.**
*Why:* the optimization stage needs passes that are named, ordered and each held to bench-eval, so a failure names its pass; and a gate is only trusted once it has caught a wrong pass (the workbench's mutation score). *What:* a pass is a name and a function over `lir::Program`; a pipeline is a list; the parity harness can run after each pass; a test-only deliberately wrong pass that the parity suite must reject; leaf 5 is its first pass. Speed and size reported per pass with `time.mjs`, never gated. *Seams:* bench-lir (`src/pass.rs`, tests' `lir_common`), bench-wasm's engine (the pipeline it runs). *Out of scope:* any optimization beyond leaf 5.

**7. Detail the passes from the profile** (a planning leaf).
*Why:* which passes pay depends on what leaves 1 to 4 leave in the generated module's 20%. *What:* with leaf 4's names, profile peg, fm and the hooks; propose the first passes from the evidence. Candidates now: constant folding with `bench_lir::ops` (the interpreter's own meaning), copy propagation and dead locals, dup/drop pairing (in `lower/own.rs`, where Perceus-style reuse would go), hoisting the hash of a loop-invariant string key, reusing a list built per call (`s.units.map(...)`). Out: anything not named by a profile.

### The leaves as a plan block

Imported 2026-12-06 under `Osq4lu` as `ft80ld`, on Ben's go-ahead. Teed up for Ben (session 56): validated with `job import --dry-run --parent Osq4lu project/2026-12-06-compiler-toolkit-study.md`, not imported. To take them: `job import --parent Osq4lu project/2026-12-06-compiler-toolkit-study.md`. Leaves 1 and 2 then replace the note on `hmeV71` that folded them into it.

```yaml
tasks:
  - title: "Optimizing compiled Bench: primitives first, then passes"
    desc: |
      From the compiler-toolkit study (project/2026-12-06-compiler-toolkit-study.md) and Ben's order (project/backlog.md, "optimizing compiled Bench"): fast primitives first, then optimization passes, each held to bench-eval by the parity tests. Speed and size are reported, never gated (Manuel's rule, taken from his compiler workbench: ideas only, no code).
    children:
      - title: "bench-lir: native slice on lists, strings and Bytes"
        ref: slice
        desc: |
          Why: 97.6% of compiled PEG's time is two bridged `slice` calls, because the bridge reads its arguments whole; any program that slices a large list pays O(list) per call (study, "The PEG slowdown").

          What: `slice` lowered natively for lists (a new list of the range, items dup'd, cells charged as bench-eval charges them) and, if the same leaf can, for strings and `Bytes`; parity tests at every cut budget; the unchanged port's compiled row in `time.mjs`.

          Seams: bench-lir/src/lower/expr_heap.rs (dispatch), lower/own.rs (counts), tests/lower_bridge.rs, tests/lower_list_changes.rs; scripts/peg-profile to measure. Serves the PEG playground. Tier: Sonnet.
        criteria:
          - The bridge counter shows no slice calls for the PEG port
          - Compiled PEG is within about 1.2x of the study's variant AB in the same run, recorded with the command
      - title: "bench-lir: the primitive bridge's fixed cost"
        ref: bridge
        blockedBy: [slice]
        desc: |
          Why: after native slice, ~300 ns per bridged call is about half of compiled PEG's remaining time, and every program with string primitives pays it.

          What: each primitive table entry's layouts computed once (in Bridge::new), not per call; the codec reads a block's bytes in one access rather than one load and chunk scan per word (CodecMem may grow a bulk read); fewer allocations per call.

          Seams: bench-lir/src/bridge.rs, codec.rs, wb-wasm/src/compiled.rs (find, load, read_bytes), bench-wasm's Backend trait. Risk: the codec is shared with the entry wrapper's argument passing; a bulk read must keep its iterative box handling. Tier: Sonnet.
        criteria:
          - scripts/peg-profile's micro.bench bridged runs under 100 ns a call in one recorded run
          - The bridge's parity tests are unchanged and green
      - title: "bench-lir: native lowerings for the string primitives the profile names next"
        ref: strings
        blockedBy: [bridge]
        desc: |
          Why: after the first two leaves, the remaining bridged calls (replace, startsWith, units, show of an int) are the next cost.

          What: re-profile with scripts/peg-profile and the stage 2 legs' hooks, then lower natively only the primitives whose share is largest, each with parity tests; stop when a workload meets its bar.

          Seams: lower/expr_heap.rs, lower/arith.rs; bench-rt's implementations are the reference. Tier: Sonnet.
        criteria:
          - Each lowered primitive agrees with bench-eval at every cut budget
          - The profile before and after is recorded with its command
      - title: "See the compiler: wb bench ir and lir, and names in generated modules"
        ref: see
        desc: |
          Why: passes need every stage visible to people and agents (the toolkit's --ir --stages --regs --listing); today the LIR is reachable only from Rust, and a V8 profile cannot name generated functions (20% of compiled PEG is wasm-function[N]). It is also the first piece a compiler workbench in the kit would need.

          What: `wb bench ir <file> <fn>` and `wb bench lir <file> <fn>` printing the existing printers' text, with each function's local count; a wasm name section (function names) from the encoder, under a flag if module size matters.

          Seams: wb-commands (a verb beside bench run), bench-wasm/src/module.rs; the emitter version bumps if the name section is on by default. Tier: Sonnet.
        criteria:
          - Both verbs print a corpus function's stage, shown by CLI tests
          - A V8 profile of compiled PEG names its generated functions
      - title: "bench-lir: reuse locals by liveness"
        ref: locals
        desc: |
          Why: the engine's depth ceiling is 800,000 / (64 + 8 x locals) frames for the widest function; the PEG port fits 100, below the host default of 372, because each match arm's temporaries get their own locals. Speed is not the reason (the study's variant D).

          What: a pass over each lir::Func giving locals of one scalar type with disjoint live intervals the same slot (linear scan over statement positions; a loop extends an interval to its end), run before encoding, in the LIR interpreter too (one LIR for every backend).

          Seams: a new module in bench-lir, bench-wasm's frame_bytes, scripts/compiled-depth/. Tier: Sonnet.
        criteria:
          - The parity suite and the 5,000-seed sweep stay green
          - The PEG port's widest frame and compiled depth ceiling are recorded before and after
      - title: "bench-lir: a pass runner, checked after each pass"
        ref: passes
        blockedBy: [locals]
        desc: |
          Why: passes must be named, ordered and each held to bench-eval, so a failure names its pass; and a gate is trusted only once it has caught a wrong pass (Manuel's workbench scores its check this way).

          What: a pass is a name and a function over lir::Program; a pipeline is a list; the parity harness can run after each pass; a test-only deliberately wrong pass that the parity suite must reject; reusing locals is its first pass. Speed and size reported per pass with time.mjs, never gated.

          Seams: bench-lir (src/pass.rs, tests' lir_common), bench-wasm's engine (the pipeline it runs). Out of scope: any optimization beyond reusing locals. Tier: Opus (the pass contract).
        criteria:
          - The deliberately wrong pass is rejected by the parity suite, naming the pass
          - Each pass's speed and size are reported, not gated
      - title: "Plan the first optimization passes from the profile"
        blockedBy: [strings, see, passes]
        labels: [planning]
        desc: |
          Why: which passes pay depends on what the earlier leaves leave in the generated module's 20%.

          What: with the function names, profile peg, fm and the hooks; propose the first passes from the evidence, as a dated plan with a tasks block. Candidates now: constant folding with bench_lir::ops, copy propagation and dead locals, dup/drop pairing in lower/own.rs (where Perceus-style reuse would go), hoisting the hash of a loop-invariant string key, reusing a list built per call. Out: anything a profile does not name. Tier: Opus.
        criteria:
          - A dated plan proposes passes, each tied to a profile figure with its command
```

## Commands

Every figure above, in order:

```sh
cargo build --release -p wb-cli
cargo build --release --target wasm32-unknown-unknown \
  --manifest-path scripts/interp-speed/wasm-runner/Cargo.toml --target-dir target/interp-speed
node scripts/interp-speed/time.mjs --only peg --samples 3 --skip-interp --depth 100
zsh scripts/peg-profile/run.sh <dir> 3
cargo build --release --manifest-path scripts/peg-profile/counters/Cargo.toml --target-dir target/peg-profile
target/peg-profile/release/peg-counters <dir> base 20 50 100 200 400
target/peg-profile/release/peg-counters <dir> AB 400
node --cpu-prof --cpu-prof-interval 50 --cpu-prof-dir <prof> scripts/peg-profile/time-variant.mjs \
  <dir>/peg-AB.bench pegWork @<dir>/args-400.json @<dir>/args-400.json 400 400 --samples 5 --depth 100
node scripts/peg-profile/cpuprof-groups.mjs <prof>/*.cpuprofile 10
```

The toolkit facts come from its `README.md`, `packages/toolkit/README.md`, `packages/toolkit/docs/design.md` (sections 5 to 7), `apps/typed/README.md` and `src/backend/regalloc.ts`, `src/passes/pipelines.ts`, `src/check.ts`; the workbench's from its `README.md`, `corpus/book/04-provenance.md`, `17-agent.md` and `tools/`; the device figures from gb-riscv32's `ttmp/2026/12/04/GBRV-004--*/design-doc/03-intern-guide-stage-3-our-compiler-on-the-p4-under-quickjs.md` (sections 4.3 and 15).

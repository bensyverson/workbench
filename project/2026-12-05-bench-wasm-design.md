# Design: bench-wasm, Bench IR compiled to wasm at run time

*2026-12-05, session 53, leaf `5f7rUc` (wasm53), the design part only. A design doc; nothing here is built except a throwaway probe (below). Inputs: [the interpreter speed spike](2026-12-05-interpreter-speed-spike.md) and `scripts/interp-speed/` (its workloads and harness), [the CPU tier draft](2026-11-27-cpu-tier-draft.md) (the memory LIR, §4 to §5), [the language foundations](2026-12-04-bench-language-foundations.md) (§6 memory, §10 question 3, §11 exports), [the Rust core plan](2026-12-04-rust-core-migration-plan.md) (one wasm core, thin JS layer, zero crates, the size budget), [the IR design](2026-12-04-bench-ir-design.md) (traps, budgets, copy-on-write, the two interpreters and parity), the READMEs of `crates/bench-ir`, `crates/bench-rt`, `crates/wb-run` and `crates/wb-wasm`, `web/host.js`, `.githooks/pre-commit`, and the bench-ir parity tests (`tests/run_common/`, `tests/parity_ports.rs`). **VERIFIED** marks a claim checked against a file or by the probe; **Assumption** marks one that was not checked; the rest is design.*

## The short version

- **Lowering path: Bench IR → a memory LIR → wasm bytes.** The LIR is a small structured, scalar-only IR over one 32-bit linear memory: aggregates are flattened, heap values are explicit pointers with reference counts, and budgets, traps and failures are explicit operations. It is **shared with a later C backend** (the exports of foundations §11) and with a native **LIR interpreter** that holds the lowering to bench-eval in `cargo test`. The GPU does not use it: GLSL keeps bench-gpu's heap-free LIR.
- **Memory: the core's one linear memory, shared.** A generated module imports the core's `memory`; it owns no memory and no data segments. Its heap is a **region per run**: chunks the core allocates and frees as a whole when the run ends or traps. Inside the region, **reference counting with copy-on-write** gives value semantics (foundations §6; values are acyclic, so counts free everything). Records, tuples, optionals and non-recursive unions (closure unions included) are **flattened** into wasm locals and laid out inline in containers; lists, strings and recursive values are counted heap blocks. Bench values cross between the core's `Val` and compiled code only at an entry call's arguments and result, through **one layout codec**; between, they never cross.
- **Budgets: counted exactly, as bench-eval counts.** Steps, peak depth and cells live in a run block in the shared memory that compiled code and the core both update; **parity includes counts**, as the IR design already rules for every engine the IDE runs. Integer arithmetic is checked inline. A trap is a **status return**, never a wasm trap: it records its kind and a site id, and the core reports bench-rt's `Trap` with bench-eval's kind, file, span and function.
- **Natively, `wb` keeps the interpreters.** No embedded wasm engine (zero crates); the LIR interpreter runs compiled code's semantics natively for tests and `--engine lir`; native speed comes later from the C backend over the same LIR.
- **The boundary: the core calls compiled code through its own function table.** The core exports `__indirect_function_table` (linker flags `--export-table --growable-table`); the thin layer gains one import, `instantiate(bytes) → first slot`, which compiles synchronously in the Worker and puts the module's entries in the table; the core then calls an entry as a plain function pointer, with no JavaScript on the call path. Modules are cached by build key. **VERIFIED by the probe** in V8 (node 26), main thread and Worker: shared memory, shared table, imports of core exports, a memory grow after instantiation, and a budget trap without an exception.

  > **Amended 2026-12-06 (session 54, main thread, from rev54d's finding rWMg9M):** the entry call now goes through one thin-layer import, `call(slot, args, result)`, which wraps the table call in try/catch and returns -1 on a throw. A JavaScript exception (the engine's stack running out) cannot be caught in Rust and would cross the core, leaving a `RefCell` borrow held so every later call panicked. Calls inside compiled code stay wasm to wasm; only the entry has a JavaScript frame. A program whose depth budget times its widest frame passes a measured stack falls back before running (`Why::Stack`), and a throw that gets past that estimate repeats the run on the IR interpreter (`Why::Threw`). Passed over: no catch, with a conservative stack estimate (it pushed the FM voice and spotWork, 256 and 180 locals, onto the interpreter at the default depth budget). Revisit if many tiny entry calls make the JavaScript frame cost show.
- **The first slice** compiles what the optics port and the FM voice reach (numbers, vectors, records, unions, optionals, lists, strings as opaque values, loops, calls, failure, `inout`, bench-math), passes the optics port's 1,000 raw and 1,000 aimed rays and the `fm`, `spot` and `raw` workloads bit for bit with exact counts, and is **within 3x of warm JavaScript** on all three. Maps, sets, `Bytes`, string operations, recursive types and wb-run's hooks are the second slice. A program the compiler does not take runs on the IR interpreter.

## Why, and what must hold

The speed spike measured the faster interpreter at 64 to 190 times JavaScript on hot code, against a 3x bar; generated wasm compiles from `file://` and in an artifact (Ben, 2026-12-05). The FM synth misses real time at three voices; Lens Bench's spot view takes 81 to 107 ms a redraw in wasm. The hand-written Rust tracer runs the same rays at 0.75 to 0.8x JavaScript's time, so compiled code has room for budgets, checked arithmetic and reference counts and still meet the bar.

Rulings that bind this design (each restated in the leaves):

- **One Rust core, a thin JS layer that decides nothing, zero crates** ([the Rust core plan](2026-12-04-rust-core-migration-plan.md), "Rules that bind every leaf"; delivery decisions, "One Rust core").
- **Values only; reference counting with copy-on-write; values are acyclic** (foundations §3, §6, ruled 2026-12-04).
- **bench-eval is the reference; every engine the IDE runs counts exactly; exports run without budgets** ([the IR design](2026-12-04-bench-ir-design.md), "Budgets" and "The two interpreters, and parity").
- **Bench's own math, bit-exact native and wasm** (bench-math; no std `sin`).
- **The page's engine is the IR interpreter with heap frames; wasm compilation comes later and need not be real-time** (Ben, session 48, in the Rust core plan's "Artifact delivery"). Read here as permission to compile off the keystroke path, not a requirement to compile at publish; see question 4 for Ben.
- **No lasting JavaScript escape hatch.** Compiled code is Bench lowered, not JavaScript: the thin layer only instantiates.

**A premise this corrects.** The CPU tier draft's §4 chose "one bump arena per call, no reference counts, no copy on assignment", because its lists had JavaScript's reference semantics. Bench since became values-only (foundations §3), and foundations §6 ruled reference counting with copy-on-write. Without counts, value semantics would need a copy at every assignment that might later change; so this design takes the counts and keeps the draft's arena idea as the region per run, which bounds what a trap leaks. A correction note is added in place under the draft's §4.

## 1. The lowering path

| Option | For | Against |
|---|---|---|
| **A. IR → memory LIR → wasm** (recommended) | layout, flattening, counts, copy-on-write, budgets and traps are decided once, in a backend-neutral pass a native interpreter can test; the wasm encoder becomes near one-to-one; a C emitter later reuses all of it | one more IR to define and verify |
| B. IR → wasm directly | the fewest moving parts for one backend | every memory decision lives inside the encoder; the C export repeats them; nothing can run the lowering natively without a wasm engine (a crate) |
| C. IR → C, compiled by the host's C compiler | native speed for `wb` at once | not in the page; needs a C toolchain at run time; the page is the target that misses real time |

**The memory LIR** (crate `bench-lir`). What it is:

- **Scalars only**: `i32`, `i64`, `f32`, `f64`. Addresses are `i32` offsets into one linear memory. Lowering flattens every IR aggregate held in a local, a parameter or a result into scalar locals by one **layout function** (below); functions return several scalars (wasm multi-value, a struct in C).
- **Structured control**: `block`, `loop`, `if`, `br`, `br_if`, `br_table`, `return`, mirroring both wasm and C, so neither needs a relooper. The IR is already structured.
- **Memory operations** with a width and an offset: loads, stores, `copy`, `fill`.
- **Calls**: direct calls of LIR functions and calls of **imports** (bench-math's functions and the runtime's core services). No indirect calls: closure unions are unions with an `apply` switch, as in the IR.
- **Run-time operations as named nodes, not code**: `tick(site)`, `enter(site)`/`leave` (depth), `charge(n, site)`, `reserve`, `hold`/`settle`, `trap_if(cond, kind, site)`, `fail`, and the heap's `alloc`, `dup`, `drop`, `unique`. Each backend expands them (wasm: inline code and calls into a runtime prelude written in LIR; C: the same prelude). Keeping them named lets the verifier check that every counted function enters and leaves, and keeps the expansion one backend's business.
- **A verifier** (types, scopes, labels, every counted entry matched by a leave on every path that does not trap) and **a printer** whose text goldens compare, as bench-ir has.
- **Sites**: every node that can trap carries a site id into a table the lowering emits: (trap kind or kinds, file, span, function name). The core turns a site into bench-rt's `Trap`.

**Shared with the C backend: yes. With the GPU: no.** C takes the LIR as wasm2c takes wasm: memory is a base pointer and offsets, imports are C functions. The GPU path has no heap, no traps and f32 only (bench-gpu's LIR, from the IR's needs); folding it into this LIR would give the memory LIR a second, heap-free profile for no gain.

**The layout function** is defined once in `bench-lir` and used by the lowering, the dup and drop code it generates, the codec, and the LIR interpreter (the house rule on one definition across a seam):

| IR type | Flat (locals, params, results) | In memory (list items, boxed values) |
|---|---|---|
| `int` widths, `bool`, `Char`, enums | one `i32` | 1, 2 or 4 bytes at their width |
| `f64`, `f32` | one `f64` / `f32` | 8 / 4 bytes |
| `vec2`..`vec4` (of `f64` or `f32`) | n floats | n floats inline |
| records, tuples | their fields' slots, in declaration order | fields inline, naturally aligned, declaration order |
| `T?` | a presence `i32` and `T`'s slots (a pointer type may use null instead: an optimization, not slice 1) | a presence byte and `T` inline |
| unions (non-recursive), closure unions | a tag `i32` and an overlay: each case's slots mapped onto a shared pool of typed locals | a tag and the largest case's bytes |
| lists, `String`, `Bytes`, maps, sets | one `i32` pointer to a counted block | the pointer |
| a type that contains itself (a recursive union or record) | a pointer to a counted box holding the flat layout | the pointer |

Heap blocks: a list is `[count: u32][len: u32][cap: u32]` then its items at the item layout's stride; a string `[count][byte length][code point count]` then UTF-8 bytes (bench-rt's `String` is UTF-8, so the codec copies bytes); a box `[count]` then the value. Constants (a literal list, a string literal, an IR `Const`) are **immortal**: the core writes them into the region when the module is instantiated, with a count no `drop` reaches, and passes the module a table of their addresses.

## 2. Memory

### One linear memory or two

| Option | For | Against |
|---|---|---|
| **A. Import the core's memory** (recommended) | the core writes arguments and constants and reads results with no copy through JavaScript; one heap to size; works on wasm MVP | the module must not write anywhere the core did not give it: no active data segments, no own stack pointer |
| B. The module's own memory | isolation: a compiled bug cannot corrupt the core | every value crosses through JavaScript copies; the core cannot read the module's memory from Rust |
| C. Multi-memory (the module sees both) | isolation and direct access | Rust cannot emit multi-memory instructions for the core; support outside Chromium unknown (**Assumption**) |

**A**, with the rule that a generated module **has no memory, no data segments and no start function that writes memory**, and allocates only from the region the core gives it. A bug that breaks the rule is a core bug, as a panic is: the page restarts the core.

### The region per run

The core allocates **chunks** (Rust `Box<[u8]>`, never moved) and hands each one's address to the module through an import (`rt_chunk(min_bytes) → address`). Inside the chunks, an allocator in the runtime prelude (written in LIR, so the LIR interpreter runs the same code) serves size classes from free lists and large blocks from fresh chunks. When the run ends, or traps, the core frees every chunk at once. So:

- a trap needs no unwinding of counts: nothing leaks past the run;
- a long run frees as it goes (counts reach zero), so FM's state between steps stays bounded;
- the codec addresses region memory safely, as a chunk and an offset, with no `unsafe` outside the call site.

*An arena with no frees* (the CPU tier draft) was passed over: wb-run's long runs would grow without bound. *The core's Rust allocator through an import per allocation* was passed over: a trapped run would leak into the core's heap, and a cross-module call per allocation is slower than an inline free-list pop (**Assumption**; the probe measured an imported call at about 0.6 to 1 ns over an inline add, not an allocator).

### Reference counting and copy-on-write

- **Counts** live in each heap block's first word. `dup` increments, `drop` decrements and frees at zero, after dropping the block's heap fields. **Drop is iterative** (a pending-free stack in the region), because values can be deep (a recursive union of 100,000 levels) though never cyclic.
- **Ownership convention** (Lean's, simplified): parameters are **borrowed** (the caller keeps them alive; a callee that stores or returns one `dup`s it); locals and results are **owned**; reading a local into a call's argument costs nothing. Bench parameters cannot be assigned, so a borrowed parameter is never changed. **Assumption** that this holds for every parameter mode but `inout`; the lowering leaf confirms against LANGUAGE.md.
- **Copy-on-write**: a change through a place (`xs[i] = v`, `push`, a field of an item) first makes each heap block on the place's path **unique**: count 1 changes in place; a shared block is copied (its heap items `dup`ed) and the old one `drop`ped. So `push` in a loop is linear, as the interpreters' `Rc::make_mut` is, and a test asserts it by a copies counter, never a clock (the IR interpreter's `copies()` precedent).
- **`inout` is value-result**: the callee takes the place's flat slots and returns them updated, the caller stores them back. Bench's exclusivity is static and complete (foundations §2), so no alias can see the difference, and heap fields move without count traffic. A record too large for registers (the builder picks a threshold) gets a memory home in the region and is passed by address.
- **Later, not slice 1**: Perceus reuse, last-use moves (the IR design's "ownership pass"), borrow inference beyond parameters, a null niche for optional pointers.

### Values between the core and compiled code

| Option | For | Against |
|---|---|---|
| **A. A codec at the entry call** (recommended for slice 1): the core writes `Val` arguments into the region by the layout, calls, and reads the result and `inout`s back into `Val`s | one small piece of Rust, type-table driven; every existing caller (`Engine::execute`, `wb bench run`, the parity runner) works unchanged | an O(size) copy per entry call |
| B. Compiled code works on `Val` directly | no codec | `Val` is `Rc` enums with no stable layout; compiled code would call the core for every field read |
| C. Values stay resident in the region between calls; the core reads them only to hash, show or save, by walking the layout | no per-step copy; the state hash walks memory directly | needs a layout-to-canonical-binary encoder beside bench-rt's `Val` one, and wb-run engine-generic first |

**A now, C for wb-run's long runs** (slice 2). Inside a call, values never cross: compiled code calls the core only for bench-math (scalars) and, in slice 2, for primitives it does not implement (through the same codec, a bridge: layout to `Val`, bench-rt's primitive, `Val` to layout, with the run block's meter as the primitive's `CoreHost`). An entry has one uniform signature, `(args address, result address) → status`, so the core calls every entry through one function-pointer type.

## 3. Budgets, counts, checked arithmetic and traps

**Parity includes counts: yes.** The IR design rules that every engine the IDE runs counts exactly, and a trap's place depends on the counts anyway: the agree tests cut each budget one short and expect the same trap at the same span. So compiled code charges what `[decide.budgets]` charges, where bench-eval charges it:

- **steps**: one at each counted function's entry, after its arguments and defaults; one as each `for` pass begins and after a `while` test is true. Expanded inline: load, subtract, store, branch.
- **depth**: `enter` at a counted function's entry (raise the current depth, keep the peak, trap past the limit), `leave` on every exit.
- **cells**: the charges bench-rt's primitives make, at the same moments (`push` its one item, `+` what it adds, `map` and friends through the core bodies' `charge` and `reserve`, `hold`/`settle` around a place walk). Literals, copies and assignment are free. The lowering takes each charge from the IR node that makes the value; the parity tests at cut budgets are the check (the IR design: "an optimization that removes or moves a node must keep its charges; the verifier cannot see that").
- **The run block** (`#[repr(C)]` in the core, its address an imported global): steps left, cells left, current and peak depth, the held count, and on a trap its kind and site. Compiled code and the core's bridge both update it, so a primitive's charge and an inline charge meet in one place. The probe kept its step counter there and trapped at budget 10 with no exception (**VERIFIED**, V8).

**Checked arithmetic** (foundations §10, question 3). Integer `+ - *` are computed wide (`i64` for 32-bit types, or the sign test) and range-checked; `div` and `rem` test zero and the lowest value by −1 before the instruction, so wasm's own division trap never fires; conversions test whole and in range before truncating. Floats need no checks. **The cost is measured, not ruled out**: the speed leaf times the workloads with the checks and with a test-only switch that drops them, and the step charges likewise, so question 3 gets its number (the optics and FM workloads are float-heavy, so they will show the steps' cost more than the integers'; a counter-heavy integer workload is worth adding if the number is close).

**Traps and failure are status returns.** A function that can trap or fail returns an extra `i32` status first (0 ok, 1 failed with the failure value in its result slots, 2 trapped); a caller tests it after each call and passes a trap up. A trap records its kind and site in the run block. The entry returns the status, and the core makes bench-rt's `Trap { kind, file, span, function }` from the site table, so trap kinds and spans are bench-eval's by construction (`[decide.trap-span]`: a place's walk at the place, a core body's trap at the user's call).

| Option for traps | For | Against |
|---|---|---|
| **Status returns** (recommended) | MVP wasm everywhere; C has no exceptions, so the LIR models it once; deterministic; never unwinds the core's Rust frames | a test and branch after each call (predictable; part of what the speed leaf measures) |
| wasm `unreachable` | free on the fast path | unwinds through the core's Rust frames: the instance's state is then unsound, which the page treats as a panic and restarts |
| wasm exception handling, caught at the module's entry | free on the fast path, no core frames unwound | two encodings in browsers (legacy and `exnref`), support per browser not checked (**Assumption**); no C counterpart |

**The engine's own stack.** Compiled frames live on the wasm engine's stack, which the core cannot measure. The compiled engine runs only when the depth budget is at most a **measured ceiling** for compiled frames (the CPU depth measurement's method, `scripts/cpu-depth/`), and otherwise runs the IR interpreter, whose heap frames hold any depth. At the default depth of 372 this never falls back (**Assumption** until measured).

## 4. Natively: what `wb` does with compiled code

| Option | For | Against |
|---|---|---|
| **A. The interpreters natively; the LIR interpreter for tests and `--engine lir`** (recommended) | zero crates; the lowering (where layout, counts, copy-on-write and budget bugs live) is held to bench-eval at `cargo test` speed and debuggable with lldb; the CLI's speed stays the interpreters', which agents' test runs tolerate (the FM voice natively: 159 ms per second of audio on the tree walker) | `wb` gains no speed now |
| B. A wasm engine crate (wasmtime, wasmi) | runs the exact bytes natively | a dependency (Ben approves crates); wasmtime is very large; a pure interpreter (wasmi) is no faster than ours (**Assumption**) |
| C. A hand-written wasm interpreter in Rust | runs the exact bytes, zero crates | a second interpreter of a lower-level language, a binary decoder and validator to maintain, slower than the IR interpreter; tests the encoder only, which is the thin part |
| D. Native code generation (AArch64, x86-64) | native speed | two instruction sets, executable memory through `extern "C"` declarations of `mmap` and macOS's JIT write protection, much `unsafe`; large |
| E. The C backend from the same LIR, compiled by the host's compiler | native speed for `wb` and the exports foundations §11 wants (an Xcode project, a CLAP plugin) | a toolchain at run time for `wb`; belongs to the export work, not this leaf |

**A now; E later** gives `wb` native speed when the C export lands, from the LIR this design defines. **CI and parity**: `cargo test` runs the LIR interpreter as an `Engine` against bench-eval (the bench-ir `agree` harness, made engine-generic); `node --test` runs the real wasm through a test cdylib (`bench-wasm-check`, in the workspace so the gate builds it) that lowers, emits, asks its host to instantiate, runs both engines inside the wasm and compares in Rust, so JavaScript only instantiates (the rule that Rust tests never run Node holds both ways). The encoder's own unit tests check bytes for small LIR programs against goldens read by hand.

## 5. Instantiation and the boundary

**Who calls whom.**

1. The core lowers and emits a module's bytes (into its own memory) when a run needs compiled code: `wb bench run --engine wasm` today, a run's start after a build in slice 2.
2. The core calls its one new **import**, `instantiate(bytes, length) → first slot, or a negative code`, which the thin layer implements in a few generic lines: `new WebAssembly.Module(bytes)`, `new WebAssembly.Instance(module, { env: { memory, block, rt_chunk, … }, bench_math: { sin, … } })` with the core's own exports as imports, `table.grow(n)` and `table.set` for each entry. It catches every exception and returns a code, so nothing unwinds through the core.
3. The core calls an entry as `extern "C" fn(u32, u32) -> i32` from its slot. This is a `call_indirect` inside the core: no JavaScript on the path. The one `unsafe` (an integer to a function pointer) lives in `wb-wasm`, which already allows `unsafe` locally.
4. Compiled code calls the core's exports directly as imports (bench-math, `rt_chunk`, the slice 2 bridge). In V8 such a call cost the probe about 0.6 to 1 ns more than an inline add (**VERIFIED**, node only); that it is a direct wasm-to-wasm call in other engines is an **Assumption**.

> **Corrected 2026-12-06, session 54 (wasm54):** the import object is not one `env` bag. The lowering names bench-math's functions module `bench_math` (`bench_math.sin`, as `Program::imports` lists them), and the module's own imports are `env.memory`, `env.block` and `env.rt_chunk`; the earlier text said `env.bm_sin`. The thin layer resolves each *function* import generically: module `env` takes the core's export `<name>`, any other module takes the core's export `<module>_<name>` (`bench_math_sin`), so no workbench or math word is in `web/`. And the constants image (`Program::data`) is not written by the module (it has no data section): the core writes it at instantiation into a chunk it allocated, and lowers with `lower_at(.., data_base)` naming that chunk's address, because the core's memory is not the interpreter's (address 16 and up is Rust's). Shared write: `bench_lir::codec::place_data`.

**VERIFIED by the probe** ([`scripts/interp-speed/table-probe/`](../scripts/interp-speed/table-probe/): `lib.rs`, a stand-in core built for `wasm32-unknown-unknown` with `-C link-arg=--export-table -C link-arg=--growable-table` and the repository's stack size; `probe.mjs`, which assembles a module's bytes at run time; `node probe.mjs`, Node 26.13.1, 2026-12-05), in the main thread and in a Worker:

| Check | Result |
|---|---|
| a generated module imports the core's `memory`, its table, a global holding the run block's address and two core exports | instantiates; 349 bytes compiled and instantiated synchronously in 0.06 to 0.08 ms |
| the core calls the module's function through its own table (Rust function pointer from `table.grow` + `table.set`) | sums `core_sin` over a list the core made: equal to the bit to JavaScript's sum |
| the step budget runs out inside the compiled loop | returns 0, run block holds kind 1 and site 7; no exception |
| the core grows memory (64 MB) after the module was instantiated | the module sees the same memory; same answer |
| cost per call | core → compiled `call_indirect`: 2 to 7 ns; compiled → core import: 0.6 to 1 ns more than an inline `f64.add` (1.1 / 1.7 ns main thread, 0.5 / 1.5 ns Worker) |

**Not verified:** Safari, Firefox and a published artifact. These are MVP features (an imported memory, an imported global, `Table.grow` and `Table.set` with exported functions), and the artifact's CSP gates generated bytes as it gates any compile, which passed (**Assumption** for the rest; the page leaf's criteria check them). Also unchecked: that the real `wb_wasm.wasm` links with the two flags at no size cost.

**Synchronous, in the Worker.** The core already runs in a Worker (`web/host.js`); synchronous compilation is allowed there for any size. On the main-thread fallback (no Worker), Chromium limits synchronous compilation to small modules (**Assumption**: 4 KB), so the import returns its error and the core keeps interpreting. *An asynchronous request in the output frame* (compile, then an event when ready, the run interpreting meanwhile; parity makes the switch between steps invisible) was passed over for slice 1: more protocol, a state machine, and the first steps slow; it is right if synchronous compiles prove too slow (see the size line below) or the main-thread fallback must be fast.

**The module cache.** The core keeps the last few modules (eight, say; a decision for the builder) in an ordered map from a **key** to their slots and site table; an evicted module's slots are cleared through a second import (`release(first, n)`), which lets the engine collect it. The key is wb-run's build key once leaf `9vjOPg` lands; until then, sha256 of the emitter's version and the printed IR program (the printer is deterministic), which covers everything the code depends on. Nothing persists across page loads: compiling is cheap, and a `WebAssembly.Module` cannot be stored in every browser (**Assumption**). Shipping prebuilt bytes in a published or downloaded page (Ben's "ahead of time" option) is out of slice 1.

**Costs.** **Size**: `bench-lir` and `bench-wasm` together are estimated at 6,000 to 9,000 lines, about 100 to 150 KB gzipped at the page slice's ratio of about 17 KB per thousand lines (**Assumption**: `crates/wb-wasm/SIZE` is 499,416 bytes today, against a 1 to 2 MB budget). **Compile time**: the spike compiled a 30,793-byte, 2,000-function module in 0.9 ms in Chromium; the optics port is 354 lines, so its module should be tens of KB and compile in a few ms, plus the core's own lowering and emitting in wasm (**Assumption**; the page leaf measures both).

## 6. The first slice, and what is out of it

**In**: everything the optics port's `traceRay`, `aimedRay`, `atPlane`, `landed`, `launch` and the driver's `spotWork` and `rawWork` reach, and `fm.bench`'s `voice`: `int` widths with checked arithmetic, `f64`, `f32`, vectors and their operators, `bool`, enums, records, tuples, optionals, non-recursive unions and closure unions, `match`/`switch`, `for`, `while`, `loop`, `break`, `continue`, early `return`, counted calls and the core bodies (`map`, `findIndex`, ...) as ordinary LIR functions, default arguments, failure and `TryCall`, `inout`, lists (literals, `push`, index read and store, `count`, `for … in`, `+`, `Retype`, the capacity trap), strings as opaque values (literals, copies, `==`, held in records and lists), every bench-math function, the three budgets and every trap kind those forms raise. The optics `System` holds strings (`glass`, `errors`), which is why strings come in as values; no string operation is on the hot path.

**Refused in slice 1, run on the IR interpreter instead**: maps, sets, `Bytes`, string operations other than `==` and copy (`split`, `slice`, interpolation, `show`, `format`, ...), recursive types, the stage 2 hook forms (`p.<f>`, names, params), and any `Prim` without a lowering. The lowering returns `NotCompiled { form, span }`, never an internal error, and the engine picks the interpreter **per program** (mixing engines per function would marshal values at every call across the line).

> **Corrected 2026-12-06, session 55 (leaf `BBesb8`):** params are compiled now, and live: a top-level `<param>.value` and a Param held anywhere read the value the host set, from a param table in the constants image the core writes before each call (bench-lir's README, "Live params"). `==` on a value that holds a Param is still refused.

**Slice 2** (detailed after slice 1's findings): the primitive bridge (every remaining bench-rt primitive through the codec), maps, sets and `Bytes` (as counted layouts, or as core-held `Val` handles behind the bridge: a choice for that leaf), recursive types (boxed, iterative drop), string operations natively where the profile asks, the whole corpus and the random-program sweep compiling or refusing cleanly, and wb-run's hooks on a chosen engine with state resident in the region (option C above), which the FM synth as a Program needs.

**Later**: Perceus reuse and last-use moves; the C backend from the LIR (native `wb` speed and the exports); budgets off for exports; prebuilt modules in published pages; exception handling instead of status returns if the measured branch cost matters; the debugger stays on the IR interpreter (engines agree, so stepping there is faithful) and needs no compiled trace hook.

**The bar for slice 1.**

- **Parity**: through the `Engine` trait, against bench-eval: the value (by its debug form, so floats agree to the bit), the trap (kind, file, span, function) and the counts (steps, peak depth, cells), exactly. On the optics port's tests in `tests/parity_ports.rs` (1,000 raw and 1,000 aimed rays) and the three workloads at small sizes, each also with every budget cut one short of what the run used; natively through the LIR interpreter in `cargo test`, and through the real wasm in `node --test`. Plus every corpus and `rt!` program the slice compiles (the count compiled and each refusal's form reported), and the 200 fast `progen` seeds, compared where they compile.
- **Speed**: `node scripts/interp-speed/time.mjs` gains a compiled-wasm column; on one run, `fm`, `spot` and `raw` are each **at most 3x warm JavaScript**, printing the same sums and counts as the other engines (`-53239.61783505708` and 3,552 landed for `spot`; `-513470.63061259035` and 34,250 of 60,000 for `raw`; the FM sum bench-eval prints). Expected 1.2 to 2x (**Assumption**: the hand-written tracer's 0.75 to 0.8x plus counters, checks, counts and an imported `sin`).

## Calls for Ben

Each is a taste or policy call; the leaves build the recommendation unless Ben says otherwise.

> **Taken (main thread, session 53):** all four recommendations stand; none is a fork of the language. Ben may revisit any; question 2 would mean a dependency, which needs his yes.

| # | Question | Recommended | Passed over | When the other would be right |
|---|---|---|---|---|
| 1 | A program the compiler does not take: run it interpreted, or refuse it? | **Run it on the IR interpreter, and say so where costs are shown** ("interpreted: maps are not compiled yet", principle 9's costs you can see) | refuse to run; or fall back silently | refuse: if a workbench must guarantee real time (an audio part), refusing that part's slot is better than missing deadlines; a slot-level `compiled` requirement could come with the real-time tier |
| 2 | Native speed for `wb`: stay interpreted until the C backend, or approve a wasm engine crate? | **Stay interpreted; native speed comes with the C export from the same LIR** | wasmtime or wasmi (a crate); hand-written native codegen | a crate: if agents' CLI runs of hot code (rendering audio, sweeping rays) prove too slow before the C export is scheduled |
| 3 | Is a third engine (the LIR interpreter, test-only plus `--engine lir`) acceptable surface? | **Yes**: it is how the lowering is tested natively with no crate, and the C backend needs the LIR's semantics written down anyway | test only in node through the real wasm | node only: if the gate's time cannot take a second wasm cdylib build, or the LIR interpreter drifts from the encoder (the node tests would show it) |
| 4 | When to compile: at run time when a build changes (milliseconds, in the Worker), or ahead of time at publish (the session 48 note)? | **At run time, once per build key, never per keystroke**; prebuilt bytes later as an optimization | at publish only | publish only: if compile time in the page proves long, or a host forbids `wasm-unsafe-eval`, where the interpreter would run anyway |

No call here is a fork of the language: the memory model, counts and traps follow rulings already made.

## Risks

- **Counts are the hard part**, not speed. Cell charges at the right moment (batches, `hold`/`settle`, a core body's `charge`) took the IR interpreter several review rounds; the cut-budget parity tests are the net, and the LIR interpreter makes them cheap to run.
- **Flattened unions** with heap fields in overlaid slots need careful `dup`/`drop` per case; a mistake there is a leak or a double free that no value comparison sees. The region's allocator should count live blocks per run, and the parity runner should assert zero live blocks after a run whose result was read out.
- **A trap that unwinds through the core** (a stack overflow of compiled frames, a compiled bug that hits `unreachable` or reads out of bounds) kills the instance: the page restarts it with the text kept, as for a panic. The depth ceiling and status returns make this a bug, not a mode.
- **wb-run calls bench-eval directly today.** The FM synth as a running Program needs wb-run's hooks on a chosen engine (slice 2); until then compiled code serves entry calls (`wb bench run`, the page slice's chosen function), which is what the workloads measure.
- **The gate's order**: the JS tests run before the Rust gate builds wasm, so a node test of the compiled engine could run against a stale or missing build and skip quietly (`crates/wb-wasm`'s Traps already record this for `tests/size.rs`). The page leaf must make the node parity test fail, not skip, when its build is stale.

## The leaves

Not yet imported. The main thread imports this block under `5f7rUc` (`job import --parent 5f7rUc`); after that the tracker is the plan.

```yaml
tasks:
  - title: "bench-lir: the memory LIR, its layout function and its interpreter"
    ref: lir
    desc: |
      Why: bench-wasm lowers Bench IR to wasm through a memory LIR (project/2026-12-05-bench-wasm-design.md, sections 1 and 2), so layout, reference counts, copy-on-write, budgets and traps are decided once, backend-neutral, and tested natively. A later C backend reuses it. This leaf builds the LIR itself, before any lowering into it.

      What: a new crate `bench-lir` with: the LIR's data (scalar types i32 i64 f32 f64; i32 addresses into one linear memory; structured control: block, loop, if, br, br_if, br_table, return; loads, stores, copy, fill; direct calls and calls of imports; named run-time operations: tick, enter/leave, charge, reserve, hold/settle, trap_if with a kind and a site, fail, and the heap's alloc, dup, drop, unique); a site table (site id to trap kinds, file, span, function); a verifier and a deterministic printer with text goldens; the layout function (the table in the design doc's section 1) that maps a bench-ir type to its flat slots and its in-memory size, alignment, offsets and heap fields; the run block (steps left, cells left, current and peak depth, held count, trap kind and site); the region (chunks that never move, freed together at the run's end) and the runtime prelude written in LIR (size-class allocator, dup, iterative drop, unique, list growth); and an interpreter of the LIR over the region that reports bench-rt's `Trap` and `Counts`.

      Already decided (the design doc; do not reopen): values only, reference counting with copy-on-write, values acyclic (foundations section 6); traps and failures are status returns, never wasm traps; the region per run; parameters borrowed, locals and results owned; drop is iterative; one layout function used by every consumer.

      Seams: depends on bench-ir's type table (`TypeTable`, `Ty`) and bench-rt (`TrapKind`, `Trap`, `Counts`, `Budget`). No other crate changes. Other agents are working in bench-check, wb-run, wb-cli and reviewing bench-ir: read bench-ir, do not edit it.

      Out of scope: lowering from the IR (next leaf), the wasm encoder, any wasm build or JS.

      Open (the builder's call): whether `dup`/`drop` per type are generated LIR functions or interpreted from the layout; the size classes; the printer's syntax.

      Honor: zero crates; no std HashMap order in anything observable; never panic on any input (a bad id is an internal error, as bench-ir's interpreter does); TDD red first; the crate builds for wasm32-unknown-unknown; a README in the house shape with Traps.
    criteria:
      - "`cargo test -p bench-lir` passes: hand-built LIR programs for each node kind run on the interpreter with the expected values, and each verifier rule has a passing program and one that breaks it"
      - "Layout tests cover every bench-ir type kind in the design's table (sizes, alignment, offsets, overlaid union slots, heap fields) from one function"
      - "The prelude allocator, dup, drop and unique are LIR run by the interpreter: a test drops a 100,000-deep boxed chain on a 256 KiB thread without overflow, and a live-block counter returns to zero after every test run"
      - "A trap in the interpreter yields bench-rt's Trap with the site's kind, file, span and function, and Counts with steps, peak depth and cells"
      - "crates/bench-lir/README.md documents the API, the layout table, the run block, the status protocol and the verifier's codes"

  - title: "bench-lir lowering: scalars, aggregates, control, calls, failure and budgets"
    ref: lower-core
    blockedBy: [lir]
    desc: |
      Why: the first half of IR-to-LIR lowering, the forms with no heap, so counts and traps are held to bench-eval before memory enters. Serves the FM synth and Lens Bench (the optics port's scalar functions: `sag`, `atPlane`, `launch`).

      What: `lower(&bench_ir::Program, entries) -> Result<lir::Program, NotCompiled>` for: int widths with checked `+ - *` (wide compute or sign test, range check), `div`/`rem` testing zero and lowest-by-minus-one before the instruction, checked conversions; f64, f32, vectors and their operators; bool, Char, enums; records, tuples, optionals and non-recursive unions and closure unions flattened by the layout function (unions as a tag and overlaid typed slots); match/switch, for, while, loop, break, continue, return; counted calls with steps and depth charged as `[decide.budgets]` says (a counted function at entry after its arguments and defaults; a for pass as it begins; a while pass after its test is true; core bodies and apply uncounted); failure and TryCall through the status return; inout as value-result; bench-math functions as imports. Anything else is `NotCompiled { form, span }`, never internal. An `Engine` implementation that runs the LIR interpreter (`execute(entry, args, budget)`), with a minimal codec for scalar and flat arguments and results (the heap codec is the next leaf).

      Already decided: parity includes counts, exactly (the IR design, Budgets); trap kinds and spans are bench-eval's (`[decide.trap-span]`: a place's walk at the place, a core body's trap at the user's call); per-program fallback (a program with any refused form is not compiled).

      Seams: bench-ir's `tests/run_common/` `agree` harness compares tree and ir; make the comparison engine-generic (a third engine) without changing what tree-vs-ir tests assert. bench-ir is under review by another agent: put new harness code in bench-lir's tests and include bench-ir's files by path, as parity_ports.rs includes bench-eval's.

      Out of scope: lists, strings and every heap form (next leaf); wasm.

      Risks: the overlay of union slots with distinct types; the status test after every call that can trap.

      Honor: zero crates; never panic; TDD red first; spans and counts from the IR nodes, never re-derived.
    criteria:
      - "Every corpus and rt! program that bench-ir's interp_corpus runs and that uses only this leaf's forms agrees with bench-eval on the LIR engine (value by debug form, trap kind/file/span/function, steps, peak depth, cells), under the default budget and with each budget cut one short; the test prints how many compiled and each refused form"
      - "The 200 fast progen seeds run on the LIR engine where they compile, agreeing with bench-eval; the count that compiled is reported"
      - "Each checked integer operation and conversion has a test at its trap edge (overflow, division by zero, lowest by -1, not whole, out of range) agreeing with bench-eval"
      - "A program using a refused form lowers to NotCompiled naming the form and its span, and never to an internal error"

  - title: "bench-lir lowering: lists, strings, counts, copy-on-write and the entry codec"
    ref: lower-heap
    blockedBy: [lower-core]
    desc: |
      Why: the optics port and the FM voice keep lists (rays' points, envelopes, samples) and records holding strings; this leaf brings the heap in, with value semantics by reference counts and copy-on-write (foundations section 6), so both workloads compile.

      What: lowering for list literals, push, index read and store, count, for-in, `+`, Retype and the capacity trap; strings as opaque values (literals, copies, `==`, held in records and lists); dup and drop at copies, scope ends and overwrites with borrowed parameters and owned locals and results; unique (copy-on-write) on every heap block along a changed place's path; cell charges exactly where bench-rt charges them (push one per item; `+` what it adds; the core bodies' charge and reserve; hold/settle around a place walk; literals, copies and assignment free); immortal constants written by the core at instantiation; the codec (bench-rt `Val` to the region by the layout and back, for arguments, results and inouts), shared by the LIR engine and the wasm engine.

      Already decided: the design doc's section 2 (region per run, iterative drop, value-result inout, constants immortal, one layout function).

      Seams: bench-rt's `Val`, `Rec`; the core bodies in bench-ir's `core_bodies.bench` arrive as ordinary IR functions. The workloads: `crates/bench-eval/tests/ports/optics.bench` with `scripts/interp-speed/optics-driver.bench`, and `scripts/interp-speed/fm.bench`.

      Out of scope: maps, sets, Bytes, string operations beyond `==` and copy, recursive types (slice 2); wasm.

      Risks: a leak or double free in a union's overlaid heap slots, which no value comparison sees; hence the live-block assertion.

      Honor: as the previous leaf; a linear-push test asserts zero copies by a counter, never a clock.
    criteria:
      - "bench-ir's parity_ports optics tests (1,000 raw and 1,000 aimed rays, bit for bit) pass on the LIR engine against bench-eval, values, traps and counts, and with each budget cut one short"
      - "spotWork and rawWork at small sizes and fm.bench voice at a short duration agree with bench-eval on the LIR engine, counts included"
      - "After every parity run whose result was read out, the region's live-block count is zero"
      - "A 100,000-item push loop runs with zero copy-on-write copies (a counter), and a changed shared list is copied exactly once"
      - "Every corpus and rt! program using only slice 1's forms agrees on the LIR engine; the compiled count and each refusal are reported"

  - title: "bench-wasm: encode the memory LIR as a wasm module"
    ref: encode
    blockedBy: [lir]
    desc: |
      Why: the page runs compiled code as wasm the core generates at run time (design doc, sections 1 and 5). The encoder should be close to one-to-one with the LIR, because the lowering already decided everything.

      What: a new crate `bench-wasm` turning a `lir::Program` into module bytes: types, imports (the core's `memory`, an immutable i32 global holding the run block's address, `rt_chunk` and the other runtime imports, bench-math's functions under fixed names), functions, exports (one per entry, signature `(args address, result address) -> status`), no memory, no data segments, no start function, no own table. MVP wasm plus multi-value and bulk memory (copy, fill) (> **Corrected 2026-12-05, session 53:** and non-trapping float-to-int, `trunc_sat`, ruled in by the main thread; the lowering still range-checks every conversion first); expanding the named run-time operations inline or as calls into the prelude.

      Already decided: the module imports the core's memory and writes only region memory; traps are status returns (no `unreachable` on any path a program can reach); one uniform entry signature.

      Seams: bench-lir only. Can be built in parallel with the lowering leaves once the LIR exists.

      Out of scope: instantiation, JS, the core's exports (next leaf).

      Open: whether to use multi-value returns everywhere or an out-address past some count of slots (measure in the speed leaf).

      Honor: zero crates; never panic; the encoder's tests compare bytes of small programs against goldens read by hand; LEB128 and section layout tested at their edges.
    criteria:
      - "`cargo test -p bench-wasm` passes: byte goldens for a small program per LIR node kind, each read by hand"
      - "An emitted module for the optics port validates with WebAssembly.validate in node (a node test), has no memory, data or start section, and imports only the documented names"

  - title: "The compiled engine in the core: instantiate, the shared table, the cache and --engine wasm"
    ref: engine
    blockedBy: [lower-heap, encode]
    desc: |
      Why: the page must run Bench at compiled speed; this leaf wires the generated module into the core's wasm and the thin layer (design doc, section 5).

      What: the core's wasm links with `--export-table --growable-table` (in `.cargo/config.toml`'s wasm32 rustflags beside the stack size); one new import the thin layer provides, `instantiate(bytes, length) -> first slot or a negative code` (synchronous `new WebAssembly.Module` and `Instance` in the Worker, the core's exports as the module's imports, `table.grow` and `table.set` per entry, every exception caught and returned as a code), and `release(first, n)`; a compiled `Engine` that runs the codec, calls the entry through a function pointer from its slot (the one `unsafe`, in wb-wasm with a SAFETY comment), and reads the run block into bench-rt's Trap and Counts; the per-program fallback to the IR interpreter on NotCompiled, on an instantiate error, or when the depth budget exceeds a measured ceiling for compiled frames; a module cache keyed by build key, or until wb-run's build keys land (leaf 9vjOPg) by sha256 of the emitter version and the printed IR; `wb bench run --engine wasm` in wasm builds and `--engine lir` natively; a test cdylib in the workspace (`bench-wasm-check`) that runs the parity cases inside wasm against bench-eval and a node test that drives it.

      Already decided: the core calls compiled code through its own table, with no JavaScript on the call path; the thin layer decides nothing (every branch is about the browser); zero crates; compiled code never runs on the main-thread fallback unless instantiate succeeds there.

      Seams: `web/host.js` (the Worker driver), `crates/wb-wasm` (exports, the one unsafe call), `crates/wb-commands` (`--engine`), `.cargo/config.toml`, `.githooks/pre-commit` (build the check cdylib), `scripts/interp-speed/wasm-runner` (gains the instantiate import so time.mjs can use it). The probe this design ran is `scripts/interp-speed/table-probe/` (src/lib.rs, probe.mjs); the design doc's section 5 records what it showed.

      Out of scope: wb-run hooks on the compiled engine (slice 2); prebuilt modules in published pages.

      Risks: the JS gate runs before the Rust gate builds wasm, so the node parity test could run on a stale build; it must fail, not skip, when its wasm is older than its sources. The depth ceiling needs measuring per engine (method: scripts/cpu-depth/).

      Honor: the thin-layer rule (a review greps web/ for workbench words); a panic is a bug; the size budget in crates/wb-wasm/SIZE (report the gzipped delta).
    criteria:
      - "node --test runs the optics parity cases and the three workloads at small sizes through the real wasm against bench-eval inside the check cdylib: values, traps and counts agree, with each budget cut one short"
      - "`wb bench run <file> <fn> --engine lir` natively and `--engine wasm` in the wasm runner print the same result rows as `--engine tree`"
      - "A program with a refused form, an instantiate failure and an over-ceiling depth budget each run on the IR interpreter with the same result, and the run says it was interpreted and why"
      - "The cache returns the same slots for an unchanged program and releases evicted modules' slots (a node test)"
      - "The gzipped core's size change is reported against crates/wb-wasm/SIZE, and the compiled-frame depth ceiling is measured and recorded with its command"

  - title: "Compiled Bench within 3x of JavaScript: the workloads timed, in node and in the page"
    ref: speed
    blockedBy: [engine]
    desc: |
      Why: the leaf's goal (parent 5f7rUc criterion U1G): the optics and FM workloads run compiled within 3x of JavaScript, matching bench-eval. The speed spike (project/2026-12-05-interpreter-speed-spike.md) measured the interpreters at 64 to 190x.

      What: `scripts/interp-speed/time.mjs` gains a compiled-wasm column through the wasm runner; runs on fm, spot and raw; a test-only emitter switch that drops checked arithmetic and another that drops step charges, timed once each, to answer foundations section 10 question 3 with numbers; the page slice runs a compiled function from file:// in Chromium and Safari and in a published artifact (Ben opens the artifact); a dated findings doc with the table, the reproduce commands, the compile and emit times in the page, and what slice 2 should change.

      Already decided: the parity bar (design doc, "The bar for slice 1"); compiled code counts exactly in the IDE (no budgets-off product mode).

      Seams: scripts/interp-speed/ (README, time.mjs, wasm-runner), the page slice's chosen-function view.

      Out of scope: optimizing past the bar; slice 2's forms.

      Open: if a workload misses 3x, profile before changing the design: the likely costs are the step charges, the status test after calls, and the imported sin; the design's options for each are in the design doc.

      Honor: every figure names its tool, flags and the machine's load (uptime), per the interp-speed Traps; compare ratios within one run.
    criteria:
      - "One time.mjs run shows fm, spot and raw each at most 3x warm JavaScript in the compiled column, printing the same sums and counts as bench-eval (spot -53239.61783505708 with 3,552 landed; raw -513470.63061259035 with 34,250 of 60,000; fm bench-eval's sum)"
      - "The cost of checked arithmetic and of step charges on each workload is measured and recorded (with and without, same run)"
      - "A compiled function runs in the page from file:// (Chromium and Safari) and in a published artifact opened by Ben, giving the interpreter's result"
      - "A dated findings doc in project/ records the timings, the commands, the page checks, compile times, and the edits slice 2's leaves need"

  - title: "bench-wasm slice 2: the rest of Bench compiled, and wb-run's hooks on the compiled engine"
    ref: slice2
    blockedBy: [speed]
    desc: |
      Why: slice 1 compiles what the optics port and the FM voice reach; Programs (wb-run's init and step), the PEG playground (strings, recursive unions, maps) and the rest of the gallery need the remaining forms, and the FM synth as a running Program needs its hooks compiled. To be detailed from slice 1's findings before work starts (split into leaves then).

      What is known: the primitive bridge (layout to Val, bench-rt's primitive with the run block as its meter, Val to layout) for every primitive without a native lowering; maps, sets and Bytes, either as counted layouts or as core-held Val handles behind the bridge (the leaf's choice, by measurement); recursive types boxed with iterative drop; native string operations where the profile asks; the whole corpus and the 5,000-seed prerelease sweep compiling or refusing with no internal error; wb-run running hooks on a chosen engine with state resident in the region and the state hash computed from the layout (design doc section 2, option C).

      Open: maps' representation; whether wb-run's per-step cost (hash, codec) or the FM synth's step rate (per sample or per block) dominates once code is compiled; this depends on wb-run's driver leaf (e8cGfo) and build keys (9vjOPg).

      Honor: the same parity bar as slice 1, extended to hooks (scripted runs' state hashes equal on every engine).
    criteria:
      - "A plan for slice 2 is written from slice 1's findings and its leaves imported under this one before any build starts"
```

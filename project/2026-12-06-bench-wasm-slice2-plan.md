# Plan: bench-wasm slice 2, the rest of Bench compiled and wb-run's hooks on the compiled engine

*2026-12-06, session 55, leaf `hgMskr` (plan55), under `5f7rUc`. A plan; nothing here is built. Inputs: [the bench-wasm design](2026-12-05-bench-wasm-design.md) (sections 1, 2 and 6; option C of "Values between the core and compiled code"), [slice 1's findings](2026-12-06-compiled-bench-parity-findings.md), [the speed spike](2026-12-05-interpreter-speed-spike.md), [the Rust core plan](2026-12-04-rust-core-migration-plan.md) ("Order, and why"), the READMEs of `crates/bench-lir`, `crates/bench-wasm`, `crates/bench-ir`, `crates/bench-rt` and `crates/wb-run`, `crates/bench-lir/tests/lower_seeds.rs` and `lower_ports.rs`, `crates/wb-run/src/run/instant.rs`, `crates/bench-rt/src/value.rs`, `crates/wb-base/src/omap.rs`, `kit/bench/LANGUAGE.md` (`[map.*]`, `[decide.equality-keys]`, `[decide.budgets]`) and [the backlog's "optimizing compiled Bench"](backlog.md). No measurement was run for this plan; every number below is quoted from the docs named beside it.*

## The short version

- **Maps and sets are counted layouts in the region, not core-held `Val` handles.** Settled from the docs, not by a measurement: a handle keeps the map's values as `Val`s in the core, so every read of a value that holds a list, a string or a tree copies that value across the bridge (O(size) per read), where a counted layout reads a pointer and adds a count. The PEG port's memo map holds parse trees (`peg.bench`: `Hit { end, node: Node? }`), so a handle would make memoized parsing pay a subtree copy per lookup. `Bytes` is already a list of `u8` in the layout table and stays one.
- **The primitive bridge** carries every bench-rt primitive that has no native lowering: the arguments are read from the region into `Val`s by the shared codec, bench-rt's primitive runs with the run block as its meter, and the result is written back. One import, `env.rt_prim`, served by one Rust implementation in bench-lir that the LIR interpreter and the core's wasm export both call. A bridged primitive counts and traps exactly as the interpreters do, because it is the same code.
- **Recursive types are boxed** (the layout table already boxes them; the prelude already drops iteratively). Slice 2 lowers making, reading, matching and changing a boxed value, and makes the codec, equality and hashing iterative so a 100,000-deep value never deepens a stack.
- **Strings**: `==`, order and `count` go native with the equality leaf; every other string operation goes through the bridge, and the measurement leaf lowers natively only the ones a workload's profile shows the bridge costing.
- **wb-run calls hooks through an engine seam** with three implementations (bench-eval, the IR interpreter, the compiled engine, plus the LIR interpreter natively for tests). On the compiled engine the state and the Program value `p` stay **resident in a region that lives as long as the run's build**, and the state hash is computed **from the layout by bench-rt's own canonical encoder**, made generic over a value reader, so there is one definition of the hashed bytes.
- **The parity bar extends to hooks:** a scripted run (the seeded scenario, the stage 2 dogfood legs, an FM-shaped Program) gives the same record on every engine: the init hash, every step's instant and hash, the emitted records and where it stopped, at the default budget and with each budget cut one short.
- **The corpus and the 5,000-seed prerelease sweep compile or refuse with no internal error.** Today none of the 200 fast seeds compiles, because each holds a map, a set or `Bytes` (`lower_seeds.rs`).

## What slice 1 left, and what it found

Slice 1 compiles what the optics port and the FM voice reach and meets its bar: compiled code runs at 1.17x to 1.85x warm JavaScript, and checked arithmetic and step charges cost nothing measurable (findings, `time.mjs --strip --samples 5`). The lowering refuses, with `NotCompiled { form, span }`: maps, sets, `Bytes`, recursive types, string operations beyond `==`, `+` and `concat`, `prim show`, the `nameType` primitive, `change` other than `push`, string order and list `==` (bench-lir README, "Lowering from Bench IR"). Live params are compiled since `BBesb8` (a param table in the constants image; a `Param` record carries a reference slot). The page's core hosts the compiler (`1fef5794`), so the page's settled run is compiled code.

What the findings ask of slice 2: time a heap-heavy workload before judging the allocator; profile the first run's cost (about 25 ms in WebKit to check, lower, encode and instantiate). The first is in this plan (the measurement leaf). The second is parked in the backlog with the rest of the optimization work, and this plan only records the number for hook programs.

wb-run calls bench-eval directly today (`bench_eval::Program::hook` in `run/instant.rs` and `run/epoch.rs`), hashes the state with bench-rt's `state_hash` after every step, and takes checkpoints of the state as `Val`s. bench-ir already lowers a Program's hooks (`lower_program`) and runs them on the IR interpreter; `tests/parity_packages.rs` holds the four stage 2 dogfood legs (data and langplay, the PEG playground) to bench-eval on both engines. So the IR side of hooks exists; the seam in wb-run and the compiled side do not.

## Decisions

### 1. Maps, sets and `Bytes`

| Option | For | Against |
|---|---|---|
| **A. Counted layouts in the region** (recommended) | a value inside a map is a region value like any other: a read is a load and a `dup`, never a conversion; copy-on-write, `drop` and the live-block count work as for lists; the state hash walks the map's memory like the rest of the state; the LIR stays self-contained for the later C backend | the most code: a block layout, key hashing and equality generated per key type, an index, the codec, and every map form's charges |
| B. Core-held `Val` handles behind the bridge | little code: bench-rt's `OrderedMap` and its primitives already count and trap correctly | every read or write of a value that holds heap data converts it across the bridge (O(size)); `dup`/`drop` of a handle becomes an import call; the state hash calls back into the core per map; two heaps per run; ties the LIR to bench-rt's `Val` for good |
| C. Handles for scalar-valued maps, layouts for the rest | each case at its cheapest | two representations of one type kind, chosen by the value type: every consumer (codec, hash, equality, copy) handles both |

**A.** The deciding argument is structural, not a constant factor: B's cost per access grows with the size of the value read, and the founding and non-founding workloads keep heap values in maps (the PEG port's memo holds trees; the data legs' rows hold strings; the FM trial's `p.operator` holds records). A measurement would only price how bad B is. What remains open inside A is measured by the map leaf: the size at which a map builds its hash index, and the hash function.

**The layout, decided here** (the map leaf builds it; each item is the builder's to refine with a reason):

- A **map block** is `[count][len][cap][index]` (four `u32` words; `index` is a pointer to a separate counted index block, or 0), then `cap` **entries** from `items_at`, each entry laid out as the tuple `(K, V)` by the layout function, in insertion order. A **set** is the same block with no value (`V` is `Unit`, zero bytes). So `for (k, v) in m` reads an entry as a tuple, and the codec, `rt_kids` and `rt_unique` treat the entries as a list's items.
- **Lookup** scans the entries while `len` is small and uses the index past a threshold (the builder measures it on the PEG workload; 8 is the starting guess). The index is open addressing over entry positions, built lazily and dropped on a copy (copy-on-write rebuilds it on the copy's next lookup).
- **Removal keeps insertion order**: entries after the removed one move down by one (`Copy`), and the index is rebuilt or patched. This is O(n), as bench-rt's `OrderedMap::remove` is, so no count differs between the engines.
- **Keys compare as SameValueZero** (`[decide.equality-keys]`: `nan` equals `nan`, `-0` equals `0`, inside records, lists and tuples too), so the key hash normalizes `-0` and every NaN before hashing. Records, lists and tuples may be keys (`[rec.equality]`), so key hashing and equality are generated per key type, from the equality leaf.
- **Cells and traps** are bench-rt's: a stored new key charges one cell, `keys` and `values` charge their length, a place that adds several keys charges them together once it is walked (`[decide.budgets]`; the IR already lowers `KeyMissing` and the lazy `default:`, bench-ir README, "Lowering").
- **Map `==` ignores order, the hash does not** (bench-rt `eq_one` against the binary form's "map entries are in insertion order"): two maps with the same entries in another order are equal and hash differently, as on every other engine.
- **`Bytes`** is the layout table's list of `u8`. Its literal, constructor, `count`, index, `for … in`, `+` and `==` are native; its other primitives go through the bridge.

### 2. The primitive bridge

| Option | For | Against |
|---|---|---|
| **A. A bridge through `Val`** (recommended): read the arguments from the region by the codec, call bench-rt's primitive with a `CoreHost` whose meter is the run block, write the result into the region | one copy of every primitive (the house rule that made bench-rt shared): a bridged primitive cannot drift from the interpreters; the corpus compiles at once | an O(size) copy of the arguments and result per call; a cross-module call |
| B. Lower every primitive natively in LIR | fastest | about seventy primitives written a second time, each a parity risk (`format`, `show` of floats, `split`, `sorted`); months of work before the corpus compiles |
| C. Refuse programs that use an unlowered primitive (today) | nothing to build | most of the gallery stays interpreted |

**A, as the default for every primitive without a native lowering**, with native lowerings for the hot ones (maps' and sets' own forms, string `==`, order and `count`, and what the measurement leaf's profile names). How it works:

- The lowering emits a call of one import, `env.rt_prim(prim, site, args, result) -> status`, with the primitive's number in a table the lowering writes into `lir::Program` (so the bridge resolves the number to the bench-rt name and the argument and result types without guessing), the call's site, and two region addresses laid out by the layout function.
- **One implementation**, in bench-lir (a new module beside `codec.rs`), over the `CodecMem` trait: the LIR interpreter's import host calls it natively, and the core's wasm exports it as `rt_prim`, which the thin layer resolves generically (`env.<name>` is the core's export `<name>`), so `web/` gains no line.
- **Its meter is the run block**: `charge` behaves exactly as the LIR's `Charge` (a held count while a hold is open, then the cells trap), `guard` as `Reserve`, `trap_at` writes the kind and the call's site and returns status 2. The run block's operations become Rust functions in `run_block.rs`, so the bridge and any Rust consumer share one expansion.
- **Allocation from inside a call.** Writing the result needs region blocks while compiled code is running. In wasm the core calls the module's exported `rt_alloc` (a nested call, as the codec already makes between calls); in the LIR interpreter an import must be able to call back into the machine. Recommended: give the interpreter's `Imports` access to the machine for a nested call. *Passed over*: a Rust twin of the prelude's allocator (a second definition of the allocator; the live-block counter would catch drift, late). The bridge leaf's builder may choose the twin if the nested call proves unsound, and says why.
- **Re-entrancy in the core** is the main risk. The compiled call already crosses the core once (`rt_chunk`), and session 54 found a held `RefCell` borrow that broke every later call after a throw (rWMg9M, now the `call` import's try/catch). The bridge must reach the running program's type table and primitive table without borrowing what the outer call holds: the outer call publishes a context for the duration of the call and clears it on every exit path, including a throw.
- **A primitive that calls back into Bench code** (`CoreHost::call_value`) is refused by the bridge (`NotCompiled`). The higher-order core functions are already Bench bodies (`core_bodies.bench`), so the builder confirms that none remains and records it.

### 3. Recursive types

The layout table already gives "a nominal type that holds itself without passing a list, string, map or set" one `i32` pointer to a counted box, and the prelude has `rt_kids` and `rt_unique` per box kind and an iterative drop (bench-lir README, "The layout table", "The region and the prelude"). Slice 2 lowers the forms over them: making a boxed record or case (allocate, store the flat value), a field read and a `switch` through the box, a place write through boxes (each box on the path made unique, as lists are), and `==` (with the equality leaf). **Iterative everywhere a value's depth is the program's choice**: the codec (both ways), equality, key hashing, and the canonical encoder's reader walk a pending stack, never host or wasm recursion. *Passed over*: recursion bounded by the depth budget (a 100,000-deep tree is a legal value made by a loop, and its depth is not the program's call depth).

### 4. Equality, order and hashing on heap values

List `==` and string order are refused today; maps need key equality and hashing; recursive values need `==`. One leaf builds them together, generated per type as `rt_kids` is: **IEEE `==`** (`[rec.equality]`) and **SameValueZero** (keys, `contains`, `indexOf`, `Set(<xs>)`), a **key hash** consistent with SameValueZero, and **string order** by code point (UTF-8 byte order gives the same answer). Comparison walks a pending stack in the region, like drop. The bar is bench-rt's `eq_one` and `val_cmp` exactly, including today's typed-name value behavior; issue `MKqGjz` (Ben's ruling that typed-name values of two types never compare) will change bench-rt and the compiled code together, and the parity tests will show the compiled side's change is needed.

### 5. String primitives

Native: `==`, `!=`, order, `count` (the block's header holds the code point count), and the existing `+` and `concat`. Everything else (`split`, `slice`, `chars`, `trim`, `replace`, `startsWith`, `show`, `format`, `join`, ...) goes through the bridge. **The measurement leaf profiles** the PEG workload and the stage 2 legs' hooks on the compiled engine and lowers natively only a string primitive whose bridge time is a large share of a workload that misses its bar; anything else is recorded for the backlog's "primitives first" stage. *Passed over*: lowering a fixed list of string operations up front (the PEG port reads text through a list of code units, `Ctx { units: [int] }`, so its hot path may not touch string primitives at all; the profile decides).

### 6. wb-run's hooks on a chosen engine

**The engine seam (leaf `run-seam`).** wb-run calls `clock`, `init`, `step` and `text` through one trait that it owns, with an implementation per engine: bench-eval (today's behavior), the IR interpreter (`bench_ir::lower_program` and `Interp`), and later the compiled engine and natively the LIR engine. The engine holds the state and gives back, on request, its hash, its `Val` (for `state()`, `text()`, `outputs()`, checkpoints and JSON) and the step's event outputs and `Rng`. bench-eval stays the build-time engine for every engine choice: it builds constants, evaluates a value input's default (cold, and it reads params live), and judges a param rebuild. A param set reaches every engine in use. **Fallback is per build, in a chain**: compiled, else the IR interpreter, else bench-eval (a Program the IR does not lower, such as the FM trial's `.clamped()`), with the reason kept where the run reports its engine. The host chooses the engine (`RunOptions`), and `wb bench play` gains `--engine`.

*Passed over*: wb-run calling bench-rt's `Engine` trait directly (it has no notion of a resident state or of hooks' `inout`s, and a hook-shaped API on it would grow every engine); the compiled engine implementing the trait in bench-wasm (bench-wasm would depend on wb-run, the wrong direction). wb-run gains dependencies on bench-ir, bench-lir and bench-wasm, all workspace crates; the host passes its `Compiler`, which the page's `Session` already owns.

**Resident state (leaves `resident` and `hooks`).** On the compiled engine a run's build owns a **session**: the module (all the build's hooks are entries of one module), a region that **outlives each call** and is freed when the build leaves force or the session is discarded, a **home** for `p` written once (the Program's constant, as `Interp::program_value()` gives it) and a home for the state. A call copies the homes' flat slots into its argument area (parameters are borrowed, so the callee never frees them); `step`'s `inout` state comes back in its result slots and is stored into the home, with no codec. The per-step codec traffic is only the step's ports: event lists, value inputs, `Time`, `Rng` in, and event outputs and `Rng` out.

- **The run block's counters reset per call; its allocator state does not.** Steps, cells, depth and the trap record start over at each hook call (wb-run's budget is per call); the bump pointer, chunk end, free lists and live-block count belong to the session.
- **The hash** after `init` and each step is bench-rt's canonical binary form, written by **bench-rt's own encoder made generic over a value reader** (leaf `encoder`): a reader over `Val` (today's behavior, byte for byte) and a reader over a layout in the region (in bench-lir), walking the checked type and the IR layout together. The IR's differences from the checked types are the reader's to bridge: a name is a string, a ranged number its base, a typed-name value the transparent union in form-byte order (bench-ir chose that order to match), a `Param` record's reference slot is skipped (the hash sees the copy, as bench-rt rules), a builder's trailing `$name` field is not part of a state. *Passed over*: reading the state out to a `Val` every step and hashing that (an O(size) allocation per step; kept as the tests' oracle); a second canonical encoder in bench-lir (two definitions of the hashed bytes, which only the parity tests would hold together).
- **Checkpoints stay `Val`s**, read out of the home when wb-run takes one (once per `checkpoint_every`, 1 s of T by default) and written back on a restore. *Passed over*: a checkpoint as a `dup` of the home's blocks inside the region (O(1), but the region then holds the timeline and a trap's discarded region would take the checkpoints with it). The door stays open: the trait hides how an engine keeps a checkpoint.
- **A trap or a throw discards the session's region.** A hook changes the state in place where it holds the only count, so after a trap the home may be half changed. wb-run already knows how to get the last good state back: restore the nearest checkpoint and replay to the last instant that stepped, on the engine that continues (the compiled one after a trap; the IR interpreter after a throw, `Why::Threw`). The replay's hashes must match the recorded ones; a difference is an internal error. *Passed over*: holding an extra count on the state during each step (so a trap leaves it intact), which makes every step copy each block it changes: O(size of what changes) per step, defeating copy-on-write for a state with a large list or map.
- **The module cache key stays the sha256 of the emitter version and the printed IR**, for hook modules too. Slice 1 planned to key by wb-run's build key once `9vjOPg` landed; that would be wrong: a param rebuild builds new constants without moving the build key (wb-run README, "The key does not move for a param rebuild"), so a module keyed by it would keep stale constants. The printed IR holds the constants and the params section.

> **Settled while building `resident` (leaf `efz4L8`, 2026-12-06), where the plan above left a detail open:**
>
> - **A home is a value in memory format, not a list of flat slots.** The args and result areas already hold a hook's arguments and results by the layout function, so a call copies the home's bytes to the args area and a `step`'s state comes back from the result area by copying its bytes into the home: one `read_bytes` and `write_bytes`, no codec. *Passed over*: homes as flat slots (a second layout of the same value, and a store/load pair per slot to reach the args area).
> - **Lend instead of a second wrapper family.** The entry wrapper drops the value parameters the host made, and `text(state, p)` and every hook's `p` are value parameters, so the session adds one count to the top-level blocks a home lends before the call (`Resident::lend`, a load and a store each) and the wrapper's drop takes it back. The lowering and the wrapper are unchanged, so a hook's compiled code is the same in a session and in a plain call. *Passed over*: a borrowing wrapper variant (`entry$<hook>` that does not drop; a second wrapper to keep in step with the first) and an immortal `p` (it would need the constants image to hold the Program's value in memory format; the codec's write is simpler and the home's count is 1).
> - **`Resident` is written once over `ResidentHost`**, the memory and entry calls of one backend (bench-lir), so the interpreter's session and the compiled one cannot differ in protocol. The interpreter's `LirSession` owns its `Region` and builds a `Machine` around it per operation (`Machine::resume`, `into_region`): `Machine<'p>` borrows its program, and a session that held both would borrow itself. *Passed over*: making `Machine` own an `Rc<Program>` (it reaches the program through `&'p` in every frame).
> - **One session per module at a time.** A module's run block holds its session's allocator state and is the address the module was instantiated with, so two sessions on one cached module would share it. A second `session_open` on a held module is `Why::Resources`; the module is free again when the session is closed, trapped or thrown. *Passed over*: instantiating a module per session (the whole compile cost again for a rewind that rebuilds the same program).
> - **Regions belong to the backend** (`Backend::region_open/select/free`): `run_free` frees every chunk of the run, and every plain call starts with it, so a session's chunks need their own list. `rt_chunk` serves the selected region. wb-wasm's change is this and nothing else (a third chunk list and an owner on each chunk); `web/` is untouched.
> - **A session is opened for a depth budget.** The compiled stack bound (`fits_stack`) is per call in a plain run; a session checks it once at open for the depth it will be used with, and a call carrying more is `CallError::Over`. wb-run's budget is fixed per run, so this is the budget it opens with.
> - **The reader mirrors the codec, not the checked types.** `LayoutReader` answers every `ValueReader` question as `ValReader` would of the `Val` the codec reads from the same bytes (the IR's types already say a name is a string, a typed-name value a tagged union, a ranged number its base), so there is no second mapping from checked types to layouts to keep right. Its handle is `(IR type, shape, address)`; the layouts are made once per root type (`Lays`).
> - **The seeded scenario's `step` draws from the `Rng`**, which the lowering still refuses (`change next`), so the scenario cannot run in a session yet; its state type is held to the Val reader through its `init`, `text` and `clock` hooks and generated states, natively and in wasm. The run through a session waits for `next` to lower.
> - **Not built (the brief's DO NOT BUILD):** anything in `crates/wb-ui` and `web/`; wb-run (leaf `4t2h3R`), whose engine seam wraps `LirSession` and `Compiler::session_*`.

> **Settled while building `hooks` (leaf `4t2h3R`, 2026-12-06):**
>
> - **The compiler reaches the run through `RunOptions<'a>`** (`compiler: Option<CompilerRef<'a>>`, a `&'a RefCell<Compiler>` that `Host::compiler` already gives), so the options stay `Copy` and no host leaks a `'static`; `Run` keeps it for rebuilds. *Passed over*: an `Rc<RefCell<Compiler>>` in the options (not `Copy`; `Host::compiler` hands out a borrow, not an `Rc`) and a thread-local registry.
> - **`EngineKind::Lir` and `EngineKind::Wasm` are two kinds over one session protocol**, each falling back to the IR interpreter then bench-eval, the reasons joined. *Passed over*: one `Compiled` kind that picks the backend by host (a test could not ask for the interpreter's session where a compiler exists).
> - **The existing redo mechanism is the recovery.** `recover` already restores a lost state by `set_state(base)` and replaying the kept steps, comparing hashes; a discarded session answers `state() == None` and `set_state` opens a session again. So a trap on the compiled engine needed no new machinery in the timeline, and the plan's "restore the nearest checkpoint and replay" is the run's base state (re-taken every 64 steps and at each checkpoint restore), as `redo.rs` has it.
> - **Not done:** the seeded scenario cannot run on `lir`/`wasm` because its `step` draws from the `Rng` (`rng.next()`, "change next" in bench-lir's refusals); criterion `GoR` waits for that lowering, and until then the run falls back to the IR interpreter with the reason (tested).

> **Corrected 2026-12-06 (lir59, leaves `4t2h3R`, `SRn2lN`, `PbAbwX`):**
>
> - **"One session per module at a time" was wrong as a rule.** A rebuild to a new text of the same program lowers to the cached module while the build in force, a cached trial and the parked builds all hold sessions, so every such run fell back to the IR. Closing the old epoch's session first (the preferred fix) would have needed each of those to be read out and reopened lazily from `&self` reads and under the trial cache; instead each session keeps its own copy of the run block's bytes and the compiler swaps them in when a different session of the module is used (`bring_in`). The state, `p` and the allocator's chunks were already per session (the region).
> - **`rng.next()` is lowered** (bench-lir `lower/rng.rs`, inline mulberry32), so the seeded scenario runs compiled and its golden text holds on the tree, the IR, the LIR engine and the compiled engine through the real wasm (`crates/bench-wasm-check/tests/run_parity.test.mjs`). The "Not done" bullet above is therefore done.
> - **A failed checkpoint write discards the session** (`Resident::set_state`), and `Hooks::set_state` answers a bool that `rewind` and `recover` turn into N004. A partial `codec.write` leaked blocks (probe: 9 live blocks left after one refused write); no safe release of a half-written value exists, so the region goes.

### 7. The parity bar, extended to hooks

Every engine the IDE runs gives the same **run record** for a scripted run: the init hash, every rebuild's init hash, every step's instant and hash, the count of steps, where it stopped, and the emitted records; at the default budget and with each of steps, depth and cells cut one short of what a step used (the trap at the same instant, with the same kind, file, span and function). The scripts: wb-run's seeded scenario (`tests/seeded/`, whose golden text `tests/golden/seeded.txt` every engine must produce), the stage 2 dogfood legs (`tests/dogfood_legs.rs`: data and langplay), and an FM-shaped Program written for this (below). Natively on tree, IR and the LIR engine in `cargo test`; through the real wasm in `node --test` (the `bench-wasm-check` cdylib or wb-run's `wasm_replay` example, failing, not skipping, on a stale build). And the region check: after a long steady-state run, the live-block count is what the homes hold, not growing with steps.

**No FM synth Program lowers today**: the FM trial's `fm.bench` (`scripts/bench-lang-trial/checked/modules2/`) uses `.clamped()`, which bench-ir refuses. The hooks leaf writes an FM-shaped fixture with placeholders' freedom: a demand-clock voice manager taking key events, and a tick Program whose `step` renders a block of samples with an operator chain into its state. It serves the parity bar and the per-step measurement.

### 8. The corpus and the sweep

Every program of bench-ir's `interp_corpus`, the three ports (optics, PEG, calc), the stage 2 packages' hooks (`parity_packages`) and every seed of the 200 fast and the 5,000 prerelease seeds (`lower_seeds.rs`, seeds 1,000 to 6,000) **lowers or refuses with `NotCompiled`, never an internal error, and agrees with bench-eval wherever it compiles**, values, traps and counts. Each remaining refusal is in a list in bench-lir's README with its reason (build-time-only forms such as `site` never reach the LIR, because bench-ir refuses them first). The lowered corpus runs through real wasm in node (`tests/lowered/run.mjs`, today run by hand; the corpus leaf decides whether it joins `npm test`, weighing its churn).

## Where the door to optimization stays open

Ben's order (backlog, "optimizing compiled Bench"): first the primitives, then passes over the IR or the LIR, starting from compiler-toolkit. Slice 2 plans no optimization leaf, and keeps both stages cheap to start:

- **Each bridged primitive is one table entry.** Replacing it with a native lowering changes no caller and no other primitive; the bridge counts calls and time per primitive (a debug counter in the session, read by the measurement leaf), so the primitives stage starts from a ranked list.
- **The map index is a separate block behind a threshold**, so its hash function, probing and threshold can change without touching the map's layout, the codec or the encoder's reader.
- **Passes have one home.** Slice 2 adds no backend-specific meaning: every new form is LIR the encoder writes one to one, so inlining, folding, hoisting and copy removal later work on the LIR and serve wasm and C alike. The ownership rules stay in `lower/own.rs`, where Perceus reuse and last-use moves would go.
- **Compile cost is recorded per hook program** (lower, encode, instantiate), beside slice 1's 25 ms first run in WebKit, so the profiling the backlog parks starts from numbers for Programs as well as functions.
- **The resident session hides how state and checkpoints are kept**, so an in-region snapshot (O(1) checkpoints) can replace read-out checkpoints without a change to wb-run.

## Riders

Issues that fit a leaf's files, each to be closed by that leaf:

- **`7QhRmB`** (a rebuild turns a held Param in the state into a plain copy) and **`txGFtI`** (a rebuild drops a port-per-declared-name's held values and queues) ride `run-seam`: both are in `run/rebuild.rs`, which the seam reworks as it moves the state behind the trait.
- **`2l5qzg`**, in part: "a failed hash does not stop the run" and "replay does not compare `StepHash.inputs`" ride `run-seam` (the hash moves behind the trait; the parity bar compares records); "binary decode accepts a ranged number out of range and a name that is not a name" rides `encoder` (`binary.rs`). Its other items (`max 0`, `Param<int>` saturation, schema names across files) stay open.
- **`UfPvZX`** (bench-ir's verifier does not check `Program::params`) rides `corpus`, which owns the sweep-up and is the leaf with the least contention for a small bench-ir change.
- **Not riders**: `MKqGjz` (a ruling's work in bench-check and bench-rt; the equality leaf mirrors whatever bench-rt does), `5CQHE2` (bench-check), `Tzsnle` (`wb bench play`'s edges, not engine work).

## Order, and file ownership

Two chains run side by side, and two small leaves start at once:

- **The bench-lir chain** (one writer of `crates/bench-lir/src/lower/` at a time, serial): `bridge`, `rec`, `eq`, `maps`, `corpus`. The bridge comes first because it lets the most corpus programs compile and its run-block functions are used by everything after; recursive types before equality, so equality covers boxes once; maps last, since they need equality and hashing.
- **The wb-run chain**: `run-seam` (wb-run only; it can start now: `sm4O4Z` landed in `3f837d40`), then `hooks` once `resident` exists.
- **At once, in parallel**: `peg-time` (`scripts/interp-speed/` only) and `encoder` (`crates/bench-rt/src/binary.rs`).
- **Then** `resident` (bench-lir's engine and codec, bench-wasm's engine, wb-wasm's backend) after `maps` and `encoder`; `hooks` after `resident`, `run-seam` and `corpus` (the legs' hooks need every form); `measure` last.

Contention to carve: the bridge's wb-wasm export and `resident`'s wb-wasm backend change sit in files split55 owns for `Vd0SZh` (the run off the editor's worker; `web/`, `wb-core`'s session, `wb-wasm`, `wb-abi`, `wb-bundle`): dispatch those parts after `Vd0SZh` integrates, or route the export through an integration note. `peg-time` and `measure` both edit `scripts/interp-speed/`, but never at once.

A roster that fits the order: agent 1 (Opus) takes `bridge`, then agent 2 (Sonnet) `rec`, `eq`, `maps` in turn (one owner of bench-lir's lowering, resumed while under its context line), agent 3 (Sonnet) `corpus`; agent 4 (Opus) `run-seam`; agent 5 (Sonnet) `encoder` then `peg-time`; agent 6 (Sonnet) `resident` then `hooks`; agent 7 (Sonnet) `measure`. The main thread recarves as findings arrive.

## Risks

- **Counts at the bridge.** A bridged primitive inside a place walk (a hold open) must add to the held count, not charge; a bridge that charges directly breaks the cut-budget tests only for that shape. The tests that cut cells one short catch it if the corpus has the shape, so the bridge leaf adds a case.
- **Re-entrancy.** The core is called back while its outer call is running (section 2); a borrow held across the call panics later calls, as rWMg9M showed. Every exit path, a throw included, must clear the bridge's context.
- **Map parity is order-sensitive in the hash and order-free in `==`**: a map leaf that builds a sorted or hashed entry order passes every value test and fails every hash test. The criteria name both.
- **Resident state across a trap.** A test that only checks the trap's report misses a half-changed state shown by `text()` afterwards; the hooks leaf's criteria check `state()` and `text()` after a trapped step.
- **The FM synth's step rate.** Whether it steps per sample or per block is its audio port's design ("audio buffers out", in the Rust core plan's "What Bench must express before each rewrite"), not slice 2's. A per-sample step would pay a hash and a log entry per sample (44,100 a second, each a 32-byte hash kept in the record): `measure` records the per-step fixed cost so that design can choose.
- **The sweep may find what the corpus does not**: generated programs combine maps of maps, sets and `Bytes` with lists and `inout` in ways no hand test does. The corpus leaf owns the fixes; a bug in a form another leaf built goes back to that leaf's area with a regression seed in `parity_seeds`-style.

## Calls for Ben

None. Every decision above follows a ruling already made (values only, counts, one Rust core, bench-eval the reference, every engine counting exactly); none is a taste or philosophy fork. Two things for him to know: slice 1's plan to key the module cache by wb-run's build key is reversed here (section 6), and the page's offering of the IR interpreter as a user choice (a findings question) stays outside slice 2.

## The leaves

Not yet imported. The main thread imports this block with `job import --parent hgMskr`; after that the tracker is the plan, and `hgMskr`'s own criterion is marked when the import lands.

```yaml
tasks:
  - title: "A PEG workload in time.mjs: the PEG port against peg-run.js, on every engine"
    ref: peg-time
    desc: |
      Why: slice 1 timed only float-heavy code (fm, spot, raw). Slice 2 compiles heap-heavy code (maps, strings, recursive trees), and its findings asked for a heap-heavy workload before anyone judges the allocator or a map's costs (project/2026-12-06-compiled-bench-parity-findings.md, "What slice 2 should change"). The map leaf needs it to pick its index threshold, and the measurement leaf needs it for the slice's speed bar. Serves the PEG playground, a non-founding workbench.

      What: `scripts/interp-speed/time.mjs` gains a `peg` workload: the PEG port (`crates/bench-eval/tests/ports/peg.bench`, a parse driven by a driver function in the style of `optics-driver.bench`, parsing a generated input at a small and a large size) against its JavaScript original (`examples/gallery/playground/langplay/peg-run.js`, the same grammar and input, in process, warm). Each row prints a result that shows the engines did the same work (the parse tree's size or a checksum). The compiled row must not throw when the program falls back: it prints "interpreted: <form>" until the PEG port compiles, and the timing then.

      Already decided: the method of the existing rows (difference of medians at two sizes; JS warm in process; `uptime` beside a recorded run; ratios compared within one run), scripts/interp-speed/README.md.

      Seams: `scripts/interp-speed/` only (time.mjs, README, a new driver `.bench` file). The wasm runner is its own Cargo workspace (README Traps).

      Out of scope: any change to the compiler or the interpreters; tuning the port.

      Open (the builder's call): the input generator (deterministic, sized by one number) and which grammar of the port's tests to use.

      Tier: Sonnet.
    criteria:
      - "`node scripts/interp-speed/time.mjs --only peg` prints JS, tree, ir, wasm tree, wasm ir and compiled rows (the compiled one saying it was interpreted and why while the port does not compile), each with the same result checksum"
      - "scripts/interp-speed/README.md lists the workload, its unit and its JS twin, and one recorded run with its command and uptime is in the README or a findings doc"

  - title: "bench-rt: the canonical binary encoder over a value reader"
    ref: encoder
    desc: |
      Why: wb-run hashes the state after every step with bench-rt's canonical binary form (`binary::state_hash`). On the compiled engine the state stays resident in region memory between hook calls (project/2026-12-06-bench-wasm-slice2-plan.md, section 6), and its hash must be the same bytes on every engine. One encoder that reads values through a trait keeps one definition of those bytes; a second encoder over memory would be a twin the type checker cannot hold to the first. Serves the FM synth and the PEG playground as running Programs.

      What: `bench_rt::binary`'s encoder (and `state_hash`) reads the value through a reader trait instead of matching `Val` directly: the type walk, the schema and the bytes stay where they are; what a value is at each step (an integer, a float's bits, a string's bytes, a list's length and items, a record's fields, a case and its fields, a map's entries in order, a set's members, a name's text, a typed-name value's form byte, a ranged number's base) comes from the reader. A reader over `Val` gives today's bytes exactly. The layout reader is not built here (leaf `resident` builds it in bench-lir); this leaf makes it possible and documents the trait in bench-rt's README.

      Already decided: the format does not change (no `binary::VERSION` bump; every golden in `tests/encodings.rs` unchanged); encoding stays iterative with no depth limit; zero crates.

      Rider (issue 2l5qzg, part): decode accepts a ranged number outside its range and a name that is not a name, though the README says decode refuses anything not canonical. Red test first; refuse both.

      Seams: `crates/bench-rt/src/binary.rs` (and a new file for the trait if it reads better); bench-rt's README. No other crate changes behavior; callers of `state_hash` and `encode` keep their signatures or gain a generic one beside them.

      Out of scope: the layout reader; decode over a reader (nothing needs it yet).

      Tier: Sonnet.
    criteria:
      - "`cargo test -p bench-rt` passes with every binary golden and the pinned state hash unchanged, and a test encodes the same values through the trait's `Val` reader and the old entry point with equal bytes"
      - "Decoding a ranged number outside its range and a name that is not a name is refused, each with a red-first test"
      - "bench-rt's README documents the reader trait: what a reader must give at each type kind, and that the bytes are defined once, here"

  - title: "bench-lir: the primitive bridge for every primitive without a native lowering"
    ref: bridge
    desc: |
      Why: the lowering refuses any bench-rt primitive it does not lower natively (`split`, `slice`, `show`, `format`, `join`, `sorted` on a list of strings, ...), so most of the corpus and every gallery Program run interpreted. A bridge runs bench-rt's own primitive on values read from the region, so a bridged primitive counts and traps exactly as the interpreters do. Design: project/2026-12-06-bench-wasm-slice2-plan.md, section 2, and project/2026-12-05-bench-wasm-design.md, "Values between the core and compiled code". Serves the PEG playground (its error messages and `escapeShow` use string primitives) and Lens Bench.

      What: the lowering emits, for a `Prim` with no native lowering, a call of one import `env.rt_prim(prim, site, args, result) -> status`, with the primitive's number in a table the lowering writes into `lir::Program` (bench-rt name, argument types, result type). One Rust implementation in bench-lir (a new module beside `codec.rs`) reads the arguments with the shared codec into `Val`s, calls bench-rt's primitive (`CoreHost::core_call_named`) with a `CoreHost` whose meter is the run block, writes the result back by the layout, and returns 0, 1 or 2. The LIR interpreter serves the import natively; the core's wasm exports `rt_prim`, which the compiled engine's module imports. The run block's operations (`charge` with an open hold, `reserve`, the trap record) become Rust functions in `run_block.rs` that the bridge uses, matching the LIR's `Charge`, `Reserve` and `TrapIf` exactly.

      Already decided: one copy of every primitive (bench-rt's); the thin layer resolves `env.<name>` to the core's export `<name>` generically, so `web/` gains no line; a primitive that calls back into Bench code (`CoreHost::call_value`) is refused with `NotCompiled` (the higher-order core functions are Bench bodies already); traps are status returns, never wasm traps.

      Open (the builder's call, with a reason recorded in bench-lir's README "Decisions"): how the bridge allocates result blocks while compiled code runs. Recommended: the module's exported `rt_alloc` in wasm, and a nested call into the machine from the LIR interpreter's import host. Passed over unless that proves unsound: a Rust twin of the prelude's allocator.

      Risks: re-entrancy. The core is called back while its outer call holds state; session 54 found a `RefCell` borrow held across a throw that broke every later call (rWMg9M). The outer call publishes the bridge's context (type table, primitive table, memory) for the call's duration and clears it on every exit path, a throw included. A bridged primitive inside a place walk (an open hold) must add to the held count; add a corpus case that cuts cells one short there.

      Seams: `crates/bench-lir/src/lower/` (the `Prim` dispatch in `expr_heap.rs` and `arith.rs`), a new bridge module, `interp.rs`/`machine.rs` (the import host's access), `run_block.rs`, `codec.rs`; `crates/bench-wasm/src/engine.rs`; `crates/wb-wasm` (the `rt_prim` export). wb-wasm and `web/` belong to split55's `Vd0SZh` until it integrates: land the wb-wasm export after it, or hand the export to the integrator as a note. Also count bridge calls per primitive in a debug counter the measurement leaf can read.

      Out of scope: native lowerings of primitives (the equality, map and measurement leaves); maps, sets, `Bytes`, recursive types.

      Tier: Opus: it carries design (re-entrancy into the core, allocation from inside a call).
    criteria:
      - "Every corpus program whose only refusal was a primitive now compiles and agrees with bench-eval on the LIR engine (value, trap kind/file/span/function, steps, peak depth, cells), at the default budget and with each budget cut one short; `lower_corpus` prints the compiled count before and after"
      - "A bridged primitive that traps (a cells trap inside `split`, a capacity trap) reports bench-eval's kind and span, including inside an open hold, on the LIR engine and through the real wasm (a bench-wasm-check case)"
      - "A throw out of compiled code during a bridged call leaves the core usable: the next call runs and agrees (a node test)"
      - "bench-lir's README documents the bridge (the import, the primitive table, the meter, allocation, what it refuses) and the decision on allocation with the option passed over"

  - title: "bench-lir: recursive types boxed, with iterative codec, drop and walks"
    ref: rec
    blockedBy: [bridge]
    desc: |
      Why: the PEG playground's parse trees (`Node` in `peg.bench`), expression trees and any recursive union are refused by the lowering, so those programs run interpreted. The layout table already boxes a nominal type that holds itself (one `i32` pointer to a counted box) and the prelude already has `rt_kids`/`rt_unique` per box and an iterative drop; the lowering of the forms over boxes is what is missing. Design: project/2026-12-06-bench-wasm-slice2-plan.md, section 3. Serves the PEG playground.

      What: lowering for making a boxed record or union case (allocate the box, store the flat value), a field read and a `switch`/`IsCase` through a box, a place write through boxes (each box on the path made unique, as lists are), and copies, scope ends and overwrites with the existing ownership rules (`lower/own.rs`); the codec reads and writes boxed values both ways without host recursion (a pending stack), so a 100,000-deep value crosses at the entry call on a small stack.

      Already decided: boxed, counted, copy-on-write, iterative drop (project/2026-12-05-bench-wasm-design.md, sections 1 and 2); values are acyclic, so counts free everything; a value's depth is never bounded by the depth budget, so every walk over a value is iterative.

      Seams: `crates/bench-lir/src/lower/` (expressions, places, switch), `codec.rs`, the layout's `box_contents`/`is_boxed`. Same files as the bridge leaf: run after it.

      Out of scope: `==` on recursive values (the equality leaf), maps.

      Tier: Sonnet.
    criteria:
      - "The PEG port's tree-building functions and the corpus's recursive-union programs compile and agree with bench-eval on the LIR engine, values, traps and counts, at the default budget and each budget cut one short"
      - "A 100,000-deep boxed value is made by a loop, passed out through the codec and back in, and dropped, on a 256 KiB thread, with zero live blocks after"
      - "A change through a shared boxed value copies each box on the path exactly once (the copies counter), and one held once changes in place"

  - title: "bench-lir: equality, order and key hashing on heap values"
    ref: eq
    blockedBy: [rec]
    desc: |
      Why: list `==` and string order are refused today; maps need SameValueZero key equality and a consistent hash; recursive values need `==`. One leaf builds them together so maps, `contains`, `indexOf` and `==` share one definition per type. Design: project/2026-12-06-bench-wasm-slice2-plan.md, section 4. Serves the PEG playground (memo keys are records holding a string) and Lens Bench.

      What: generated per type, as `rt_kids_<h>` is: IEEE `==`/`!=` (`[rec.equality]`) and SameValueZero (`[decide.equality-keys]`: `nan` equals `nan`, `-0` equals `0`, inside records, lists and tuples too) for every type the lowering lays out, boxes included; a key hash consistent with SameValueZero (normalize `-0` and every NaN first); string order by code point; native `count` of a string from its header; `contains`, `indexOf`, `lastIndexOf` on lists natively over the SameValueZero compare. Every comparison of heap values walks a pending stack in the region, never host or wasm recursion.

      Already decided: the bar is bench-rt's `eq_one` and `val_cmp` exactly, typed-name values included as bench-rt treats them today (issue MKqGjz will change bench-rt and this together; the parity tests show where). `==` on a type that holds a `Param` stays refused (bench-lir README, "Live params").

      Seams: `crates/bench-lir/src/lower/`, `prelude.rs` (the generated functions). After the recursive-types leaf, same files.

      Out of scope: maps and sets themselves (next leaf).

      Open (the builder's call): the hash function (fast, deterministic, the same in every backend; documented with the reason).

      Tier: Sonnet.
    criteria:
      - "List, string, tuple, record, optional, union and boxed-value `==` and string order agree with bench-eval on the LIR engine across the corpus and a generated set of edge values (`nan`, `-0`, empty, nested, 100,000-deep), counts included"
      - "SameValueZero `contains`/`indexOf` agree with bench-eval on `nan` and `-0` inside records and lists"
      - "Comparing two 100,000-deep equal values runs on a 256 KiB thread"

  - title: "bench-lir: maps, sets and Bytes as counted layouts"
    ref: maps
    blockedBy: [eq, peg-time]
    desc: |
      Why: every generated sweep program, the PEG port's memo, the stage 2 legs' rows and the FM trial's operator map hold maps or sets, so none of them compiles. Maps and sets are counted layouts in the region, not core-held `Val` handles: a handle would copy every value that holds heap data across the bridge on each read (project/2026-12-06-bench-wasm-slice2-plan.md, section 1, decided). Serves the PEG playground and the FM synth.

      What: the layout of section 1, built: a map block `[count][len][cap][index]` then entries in insertion order, each laid out as the tuple `(K, V)`; a set is the same with no value; lookup scans while small and builds an open-addressing index (a separate counted block, dropped on a copy) past a threshold; removal keeps insertion order (later entries move down; O(n) as bench-rt's `OrderedMap::remove`). Lowered: map and set literals and empty constructors, read (`<V>?`), store (a new key charges one cell), the `default:` place and its lazy default as bench-ir lowers them (`KeyMissing`, the parents' defaults, keys added by one place charged together once walked), `remove`, `count`, `contains`, `keys`, `values` (charging their length), `insert` on a set, `Set(<xs>)`, `for` over a map (entries) and a set, `==` (order-free, as bench-rt), copy-on-write on every map on a changed place's path, `rt_kids` and `rt_unique` for map and set blocks, and the codec both ways (`Val::Map` and `Val::Set` in insertion order). `Bytes` is the layout table's list of `u8`: its literal, constructor, `count`, index, `for`, `+` and `==` are native, its other primitives bridged.

      Already decided: insertion order is observable (the binary form, `keys`, `for`), so entries stay in insertion order; map `==` ignores order while the hash does not; SameValueZero keys and the key hash from the equality leaf; cells as `[decide.budgets]`.

      Open (the builder's call, measured): the index threshold (8 is the starting guess) and the probing scheme, timed with `time.mjs --only peg` and recorded with the command.

      Seams: `crates/bench-lir/src/layout.rs` (map and set blocks replace `LayoutError::NotLaidOut`), `prelude.rs`, `lower/`, `codec.rs`; the progen generator's programs (`crates/bench-ir/tests/progen/`) are the sweep this unlocks.

      Risks: a map whose entries are reordered (sorted, hashed) passes every value test and fails every hash: the codec test compares insertion order.

      Tier: Sonnet (the layout is decided in the plan; escalate only if the index design must change).
    criteria:
      - "Every map, set and Bytes form in the corpus and the 200 fast progen seeds compiles and agrees with bench-eval on the LIR engine, values, traps and counts, at the default budget and each budget cut one short; `lower_seeds` reports how many compile (today 0 of 200)"
      - "A map round-trips through the codec with its entries in insertion order, after removals too, and two maps with the same entries in different orders are `==` on every engine"
      - "A 100,000-key insert loop runs with zero copy-on-write copies, and a change to a shared map copies it exactly once (the copies counter); zero blocks are live after each read-out"
      - "The index threshold and probing are recorded in bench-lir's README with the time.mjs command that chose them"

  - title: "Compile or refuse: the corpus, the ports, the stage 2 packages and the 5,000-seed sweep"
    ref: corpus
    blockedBy: [maps]
    desc: |
      Why: slice 2's coverage bar (project/2026-12-06-bench-wasm-slice2-plan.md, section 8): every program the kit tests lowers to the LIR or refuses with `NotCompiled`, never an internal error, and agrees with bench-eval where it compiles. The forms leaves land each form against its own tests; this leaf sweeps everything at once and fixes what the combination finds. Serves the PEG playground (the langplay legs) and Lens Bench.

      What: run and fix until clean: `lower_corpus` (bench-ir's `interp_corpus` programs), `lower_ports` (optics, PEG, calc), the stage 2 packages' hooks on the LIR engine (bench-ir's `parity_packages` legs through a LIR-engine twin of its harness), `lower_seeds`' 200 fast seeds and its prerelease sweep of seeds 1,000 to 6,000 (run that one file once, `cargo test -p bench-lir --test lower_seeds -- --ignored`), and the lowered corpus through real wasm (`tests/lowered/run.mjs`). A failing seed found by the sweep is kept as a fast regression case. Each refusal left is listed in bench-lir's README with its reason.

      Rider (issue UfPvZX): bench-ir's verifier checks `Program::params` (each `konst` in range and its constant a `Param`-kind record); a rule row in bench-ir's README, red test first.

      Already decided: the parity bar (values by debug form, traps by kind/file/span/function, steps, peak depth, cells, with each budget cut one short); per-program fallback.

      Seams: bench-lir tests and whatever lowering file a fix needs (the forms leaves are done by now; this is the one writer); `crates/bench-ir/src/verify.rs` for the rider; `crates/bench-wasm/tests/lowered/`. Decide whether the real-wasm corpus run joins `npm test` (weigh fixture churn against coverage) and record the decision.

      Out of scope: hooks with resident state (leaf resident); speed.

      Tier: Sonnet.
    criteria:
      - "`lower_corpus`, `lower_ports` and a LIR-engine run of the stage 2 packages' hooks pass with zero internal errors; each prints its compiled count and every refused form, and every remaining refusal has a README line with its reason"
      - "All 200 fast seeds compile and agree with bench-eval; the prerelease sweep of 5,000 seeds compiles or refuses with no internal error and agrees wherever it compiles (the run's count recorded in the leaf's note)"
      - "The lowered corpus runs through real wasm in node with the interpreter's answers"
      - "bench-ir's verifier refuses a bad `Program::params` entry (red first), with a rule row in its README"

  - title: "wb-run: hooks through an engine seam, with bench-eval and the IR interpreter"
    ref: run-seam
    desc: |
      Why: wb-run calls bench-eval directly (`bench_eval::Program::hook` in `run/instant.rs` and `run/epoch.rs`), so a Program's `init` and `step` can never run compiled. The FM synth as a running Program, the PEG playground's langplay Program and every gallery Program need their hooks on a chosen engine. This leaf builds the seam and proves it with the two interpreters, before the compiled engine exists. Design: project/2026-12-06-bench-wasm-slice2-plan.md, section 6.

      What: a trait wb-run owns through which it calls `clock`, `init`, `step` and `text`, with the engine holding the state and giving back on request its hash, its `Val` (for `state()`, `text()`, `outputs()`, JSON and checkpoints), and a step's event outputs and `Rng`. Two implementations: bench-eval (today's behavior) and the IR interpreter (`bench_ir::lower_program` for the Program's hooks, `Interp`, `p` = `Interp::program_value()`). bench-eval stays the build-time engine whatever the choice: constants, a value input's default (evaluated at step time, reading params live), and the param-rebuild judgment; a param set reaches every engine in use. Fallback per build in a chain (the requested engine, else the IR interpreter, else bench-eval), the engine in use and the reason reported by the run. `RunOptions` names the engine; `wb bench play` gains `--engine tree|ir` (and later lir and wasm).

      Already decided: hooks cannot fail (`[settle.hook-shapes]`); the run is a pure function of its record, so a replay on another engine gives the same hashes; wb-run depends on workspace crates only (bench-ir now, bench-lir and bench-wasm in the hooks leaf); the trait hides how an engine keeps a state and a checkpoint (the compiled engine keeps them resident; leaf hooks).

      Riders: issue 7QhRmB (a rebuild turns a Param held in the state into a plain copy: carry state across a rebuild as values, or re-link references, and test that a held Param reads the new value after it); issue txGFtI (a rebuild drops a port-per-declared-name's held values and queued events; red test first); issue 2l5qzg, two items: a failed hash marks the run stopped, and replay compares `StepHash.inputs`.

      Seams: `crates/wb-run/src/run.rs`, `run/instant.rs`, `run/epoch.rs`, `run/rebuild.rs`, `run/timeline.rs`, `replay.rs`, a new engine module; `crates/wb-commands/src/bench_play.rs` for `--engine`. wb-run's README (API rows, Decisions).

      Out of scope: the compiled and LIR engines (leaf hooks); resident state.

      Open (this leaf's to decide, recorded in wb-run's README with the option passed over): the trait's exact shape; how checkpoints ask the engine for a state and restore one; how the run reports its engine (a field, a `Note`).

      Tier: Opus: it carries design (the trait across rebuilds, checkpoints and params).
    criteria:
      - "wb-run's seeded scenario gives `tests/golden/seeded.txt` on both bench-eval and the IR interpreter, and the timeline and driver seeded properties pass on both"
      - "The stage 2 dogfood legs (`tests/dogfood_legs.rs`) give equal run records (init hash, every step's instant and hash, emitted records, stop) on both engines, and with each of steps, depth and cells cut one short of what a step used the run stops at the same instant with the same trap"
      - "A Program the IR does not lower runs on bench-eval with the reason reported; `wb bench play <file> --engine ir` plays and replays a scripted log"
      - "The three riders each have a red-first test that now passes: a held Param reads live after a rebuild, an each port's held values and queues survive a rebuild, a failed hash stops the run and replay compares StepHash.inputs"

  - title: "Resident sessions: compiled hooks with state in the region and the hash from the layout"
    ref: resident
    blockedBy: [maps, encoder]
    desc: |
      Why: on the compiled engine a running Program should not copy its state in and out of the region at every step: the state stays resident and is hashed where it lies (project/2026-12-06-bench-wasm-slice2-plan.md, section 6; project/2026-12-05-bench-wasm-design.md, option C). This leaf builds the session in bench-lir and bench-wasm; the hooks leaf wires wb-run to it. Serves the FM synth and the PEG playground as running Programs.

      What: a session API on the LIR engine (natively) and on bench-wasm's `Compiler` (in wasm), over one lowering of all the build's hooks as entries of one module: a region that outlives each call (freed when the session is dropped or discarded); a home for `p` written once (the Program's constant) and a home for the state; a hook call copies the homes' flat slots into its argument area (parameters are borrowed), writes the step's ports by the codec (event lists, value inputs, `Time`, `Rng`), and stores `step`'s returned state into the home with no codec; event outputs and `Rng` read back by the codec. The run block's counters (steps, cells, depth, the trap record) reset per call; its allocator state and live-block count belong to the session. Live params written before each call, as today. A layout reader for bench-rt's canonical encoder (leaf encoder) in bench-lir, so `hash()` on a session gives `state_hash`'s bytes from the home: a name is a string, a ranged number its base, a typed-name value the transparent union in form-byte order, a `Param` record's reference slot skipped (the hash sees the copy), boxes, maps and sets walked iteratively. A session can read its state out as a `Val` and write one in (checkpoints). A trap or a throw marks the session discarded; its region is freed.

      Already decided: the module cache key stays the sha256 of the emitter version and the printed IR, also for hook modules (a param rebuild changes constants without moving wb-run's build key, so a build-key cache would keep stale constants: the slice 1 plan's build-key line is reversed); a module has no memory or data section; one uniform entry signature.

      Seams: `crates/bench-lir/src/lower/engine.rs`, `codec.rs`, a new reader module; `crates/bench-wasm/src/engine.rs`; `crates/wb-wasm` (the backend's chunks must outlive a call while a session holds them). wb-wasm belongs to split55's Vd0SZh until it integrates.

      Out of scope: wb-run (leaf hooks).

      Risks: the reader must match the `Val` reader byte for byte on every type kind; test both readers on the same values, including names, typed-name values, Params and derived fields.

      Tier: Sonnet (the session design is decided in the plan; its builder records any detail it settles).
    criteria:
      - "For every state type in the stage 2 legs, the seeded scenario and generated values (maps, sets, boxes, names, typed-name values, held Params), the layout reader's bytes equal the `Val` reader's (`cargo test`), natively and in wasm"
      - "A session runs `init` then 10,000 steps of a steady-state Program with the live-block count constant after the first steps, natively and through the real wasm"
      - "After a trapped call the session reports discarded and frees its region; the next session on the same module runs and agrees"

  - title: "wb-run on the compiled engine: hooks compiled, the parity bar on every engine"
    ref: hooks
    blockedBy: [run-seam, resident, corpus]
    desc: |
      Why: the slice's goal for running Programs: wb-run plays a Program with its hooks compiled, state resident, and the same record as bench-eval. Design: project/2026-12-06-bench-wasm-slice2-plan.md, sections 6 and 7. Serves the FM synth and the PEG playground.

      What: wb-run's engine trait (leaf run-seam) gains the compiled engine over a resident session (leaf resident), and natively the LIR engine for tests; `wb bench play --engine lir|wasm` (wasm where the host has a compiler). Checkpoints read the state out of the session and restore by writing it in. After a trap or a throw the session is discarded and the run gets its last good state back by restoring the nearest checkpoint and replaying to the last instant that stepped (on the compiled engine after a trap; on the IR interpreter after a throw), comparing the replay's hashes with the recorded ones (a difference is an internal error). A rebuild makes a new session for the new build. An FM-shaped fixture Program in wb-run's tests: a demand-clock voice manager taking key events, and a tick Program whose `step` renders a block of samples with an operator chain into its state.

      Already decided: the parity bar extended to hooks: equal run records (init hash, rebuild init hashes, every step's instant and hash, count of steps, stop, emitted records) on every engine, at the default budget and each budget cut one short; per-build fallback in a chain with the reason reported; checkpoints stay `Val`s (an in-region snapshot was passed over for now).

      Seams: `crates/wb-run` (the engine module, timeline), `crates/wb-commands/src/bench_play.rs`, `crates/bench-wasm-check` (a node case that plays a scripted run compiled) or wb-run's `wasm_replay` example and `tests/wasm/replay.test.mjs`, which must fail, not skip, on a stale build.

      Out of scope: the page running Programs (the views and page leaves); the FM synth's audio port and its step rate (its own design); speed (leaf measure).

      Tier: Sonnet.
    criteria:
      - "The seeded scenario gives `tests/golden/seeded.txt` on bench-eval, the IR interpreter, the LIR engine natively and the compiled engine through the real wasm (a node test that fails on a stale build)"
      - "The stage 2 dogfood legs and the FM-shaped fixtures give equal run records on every engine, at the default budget and with each budget cut one short"
      - "After a trapped compiled step, `state()`, `text()` and the hash show the last good state, equal to bench-eval's; a rewind and a rebuild after it agree with bench-eval"
      - "A Program the compiler refuses runs on the IR interpreter (or bench-eval) with the reason reported by the run and by `wb bench play`"

  - title: "Slice 2 measured: heap workloads, per-step cost, bridged primitives and compile time"
    ref: measure
    blockedBy: [hooks, corpus]
    desc: |
      Why: the slice's definition of done and the numbers later work needs: whether heap-heavy compiled code meets the 3x bar, which bridged primitives cost most (the start of Ben's "primitives first" stage, parked in project/backlog.md "optimizing compiled Bench"), and wb-run's per-step fixed cost on the compiled engine (the leaf's open question: does the hash and codec per step, or the FM synth's step rate, dominate?). Serves the PEG playground and the FM synth.

      What: one `time.mjs` run with the `peg` workload compiled against JS and the interpreters; the share of each workload's time spent in bridged primitives (the bridge's per-primitive counter) for peg and the stage 2 legs' hooks; native lowerings for a string primitive only where a workload misses its bar and the profile puts that primitive's bridge time as the largest cause (each with its parity tests); wb-run's per-step fixed cost on the compiled engine for a minimal Program, and the hash's cost against the state's size (small, 10 KB, 1 MB); compile time (lower, encode, instantiate) for each hook program in node and, where available, WebKit headless, recorded only. A dated findings doc in project/ with the tables, commands, `uptime`, the corpus and sweep counts from leaf corpus, the hooks parity status from leaf hooks, and what the FM synth's audio design should know about per-step cost.

      Already decided: no optimization work beyond the string primitives the profile names (Ben's order; the backlog entry un-parks when this slice is done); figures name their tool, flags and load; compare ratios within one run.

      Seams: `scripts/interp-speed/` (time.mjs, README, the wasm runner), a small per-step timing tool beside it or in `scripts/`, bench-lir's lowering for any native string primitive.

      Open: the bar for peg. Recommended: at most 3x warm JS, as slice 1's; if it misses, profile and record before changing any design, and name the cause (bridge, allocator, map index, copies).

      Tier: Sonnet.
    criteria:
      - "One recorded time.mjs run shows peg compiled against JS and the interpreters with equal checksums, and whether it is within 3x"
      - "Bridged-primitive shares, per-step fixed cost, hash cost by state size and hook-program compile times are recorded with their commands"
      - "A dated findings doc in project/ holds the tables, the corpus and sweep counts, the hooks parity status, and the inputs for the FM synth's step-rate decision and the backlog's primitives stage"
```

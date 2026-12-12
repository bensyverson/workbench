# bench-wasmi: compiled Bench on native hosts

The native host's compiled engine. [`bench-wasm`](../bench-wasm/README.md) lowers a program to a wasm module and drives it through a `Backend`; the page's backend is V8 (`wb-wasm`'s `WasmBackend`), this crate's is [wasmi](https://crates.io/crates/wasmi), a pure-Rust wasm interpreter, so `wb` and the Rust tests run compiled code too. The core stays native; only the module runs in wasmi. About 8 to 15 times the tree walker on numeric code and 2 times on heap-heavy code, and 6 to 14 times slower than V8 ([the measurement](../../project/2026-12-09-native-wasm-runtime-measured.md); the ruling that put it in: [delivery decisions](../../project/2026-11-23-delivery-decisions.md), 2026-12-09). **It is not native compilation**: Chapter 2's C backend stays planned, and the tree walker (bench-eval) stays the reference.

```rust
// A native Host's compiled-code engine (`wb_commands::Host::compiler`):
let compiler = std::cell::RefCell::new(bench_wasmi::compiler());
// With limits: bench_wasmi::compiler_with(Limits { memory_bytes: 64 << 20, ..Limits::default() })
```

`wb bench run <file> <fn> --engine wasm` and `wb bench play`/`wb play` `--engine wasm` run compiled in the `wb` binary (`DiskHost::compiler` makes the engine on first use). **The default engine of every native command is unchanged (the tree walker)**; `wb` only gained the option.

## API

| Item | Does |
|---|---|
| `compiler() -> Compiler`, `compiler_with(Limits)` | a `bench_wasm::engine::Compiler` over a new `WasmiBackend` |
| `WasmiBackend` (`Be<Store<Host>>`), `Be<C>` | `bench_wasm::engine::Backend` over a wasmi store; `Be` over a `Caller` serves the host functions the module imports, with the same code |
| `Limits { memory_bytes, call_depth, stack_bytes }` | the memory chunks may reach (default 2 GiB; at least the starting 2 MiB, at most 4 GiB less a page), wasmi's nested wasm calls (2^20) and value stack (256 MiB). A trap from either is a throw: the engine reruns on the IR interpreter (`Why::Threw`) |

## Design

- **All shared state is the store's data (`Host`).** wasmi's host functions must be `Send + Sync`; the measurement's prototype met that with an `Rc<RefCell<..>>` behind an `unsafe impl Send`. Here the memory handle, function table, allocator and regions live in `Store<Host>`, a host function receives them as its `Caller`, and builds a `Be` over it (`Be::over(&mut caller)`). The closures capture nothing, so the bound holds without `unsafe`: the crate has none. *Passed over:* `Arc<Mutex<..>>` (a lock on every `rt_chunk` call, and a poisoned mutex to reason about) and keeping the unsafe wrapper with a test (a SAFETY argument that the store never moves threads is true today and rots).
- **The allocator is `Arena`** (`src/arena.rs`, pure bookkeeping over `u32` addresses, no engine needed): free ranges in a `BTreeMap`, lowest address first, merged with both neighbors on free, and a range that touches the bump pointer gives it back, so a run that frees everything leaves the arena as new. The prototype's first-fit list never merged. `Be::alloc` grows the memory for `end`, zeroes the range (a reused range is dirty) and records the chunk; a failed grow gives the range back. `Kind` (`Run`, `State`, `Keep`) and the region `owner` reproduce `wb-wasm`'s three lists, so `run_free` leaves a session's region alone and `region_free` drops one region's. The arena starts at `BASE = 16`, the interpreter's null guard, so a run's memory begins at the address the interpreter's does and the memory hash of a trapped run agrees across engines (leaf ZWGj0K; the first address was 4096 until this leaf moved it). A chunk of the run's own list is floored to `MIN_CHUNK` and, under the engine's per-run memory limit, refused past it by the meter: `Compiler::set_memory_limit` (bench-wasm) reaches `Backend::set_run_memory`, and `Be::alloc` consults the `MemMeter` (bench-wasm's `meter.rs`, the interpreter's region arithmetic) before the arena sees the ask, so the trap's record, counts and memory hash agree with the interpreter and C (`crates/bench-c/tests/it/memory_wasm.rs`).
- **One `Engine`, one `Store`, one 2 MiB-to-2 GiB memory** that every module imports as `env.memory`, as in the page. `env.block` is a per-module constant global. Functions import by name: `env.rt_chunk`, `env.rt_beat` (`bench_rt::beat`), `env.rt_blob_size` and `env.rt_blob_copy` (`bench_wasm::engine::blob_size` and `blob_copy` over a `Be<Caller>`), and `bench_math.<name>` (the same functions the page exports as `bench_math_<name>`).
- **The table is a `Vec<Option<Func>>`.** `instantiate` returns the first of a module's consecutive slots; `release` clears them, trims the end, and the next module reuses the first hole that fits, as the page's table does.
- **A trap is a throw.** `call_entry` returns `None` when the call errors, as the page's catching `call` does.
- **Translation is wasmi's default, lazy after validating** (`CompilationMode::LazyTranslation`): the measurement found the per-unit time the same as eager, and a module's functions that are never called are never translated. `validate` stays on: a module that does not validate is refused (`-1`), never run.
- **No `wat`, no `memory64`**: `default-features = false` with `std`, `stable`, `validate`, `auto-dispatch`. The dependency adds 9 crates (`cargo tree -p bench-wasmi -e normal`: wasmi and its four siblings, wasmparser, bitflags, libm, spin); the measurement's 16 included the five of `wat` and some of wasmi's other defaults.

## Differences from the page's backend (V8)

- **Instantiate codes:** `-1` for a module that does not parse or validate, `-2` for one importing something the host lacks (the engine remembers that refusal), `-3` for any other failure; the page answers `-1` for all. (A real difference only in what is remembered.)
- **Memory:** 2 GiB by default and `Limits::memory_bytes` to change it, where the page's memory grows to 4 GiB. A request past it is refused (`run_chunk` and `rt_chunk` answer none/0); the prelude's allocator then records the trap `memory` and halts the module (`unreachable`), which the engine reports as that trap at the site of the operation that wanted the memory, not as a fallback (`tests/it/backend.rs`, `a_program_that_outgrows_the_memory_limit...`), the same path the page takes at its own limit. A second, per-run limit sits above it: `Compiler::set_memory_limit` meters each plain run the way the interpreter's region does, refused where the interpreter's region would refuse (the design above).
- **The stack:** compiled frames live on wasmi's own stack (256 MiB by default), not the thread's, so a deep run does not take the process down and the depth rule's calibration (`STACK_BYTES`, measured on V8's 984 KB) is conservative here: a program with a budget between that rule's ceiling and what wasmi could hold runs on the IR interpreter that could have run compiled. The fallback itself (`Why::Threw`) is exercised with a small `call_depth`.
- **Reads are not confined to chunks.** The page's backend finds every access in a live chunk and refuses one outside; here any address inside the memory is readable. A bug that reads freed memory is not caught as a refusal (nothing unsound: it is a bounds-checked slice).
- **Instances stay until the backend is dropped.** wasmi has no way to free an instance from a store: `release` frees the table slots, not the instance. A long session that evicts many modules (the cache holds 8) holds the evicted instances' small module state (a few KB) until the process ends. V8 collects them. A `wb` command is one process; a test thread's compiler lives for the thread.
- **Speed:** see above; and **unoptimized wasmi is about 12 times slower** (Traps).

Everything else the engine does (traps' kinds and places, counts, budgets cut one short, the resident state hash, sessions of one module side by side, rebuilds, regions) was held to the tree walker with the same comparers the V8 tests use.

## Tests

Unit tests in `src/` (the arena against a model over 4,000 random takes and gives; the import names). `cargo test -p bench-wasmi --test it` is one binary (`tests/it/main.rs`); it **includes the check cdylib's own comparers by path** (`crates/bench-wasm-check/src/{case,session,run_parity,live_program}.rs`, `crates/wb-run/tests/{parity,seeded}`, `crates/wb-core/tests/live_script`) and gives them `new_compiler()` = this crate's, so one comparer serves V8 and wasmi.

| File | Holds |
|---|---|
| `tests/it/cases.rs` | the node tests' cases on wasmi: `golden/cases.json` (the optics port, the workloads, the FM voice), slots released and reused, a refused form and depth over the ceiling or the stack, slice 2's forms, native `slice`, strings on a cached module, a budget below a constant's initializer, constant maps, a param's literal edited, every read of a live param, string primitives and cells traps inside them. Each case runs on the budget and with steps, depth and cells cut one short and must give bench-eval's value or trap, place and counts |
| `tests/it/cli.rs` | `wb bench run`/`play` with this compiler as the host's: the tree walker's rows, exit codes and records, fallback notes, a trapped compiled step, an `Rng` step, an FM tick Program |
| `tests/it/sessions.rs` | resident sessions: 10,000 steps with a steady live-block count, a trapped step, a `name-type` trap at the same place as bench-eval, generated states of every kind hashed from the module's memory, the stage 2 legs, stale ids, two sessions of one module side by side, a refused checkpoint, every order of several sessions |
| `tests/it/parity_runs.rs` | wb-run's parity bar: the seeded scenario, the FM-shaped fixtures, the stage 2 legs, rebuilds, a run dropped under a borrow, the refused build, the `Rng` at its edge seeds, a single Program's live run |
| `tests/it/workbenches.rs` | Lens Bench (the whole workbench: views, patches, 40 frames) and the FM synth gallery example (samples bit for bit) on the tree walker and on wasmi |
| `tests/it/backend.rs` | the backend through the `Backend` trait: chunks zeroed, aligned, reused and bounded, regions, memory growth and its limit, hand-written modules (instantiate, slots, a missing import, bad bytes, a trap, the call-depth limit), the engine's `Threw` fallback on a stack limit, the memory limit's answer, every `bench_math` import |

## Moving tests onto it (measured, and not done)

[The brief's step 4] moved the heaviest Lens Bench and FM synth tests of `wb-core`'s integration binary onto the compiled engine (`LiveBench::open_on`, `Live::open_on`), after the two pins in `tests/it/workbenches.rs`. With wasmi at `opt-level = 3`, `wb-core`'s `it` binary CPU was **unchanged**: 121.7, 124.5, 125.6 s user before and 122.4, 121.7, 124.0 s after (three alternating pairs on a loaded shared machine, `/usr/bin/time -p <binary> -q` from `crates/wb-core`, 2026-12-09, load 8 to 15: noise about 3%); `fm_synth` alone 22.7 s before, 21.7 s after; the `lens_bench*` files 28.9 s before and 26.6 s after (7%). Those tests spend their time checking, lowering and building views, not running hooks, and each test thread pays to compile its modules again (a thread's engine lives for the thread, and each test is a thread). Unoptimized (the dev profile before it raised wasmi, the same day) they are far slower: `fm_synth` 99 s CPU. **So no test was moved**; the pins stay, as they make a future move safe. A move would pay where a test runs hooks for a long time on a program that compiles (a long seeded run, a sweep over presets): none of `wb-core`'s heaviest is.

## Traps

- **A compiled test takes 10 times longer than the tree walker's in `cargo test`** → wasmi has lost its dev-profile `opt-level = 3`; the workspace's `Cargo.toml` lists `wasmi`, `wasmi_core`, `wasmi_ir`, `wasmi_collections` and `wasmparser`: add any crate a wasmi upgrade brings in. (confirmed 2026-12-09)
- **`Why::Threw` on a program that ran compiled in V8** → a limit in `Limits` stopped wasmi (the call depth or the value stack); raise it. The run is still right, only on the interpreter. (confirmed 2026-12-09)

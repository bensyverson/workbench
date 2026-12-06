# bench-wasm: the memory LIR as wasm module bytes

Turns a verified [`bench-lir`](../bench-lir/README.md) `Program` into the bytes of a wasm module ([the design](../../project/2026-12-05-bench-wasm-design.md), sections 1, 3 and 5). It is close to one-to-one: the lowering already decided layout, counts and traps. No crate beyond the workspace's (LEB128, sections, types and code are written by hand), no I/O, builds for `wasm32-unknown-unknown`. `encode` only makes bytes; instantiating them is the core's job (the `instantiate` import), which `engine.rs` drives through a `Backend` the core supplies.

```rust
use bench_wasm::encode;

// `prog` is a bench_lir::Program with the prelude added; `entries` are the functions to export.
let bytes = encode(&prog, &entries)?;
```

## API

| Item | Does |
|---|---|
| `encode(&Program, &[FuncId]) -> Result<Vec<u8>, EncodeError>` | verifies the program, then encodes it; the entries are exported by function name, in the order given |
| `encode_with(.., Strip)` / `encode_named(.., Strip)` | `encode_with` leaves a measurement's traps or charges out (`Strip`); `encode_named` is `encode_with` plus a **name section** (function names, after the code, indexes counted past the imports) so a V8 profile or a stack trace says `parseExpr#12` instead of `wasm-function[412]`. The bare encoders write no custom section (their bytes are the goldens); the compiled engine uses `encode_named` |
| `EncodeError` | `Unverified(findings)` (a kit bug), `BadEntry`, `DuplicateExport`, `Malformed` (passed the verifier, the encoder cannot express it: a bug here) |
| `ENV`, `MEMORY`, `BLOCK` | the import names the encoder itself declares |
| `leb::{write_u, write_s}` | LEB128, unsigned and shortest signed |

## The module

Sections in standard order, each only when used: type, import, function, export, code. **No** memory, table, global, start, element or data section, and no custom section unless it is `encode_named`'s name section (functions only, no local names). On the PEG port (`scripts/peg-profile/counters`, 2026-12-06) it adds 1,263 bytes to 47,503 (+2.7%).

| Import | Kind | Is |
|---|---|---|
| `env.memory` | memory, minimum 0 | the core's one linear memory |
| `env.block` | immutable `i32` global | the run block's address |
| each `Program::imports` entry, in order | function | under its own module and name: `env.rt_chunk`, `env.rt_prim` (the primitive bridge, only in a module that bridges a primitive; a status import, so its wasm type returns an `i32` status first), bench-math's as `bench_math.<name>` (`sin`, `hypot3`, `roundHalfUp`, ...), the host's. The thin layer resolves a function import generically: module `env` is the core's export `<name>`, any other module the core's export `<module>_<name>` (`bench_math_sin`) |

Function index space: function imports first, then the program's functions, so LIR function `f` is index `imports.len() + f`. The module's instance never grows memory; the core's memory is shared, so a core-side grow is seen by the module.

**Entries** are plain exports named by the LIR function. The thin layer's `instantiate` puts each export in the core's function table (`table.grow`, `table.set`), in export order: the module has no table of its own. The encoder does not check an entry's signature; the lowering makes entries `(args address, result address) -> status`.

**Features used**: MVP, multi-value (several results, and a status first), bulk memory (`memory.copy`, `memory.fill`) and non-trapping float-to-int (`trunc_sat`; the main thread's ruling, session 53, because a LIR float-to-integer `Convert` saturates). The first two are in [the design](../../project/2026-12-05-bench-wasm-design.md); the third is wasm 2.0 and in every current engine.

**No data section; the core writes the constants image.** `Program::data` (string and list constants, immortal blocks) is placed by the core at instantiation, at the address the program was lowered for (`lower_at`): the engine reserves a state chunk (the run block, then the image), lowers with its address, and writes the image with `bench_lir::codec::place_data`. `tests/wasm/optics.test.mjs` shows a constant reads back with the image written and not without.

## The engine (`engine.rs`)

`Compiler::new(Box<dyn Backend>)` runs a program compiled: lower (`lower_at`), encode, `Backend::instantiate` (the thin layer's import, returning the first table slot of the exports `[entry wrapper, rt_alloc, rt_drop]`), write the image, then per call write arguments with the shared codec, call the wrapper through its slot, read the run block (counts, the trap record) and the result area, drop what was read out. `Backend` is the whole surface the core supplies (`wb-wasm`'s `WasmBackend` is the real one: memory as chunks it owns, the one function-pointer call). **Fallback, per program**, to the IR interpreter with the reason in `Ran::used` (`Used::Interpreted(Why)`): a form the lowering refuses, an instantiate failure (a negative code), or a depth budget the engine's stack cannot hold: over `DEPTH_CEILING` (4,000, the cap for narrow frames) or, for wide frames, over `STACK_BYTES / frame_bytes(widest frame)` (`Why::Stack`: 800,000 bytes, `64 + 8 * locals` per frame, the widest being the most locals of any of the program's own functions, counted on the LIR the pass pipeline leaves (`reuse-locals` took the PEG port's from 759 to 67: bench-lir's README, "Passes"); calibrated by `node scripts/compiled-depth/measure.mjs`, numbers in its README). The estimate can miss (another engine, optimized code), so the thin layer's `call` also catches an exception out of compiled code and the run repeats on the interpreter (`Why::Threw`); the next call starts from a zeroed run block and no chunks, and no borrow is left held, so the core stays usable. **Cache**: eight modules keyed by sha256 of the emitter version, the entry and the printed IR (`cache_key`; wb-run's build key replaces it with leaf 9vjOPg); the least recently used is released (`Backend::release`) when a ninth arrives. **Live params**: `Compiler::run_with(.., params)` takes the live value of each param the host set (`CompiledEngine::params`, filled by `Engine::set_param`, which checks a value as the IR interpreter does); `run_module` writes every entry of the module's param table (bench-lir's README, "Live params") into the image before the call, the set ones live and the rest at their build value, since one cached module serves calls with different params; a fallback to the interpreter sets them on the `Interp`. `run` is `run_with` and no params. `EMITTER_VERSION` is 4 since the name section (3 since the primitive bridge, 2 since the param table); the bump changes every `cache_key`, so a module cached under 3 is never served, and since the cache lives in the `Compiler` (nothing persists it) the only effect is that a long-lived core recompiles each program once. **The primitive bridge** (bench-lir's README, "The primitive bridge"): a module that bridges a primitive imports `env.rt_prim`, the core's export, which calls `bridge_call(backend, prim, site, args, result)` here. The engine publishes the running module's context (its `Bridge`, built once per module, its `rt_alloc` slot and its run block) in a thread-local for the length of each entry call and clears it on every path out, a throw included (the thin layer's `call` catches it, so control comes back): the export reads a `Copy` context holding a pointer to the bridge (`Published` owns the `Rc` and clears the context on drop), so its frame owns nothing and holds no borrow while compiled code calls back into the core (rWMg9M's lesson), and a throw that abandons the frame leaks no `Rc` count (Kn8AbZ; `bridge_call` holds the crate's one `unsafe` block, with its SAFETY note). The bridge's `vals` for a primitive that is mid-call when a throw lands (inside bench-lir's `Bridge::run`) still leak once per throw: they are moved into the primitive. The bridge allocates the result's blocks with the module's own `rt_alloc` through the table. `Compiler::bridge_calls(ir, entry)` reads a cached module's per-primitive call counter; `bridge_throws()` counts compiled calls that threw while a bridged call was open (the core's Rust frames of that call never returned: their shadow-stack space comes back when `run_module` returns, but a throw landing inside the core's allocator would leave it unsound, which is why the stack rule's margin, 19% of the engine's stack under `STACK_BYTES`, must cover a bridged call's excursion). Run it with `wb bench run <file> <fn> --engine wasm` where the host has a compiler (`wb_commands::Host::compiler`); natively the answer is exit 5 and `--engine lir` is the native engine.

## How each node is encoded

| LIR | Wasm |
|---|---|
| `Set`, `Store`, `Copy`, `Fill` | operands as `local.get` or a constant, the instruction, `local.set`; a load's or store's alignment hint is its natural alignment |
| `Op::RunBlock` | `global.get 0` |
| `Block`, `Loop`, `If` | empty-typed `block`, `loop`, `if`; a label becomes a relative depth (every `if`, and every `if` an expansion opens, counts as a level) |
| `Return`, `Fail` | status 0 or 1 first in a status function, then the values, `return` |
| `Call` of a status function or a status import | results to `dsts` (status first); if the status is 2, return 2 with zeros for this function's results at once. No record is written: the callee did |
| trap (`Tick`, `Enter`, `Charge`, `Reserve`, `Settle`, `TrapIf`) | kind and site stored in the run block, then `return` of 2 and zeros. Never `unreachable` |
| `Alloc`, `Dup`, `Drop`, `Unique` | calls of the prelude's `runtime.*` functions (`Drop` passes the heap id as a constant) |
| the end of a function | with results: `unreachable`, which wasm needs when the last statement is an `if` whose arms both return (L112 guarantees it is never reached); a status function without results: status 0 |

The budget statements read and write the run block exactly as bench-lir's README describes (steps and cells are `u64`, so they use `i64` loads and stores). A status function declares three extra locals after its own, two `i64` and one `i32`, that the expansions use.

## Decisions

- **The encoder calls the verifier.** A program that fails is an `Unverified` error, so a malformed program never reaches the byte writer, and the code still returns `Malformed` instead of panicking on a bad id. *Passed over*: trusting the caller to have verified (faster; a bad program could then yield invalid wasm silently).
- **Imports are all declared, used or not.** The host must provide every import the program lists, so the page's import object is a function of the program, not of the code path. *Passed over*: dropping unused imports (smaller modules; the index space then depends on use).
- **Export names are the LIR function names.** *Passed over*: a separate entry-name list (the lowering already names its entries).
- **Recursion is shallow on purpose.** The recursive path (`block`, `stmt`, `nest`) is kept small so a program nested to `MAX_NEST` encodes on a 512 KiB stack even unoptimized (`tests/it/structure.rs`).

## Tests

Integration tests are one binary, `tests/it/main.rs` (`cargo test -p bench-wasm --test it [<file name>]`; the file name filters by module). **To add a test file:** put it in `tests/it/`, add `mod <name>;` to `tests/it/main.rs`, and reach a helper folder (`tests/common/`, declared there with `#[path = "../common/mod.rs"]`) as `use crate::common;`, never `mod common;`. A file left loose in `tests/` still builds, as its own binary, but costs a link and runs serially: keep one there only if it needs its own process (a `#[global_allocator]` or process-wide state) and say why in its header. A test over about 2 s goes behind `#[ignore = "prerelease"]`.

`cargo test -p bench-wasm`, and `node --test crates/bench-wasm/tests/wasm` (also part of `npm test`).

| File | Holds |
|---|---|
| `src/leb.rs` | LEB128 edges: 127/128, 16383/16384, the `i32` and `i64` limits, every length boundary |
| `tests/it/node_goldens.rs` | byte goldens per node kind and per opcode-table entry, written by hand from the binary format; the budget expansions byte by byte |
| `tests/it/structure.rs` | section order, a whole small module as hex, imports and exports, shared types, the round trip through the test decoder, refusals, deep nesting on a small stack, multi-byte counts |
| `tests/common/decode.rs` | a wasm decoder for tests only; `instrs` and `bytes_of` give the round trip |
| `tests/common/cases.rs` | hand-built programs using every node kind (arithmetic at four types, conversions, memory, control, status, budgets, heap with the prelude) and their calls |
| `tests/it/fixture.rs` | writes and checks `tests/golden/cases.json`: each case's module hex and the interpreter's answers |
| `tests/it/lowered_corpus.rs`, `tests/lowered/run.mjs` | every corpus program the lowering compiles, encoded: the Rust test checks each encodes and holds the interpreter's answers; `LOWERED_OUT=<path> cargo test -p bench-wasm --test it lowered_corpus` writes them and `node crates/bench-wasm/tests/lowered/run.mjs <path>` runs each module in node (validation, status, trap record, counts, result bytes), heap programs too: node lays its memory out as the interpreter's region is (run block, constants image, chunks handed out in order), so every pointer in a result is the same address. 264 programs encode and validate and 606 calls agree (2026-12-06; a program that imports the core's `rt_prim` or a math function other than `fmod` is validated, not called). Not wired into `npm test`: the JSON is about 1.4 MB of module bytes that change with every lowering or prelude change, so it is run by hand at a slice's gate and wherever a change touches the encoder or the prelude |
| `tests/it/optics_module.rs`, `tests/wasm/optics.test.mjs` | the optics port (with the timing driver) lowered and encoded as the core would: the node test validates it, checks no memory, data or start section, only the documented imports and the exported entries, and that a string constant needs the core-written image. Fixture `tests/golden/optics.json`: `BLESS_GOLDEN=1 cargo test -p bench-wasm --test it optics_module` |
| `tests/it/parity_cases.rs` | records the optics port's own test calls (sampled), the driver's `spotWork`/`rawWork` and the FM `voice` as `crates/bench-wasm-check/tests/golden/cases.json`: `BLESS_GOLDEN=1 cargo test -p bench-wasm --test it parity_cases` |
| `../bench-wasm-check/` | the test cdylib: `check_case` lowers, emits, instantiates (through `web/compiled.js`) and runs a case on bench-eval and the compiled engine inside wasm, with each of steps, depth and cells cut one short, and compares; `check_cli` runs `wb` with the compiled engine. `tests/parity.test.mjs` and `tests/engines.test.mjs` drive it and **fail, not skip**, when `target/wasm32-unknown-unknown/wasm-dev/bench_wasm_check.wasm` is older than any Rust source (`cargo build -p bench-wasm-check --target wasm32-unknown-unknown --profile wasm-dev`; the pre-commit hook builds it first) |
| `../bench-wasm-check/tests/bridge.test.mjs` | the primitive bridge through the real wasm: bridged string primitives, `show` and `format` run compiled and agree at every cut budget (the check now cuts cells too); a cells trap inside `split` and `repeat`; the per-primitive counter (`check_bridge`); a throw out of compiled code during a bridged call (an unguarded deep recursion that trims at every level) falls back with `Why::Threw`, `bridge_throws` shows it happened inside the bridge, and the next calls run compiled and agree |
| `../bench-wasm-check/tests/params.test.mjs` | live params through the real wasm: `check_case` with `params` (`[[<name>, <number>], ...]`) sets them on bench-eval and the compiled engine, and every read of a param (top-level, held in a constant, a local, a list, through a place) agrees and runs compiled; one module serves calls with different params |
| `tests/wasm/encode.test.mjs` | instantiates every case in node against a stand-in core (memory, run block, `rt_chunk`, host functions), calls each function, and compares values, status, trap record, counts, live blocks and copies with the fixture; also `WebAssembly.validate`, the import list and the section ids |

## Traps

- **`tests/wasm/encode.test.mjs` fails with "is missing" or after a change to the encoder, the cases or bench-lir** → the fixture is stale: `BLESS_GOLDEN=1 cargo test -p bench-wasm --test it fixture`, read the diff, rerun node. `cargo test -p bench-wasm` fails on a stale fixture too, so the node test never runs against old bytes unnoticed. (confirmed 2026-12-05)
- **A float result differs only in a NaN's payload** → the node test accepts any NaN where the interpreter gave one; a payload is the engine's choice, not the encoder's. (confirmed 2026-12-05)

## Measurement switch and refusal cache

`Strip` (`encode_with`, `Compiler::set_strip`) leaves the traps of checked arithmetic (`checks`) or the budget's charges (`charges`: `Tick`, `Enter`, `Leave`, `Charge`, `Reserve`, `Hold`, `Settle`) out of the emitted code, so a timing can price them (`scripts/interp-speed/time.mjs --strip`). A stripped module does not trap: for timing programs that do not trap, never a product mode. The cache keeps each variant apart. A program the lowering refused, or whose module needs an import the core lacks (instantiate code -2), is remembered (eight at most) so a rerun goes straight to the IR interpreter without lowering and encoding again. A refusal for room (`Why::Resources`: no state memory, the image does not fit, any other instantiate code, a full function table among them) is not remembered: eviction frees the room, so the next run tries again (2026-12-06, qIDQrG). The page's instantiator answers -1 for every failure, so a module that can never compile is also retried each run; that costs speed only.

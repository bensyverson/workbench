# bench-wasm: the memory LIR as wasm module bytes

Turns a verified [`bench-lir`](../bench-lir/README.md) `Program` into the bytes of a wasm module ([the design](../../project/2026-12-05-bench-wasm-design.md), sections 1, 3 and 5). It is close to one-to-one: the lowering already decided layout, counts and traps. No crate beyond the workspace's (LEB128, sections, types and code are written by hand), no engine, no I/O, builds for `wasm32-unknown-unknown`. Instantiating the bytes is the core's job (the `instantiate` import), not this crate's.

```rust
use bench_wasm::encode;

// `prog` is a bench_lir::Program with the prelude added; `entries` are the functions to export.
let bytes = encode(&prog, &entries)?;
```

## API

| Item | Does |
|---|---|
| `encode(&Program, &[FuncId]) -> Result<Vec<u8>, EncodeError>` | verifies the program, then encodes it; the entries are exported by function name, in the order given |
| `EncodeError` | `Unverified(findings)` (a kit bug), `BadEntry`, `DuplicateExport`, `Malformed` (passed the verifier, the encoder cannot express it: a bug here) |
| `ENV`, `MEMORY`, `BLOCK` | the import names the encoder itself declares |
| `leb::{write_u, write_s}` | LEB128, unsigned and shortest signed |

## The module

Sections in standard order, each only when used: type, import, function, export, code. **No** memory, table, global, start, element or data section, and no custom section.

| Import | Kind | Is |
|---|---|---|
| `env.memory` | memory, minimum 0 | the core's one linear memory |
| `env.block` | immutable `i32` global | the run block's address |
| each `Program::imports` entry, in order | function | under its own module and name (`env.rt_chunk`, bench-math's, the host's) |

Function index space: function imports first, then the program's functions, so LIR function `f` is index `imports.len() + f`. The module's instance never grows memory; the core's memory is shared, so a core-side grow is seen by the module.

**Entries** are plain exports named by the LIR function. The thin layer's `instantiate` puts each export in the core's function table (`table.grow`, `table.set`), in export order: the module has no table of its own. The encoder does not check an entry's signature; the lowering makes entries `(args address, result address) -> status`.

**Features used**: MVP, multi-value (several results, and a status first), bulk memory (`memory.copy`, `memory.fill`) and non-trapping float-to-int (`trunc_sat`; the main thread's ruling, session 53, because a LIR float-to-integer `Convert` saturates). The first two are in [the design](../../project/2026-12-05-bench-wasm-design.md); the third is wasm 2.0 and in every current engine.

## How each node is encoded

| LIR | Wasm |
|---|---|
| `Set`, `Store`, `Copy`, `Fill` | operands as `local.get` or a constant, the instruction, `local.set`; a load's or store's alignment hint is its natural alignment |
| `Op::RunBlock` | `global.get 0` |
| `Block`, `Loop`, `If` | empty-typed `block`, `loop`, `if`; a label becomes a relative depth (every `if`, and every `if` an expansion opens, counts as a level) |
| `Return`, `Fail` | status 0 or 1 first in a status function, then the values, `return` |
| `Call` of a status function | results to `dsts` (status first); if the status is 2, return 2 with zeros for this function's results at once. No record is written: the callee did |
| trap (`Tick`, `Enter`, `Charge`, `Reserve`, `Settle`, `TrapIf`) | kind and site stored in the run block, then `return` of 2 and zeros. Never `unreachable` |
| `Alloc`, `Dup`, `Drop`, `Unique` | calls of the prelude's `runtime.*` functions (`Drop` passes the heap id as a constant) |
| the end of a function | with results: `unreachable`, which wasm needs when the last statement is an `if` whose arms both return (L112 guarantees it is never reached); a status function without results: status 0 |

The budget statements read and write the run block exactly as bench-lir's README describes (steps and cells are `u64`, so they use `i64` loads and stores). A status function declares three extra locals after its own, two `i64` and one `i32`, that the expansions use.

## Decisions

- **The encoder calls the verifier.** A program that fails is an `Unverified` error, so a malformed program never reaches the byte writer, and the code still returns `Malformed` instead of panicking on a bad id. *Passed over*: trusting the caller to have verified (faster; a bad program could then yield invalid wasm silently).
- **Imports are all declared, used or not.** The host must provide every import the program lists, so the page's import object is a function of the program, not of the code path. *Passed over*: dropping unused imports (smaller modules; the index space then depends on use).
- **Export names are the LIR function names.** *Passed over*: a separate entry-name list (the lowering already names its entries).
- **Recursion is shallow on purpose.** The recursive path (`block`, `stmt`, `nest`) is kept small so a program nested to `MAX_NEST` encodes on a 512 KiB stack even unoptimized (`tests/structure.rs`).

## Tests

`cargo test -p bench-wasm`, and `node --test crates/bench-wasm/tests/wasm` (also part of `npm test`).

| File | Holds |
|---|---|
| `src/leb.rs` | LEB128 edges: 127/128, 16383/16384, the `i32` and `i64` limits, every length boundary |
| `tests/node_goldens.rs` | byte goldens per node kind and per opcode-table entry, written by hand from the binary format; the budget expansions byte by byte |
| `tests/structure.rs` | section order, a whole small module as hex, imports and exports, shared types, the round trip through the test decoder, refusals, deep nesting on a small stack, multi-byte counts |
| `tests/common/decode.rs` | a wasm decoder for tests only; `instrs` and `bytes_of` give the round trip |
| `tests/common/cases.rs` | hand-built programs using every node kind (arithmetic at four types, conversions, memory, control, status, budgets, heap with the prelude) and their calls |
| `tests/fixture.rs` | writes and checks `tests/golden/cases.json`: each case's module hex and the interpreter's answers |
| `tests/lowered_corpus.rs`, `tests/lowered/run.mjs` | every corpus program the lowering compiles, encoded: the Rust test checks each encodes and holds the interpreter's answers; `LOWERED_OUT=<path> cargo test -p bench-wasm --test lowered_corpus` writes them and `node crates/bench-wasm/tests/lowered/run.mjs <path>` runs each module in node (validation, status, trap record, counts, result bytes). Not wired into `npm test`: the fixture would churn with every lowering change |
| `tests/wasm/encode.test.mjs` | instantiates every case in node against a stand-in core (memory, run block, `rt_chunk`, host functions), calls each function, and compares values, status, trap record, counts, live blocks and copies with the fixture; also `WebAssembly.validate`, the import list and the section ids |

## Traps

- **`tests/wasm/encode.test.mjs` fails with "is missing" or after a change to the encoder, the cases or bench-lir** → the fixture is stale: `BLESS_GOLDEN=1 cargo test -p bench-wasm --test fixture`, read the diff, rerun node. `cargo test -p bench-wasm` fails on a stale fixture too, so the node test never runs against old bytes unnoticed. (confirmed 2026-12-05)
- **A float result differs only in a NaN's payload** → the node test accepts any NaN where the interpreter gave one; a payload is the engine's choice, not the encoder's. (confirmed 2026-12-05)

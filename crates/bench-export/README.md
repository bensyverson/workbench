# bench-export: what a C export needs beside the emitted unit

The C export of a Bench Program (stage 4 of Chapter 2, [the leaves](../../project/2026-12-11-stage-4-leaves.md)): `wb export c` writes a folder a person builds on. [bench-c](../bench-c/README.md) writes the unit; this crate writes and ships the rest. **Host-only**: it is never built for wasm and nothing the page builds depends on it (checked: `cargo tree -p wb-wasm --target wasm32-unknown-unknown` does not list it).

Built so far: the **state type table** (`desc.rs`), the **canonical state hash in C** (`c/hash.c`, `c/hash.h`) and the **typed JSON codec in C** (`c/json.c`, `c/json.h`, `src/json.rs`). `header`, `session`, `ports`, `host`, `platform`, `record` and `compose` are empty modules, one per later leaf, so none of them edits `lib.rs` or `Cargo.toml`.

```rust
use bench_export::{HASH_C, HASH_H, desc::describe};

// ck_ty: the state's type in the checked program; ir_ty: the same type in the lowered program
let desc = describe(&checked, ck_ty, &ir.types, ir_ty)?;
let table = desc.to_c("st");        // static const bh_node st_nodes[], st_kids[], st_head[], st_desc
// compile HASH_C beside it, then, with the run's memory and where the state lies in it:
//   uint8_t out[32]; bh_frame frames[64];
//   int r = bh_state_hash(&st_desc, mem, mem_len, state_at, frames, 64, out);

// the JSON codec over the same table, with the caller's allocator and sink:
//   int w = bj_write(&st_desc, mem, mem_len, state_at, BJ_MAX_DEPTH, alloc, actx, sink, sctx, err, ...);
//   uint8_t *out; uint32_t out_len, root_at;
//   int r = bj_read(&st_desc, text, len, BJ_MAX_DEPTH, alloc, actx, &out, &out_len, &root_at, err, ...);
```

## The hash

`bh_state_hash` is `bench_rt::binary::state_hash_with` over `LayoutReader`, in C: the same bytes (`"BNV"`, the version, the schema, then the untagged payload) fed straight into sha256 as they are found, with no buffer of the whole form. It reads the value where it lies in the run's memory and writes nothing. Same bytes on every engine because the memory is the same: the table is made from the LIR's own layout (`bench_lir::layout`), not from a second set of layout rules.

- **The table** (`bh_desc`) is a list of *places*: a node is a type and where its bytes lie from the `at` of the value around it. Kinds are in `c/hash.h` (scalars, string and bytes, record/tuple/vector as a sequence, optional, union, box, list and set, map). A pointer's target (a list's item, a map's entry pair, a box's contents) is one node however often the type is met, which also ends a recursive type; equal nodes and child lists are shared. The schema header is the checker's (`binary::schema`), embedded as bytes. Everything is `static const`: photo-filter's state is 27 nodes and 772 bytes, habit-tracker's 18 and 515 before the JSON codec's names (`cargo test -p bench-export the_tables -- --nocapture`). The codec added the field, case, member and type names, and a record's `out <port> = <path>` fields need their paths, so the tables grew: photo-filter 27 nodes and 1703 bytes, habit-tracker 18 and 1120, kinds (the widest) 77 and 4281.
- **The walk is iterative and allocates nothing.** The caller gives the pending-work array (`bh_frame`, 24 bytes each; a value nested d levels deep needs about d, and a chain whose link is the last field of its record or case needs one). Too few frames answers `BH_STACK`, never a wrong hash. The other answers are `BH_BAD_MEMORY` (an address outside `mem_len`) and `BH_BAD_VALUE` (a null pointer, a tag past the cases).
- **A name's value** (`<Name>.Value`, a per-entry `<T>`) is an ordinary union to the walker, except its integer case: bench-rt writes it as 8 bytes whatever the integer's width, so the node is `BH_INTX` (sign- or zero-extended).
- **A `Blob`** is the host package's record `{size: i64, hash: String}`: the walker needs no case for it, the bytes are the size and the 64-digit hash text (HOST.md `[host.blob]`), tested.
- **What it does not check** that bench-rt's encoder does: a map or list past its `max`, a `Char` that is not a scalar value, a string that is not UTF-8. A state in a run's memory has none of these; `Resident::hash` would refuse one.

## The JSON codec

`bj_write` and `bj_read` (`c/json.c`, over the same `bh_desc`) are bench-rt's JSON forms in C: `val_to_json` over `canonical` for the text, and the way back — `bj_read` parses (wb_base's strict reader: duplicate keys, trailing junk, invalid UTF-8, surrogates and a nest past the caller's bound are refusals) and lays the value out in memory so `bh_state_hash` hashes it as the value it came from. A refusal is a code plus the reason bench-rt's reader words it with, less its path prefix (`expected f64, got "x"`, `` `nosuch` is not a member of Phase``, `` the field `source` is missing``). Nothing allocates but through the caller's allocator, no global is held (a relocated `static const` array would be one: dyld writes it at load), and no recursion passes the bound.

- **A derived field** (`out <port> = <path>`) is written from its path (the table's `derived` and `paths` pools, as bench-rt's `Rec::field` computes it) and is not read from the text: the reader copies the path target's bytes into the slot.
- **What the codec refuses that a run's memory cannot show**: a name's value (a `name` the Program declares — only the built program resolves one) and, on the read side, a field with a default that the text omits (the table carries no defaults; only the built program can evaluate one).
- **What it does not check that bench-rt's reader does**: a duplicate map key or set member (a set is a list to the table, so the codec cannot tell one from the other).

## Tests

`cargo test -p bench-export` (about 2 s; needs `clang` or a real `gcc`, else the tests say so and return). The interpreter's memory is handed to the C walker as bytes: each test dumps the whole region and the state's address (`LirSession::memory()`) into a file, and a driver built from the generated table and `hash.c` hashes every record.

| File | Holds |
|---|---|
| `tests/it/sha.rs` | NIST's vectors, a million `a`, every length around a block against `wb_base::sha256`, chunked updates; `hash.c` warning-free under `-std=c11 -Wall -Wextra -Werror` (and `-pedantic`) at `-O0`/`-O1`/`-O2`, no allocator call and no writable section in its assembly |
| `tests/it/hash_parity.rs` | the C hash equals `Resident::hash` for the `init` state and generated states of the kinds source, the four stage 2 legs, habit-tracker and photo-filter: 5,000 in all (`Sweep`: the first seeds are fixed, the rest drawn from `WB_SEED`; `WB_SWEEP=full` six times as many) |
| `tests/it/hash_edges.rs` | NaN payloads and `-0`, a `Blob`, a 3,000-deep chain in 4 frames and a left chain refused for want of frames, a byte-flip control, the refusals by name, the tables' size |
| `tests/it/json_parity.rs` | `bj_write` equals the Rust writer's text for the corpus and 5,000 generated states; the read of the written text gives memory the hash agrees with (host-level refusals accepted by C alone); a text that does not read refuses with the Rust reader's reason — wrong type, past range, missing field, unknown member or case, unknown field, duplicate key, trailing junk, truncation, invalid UTF-8, a nest past the bound; `json.c` warning-free under `-std=c11 -Wall -Wextra -Werror` (and `-pedantic`), no allocator call, no writable global |
| `tests/it/fixtures.rs` | the programs: the kinds source (every type kind), the legs, the two examples |

## Traps

- **A C hash differs from `Resident::hash` only in a name's integer** → bench-rt writes a `<Name>.Value`'s integer as 8 bytes; the table marks that node `BH_INTX`. (confirmed 2026-12-11)
- **`nm` shows `s _K` for a `static const` table on macOS** → a const section, not a writable global; the test reads the compiler's assembly for `.data`/`.bss` instead. (confirmed 2026-12-11)

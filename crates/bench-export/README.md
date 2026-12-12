# bench-export: what a C export needs beside the emitted unit

The C export of a Bench Program (stage 4 of Chapter 2, [the leaves](../../project/2026-12-11-stage-4-leaves.md)): `wb export c` writes a folder a person builds on. [bench-c](../bench-c/README.md) writes the unit; this crate writes and ships the rest. **Host-only**: it is never built for wasm and nothing the page builds depends on it (checked: `cargo tree -p wb-wasm --target wasm32-unknown-unknown` does not list it).

Built so far: the **state type table** (`desc.rs`), the **canonical state hash in C** (`c/hash.c`, `c/hash.h`), the **typed JSON codec in C** (`c/json.c`, `c/json.h`, `src/json.rs`) and the **generated header** (`src/header.rs` and `src/header/`, with the shared `c/wb.h` and `c/wb_cli.h`). `session`, `ports`, `host`, `platform`, `record` and `compose` are empty modules, one per later leaf, so none of them edits `lib.rs`.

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

- **The table** (`bh_desc`) is a list of *places*: a node is a type and where its bytes lie from the `at` of the value around it. Kinds are in `c/hash.h` (scalars, string and bytes, record/tuple/vector as a sequence, optional, union, box, list and set, map). A pointer's target (a list's item, a map's entry pair, a box's contents) is one node however often the type is met, which also ends a recursive type; equal nodes and child lists are shared. The schema header is the checker's (`binary::schema`), embedded as bytes. Everything is `static const`: photo-filter's state is 27 nodes and 772 bytes, habit-tracker's 18 and 515 before the JSON codec's names (`cargo test -p bench-export the_tables -- --nocapture`). The codec added the field, case, member and type names, a record's `out <port> = <path>` paths, each list's, set's and map's `max`, each range's bounds and each record's constant defaults, so the tables grew: photo-filter 27 nodes and 2007 bytes, habit-tracker 18 and 1272, kinds (the widest) 77 and 4857.
- **The walk is iterative and allocates nothing.** The caller gives the pending-work array (`bh_frame`, 24 bytes each; a value nested d levels deep needs about d, and a chain whose link is the last field of its record or case needs one). Too few frames answers `BH_STACK`, never a wrong hash. The other answers are `BH_BAD_MEMORY` (an address outside `mem_len`) and `BH_BAD_VALUE` (a null pointer, a tag past the cases).
- **A name's value** (`<Name>.Value`, a per-entry `<T>`) is an ordinary union to the walker, except its integer case: bench-rt writes it as 8 bytes whatever the integer's width, so the node is `BH_INTX` (sign- or zero-extended).
- **A `Blob`** is the host package's record `{size: i64, hash: String}`: the walker needs no case for it, the bytes are the size and the 64-digit hash text (HOST.md `[host.blob]`), tested.
- **What it does not check** that bench-rt's encoder does: a `Char` that is not a scalar value, a string that is not UTF-8. A state in a run's memory has none of these; `Resident::hash` would refuse one. (The hash does not read the table's `max`, ranges and defaults; they are the JSON reader's.)

## The JSON codec

`bj_write` and `bj_read` (`c/json.c`, over the same `bh_desc`) are bench-rt's JSON forms in C: `val_to_json` over `canonical` for the text, and the way back — `bj_read` parses (wb_base's strict reader: duplicate keys, trailing junk, invalid UTF-8, surrogates and a nest past the caller's bound are refusals) and lays the value out in memory so `bh_state_hash` hashes it as the value it came from. A refusal is a code plus the reason bench-rt's reader words it with, path and all (`$.lv: expected f64, got "x"`, ``$.phase: `nosuch` is not a member of Phase (idle, busy)``, ``$.entry.amount: the field `cents` is missing``): the placer tracks the path as it descends, so N012's words are the same. Every refusal is found before the caller's allocator is asked for the value's region. Nothing allocates but through the caller's allocator, no global is held (a relocated `static const` array would be one: dyld writes it at load), and no recursion passes the bound.

- **A derived field** (`out <port> = <path>`) is written from its path (the table's `derived` and `paths` pools, as bench-rt's `Rec::field` computes it) and is not read from the text: the reader copies the path target's bytes into the slot.
- **What the table carries for the reader**: a ranged number's bounds (`ranges`; `a` of an int, f64 or f32 node), a list's, set's or map's `max` (`limits`, per node), a set as its own kind (`BH_SET`; the hash walks it as a list) and each record's constant field defaults (`defaults`, `b` of a record node). The read side checks each as bench-rt's reader does: a number outside its range, a list or map past its `max`, a repeated map key or set member (told apart by value, as the reader's `Key` does, so `1` and `1.0` are one member and an omitted optional is a null), a float that is not finite, a number token of any length, and a name by its length (a NUL in a key or member is part of it).
- **A default** is the JSON text of the value the host ran the field's default expression to (`desc::describe_with`, given a function that runs one; the tests give the built program's own). A record field the text leaves out reads that text, as the Rust reader takes the value. A host with no such function (`desc::describe`), or a default whose value has no JSON form, leaves the field with none: a text that omits it is refused, by name (`the field `x` has a default only the built program can run, so the text must give it`).
- **What the codec refuses that a run's memory cannot show**: a name's value (a `name` the Program declares — only the built program resolves one).
- **What it does not check that bench-rt's reader does**: a path longer than the caller's `err` buffer is cut with the reason; and the data catalog (`name <N> from <file>`), which no table carries.

## The header

`header(&checked, &mut eval, "<program>")` writes `<program>.h` ([the design](../../project/2026-12-12-c-export-design.md), decisions 1 to 9): declarations only, the bodies are the later leaves'. It reads the Program through `wb_run::language_of` (hooks, ports, state, kept fields), the checked types (`bench_check`) and bench-lir's footprint (`<P>_MEMORY_MIN` is the footprint plus 4,096 for the run object, an estimate the core leaf replaces with a measure). It runs the Program's `clock` hook once, for the comment on `step`. A header is the shared `c/wb.h` (`header::WB_H`; `c/wb_cli.h` is `WB_CLI_H`) plus `<program>.h`.

- **What a caller holds by value** is a plain C struct, enum, optional (`{bool has; T value;}`), union (an `is` tag and C11 anonymous unions; a case with no fields has no member), tuple (`_0`, `_1`) or vector. **What stays in the run** (strings, lists, maps, sets, `Bytes`, and a recursive type's box) is a one-member handle with `_count`/`_at`/`_key`/`_value`/`_get`/`_has`/`_data`/`_text`/`_get` prototypes. No offset or block format appears (`header/ctypes.rs`, `header/shapes.rs`).
- **One naming rule** (`header/names.rs`, tested): the Program's `let` name is the prefix; a Bench name keeps its spelling after it; a name that is a C keyword, a macro of the standard headers `wb.h` includes (`bool`, `NULL`) or a reserved identifier (`__x`, `_X`) gets a trailing `_`; a name already taken in its scope gets `_2`, `_3` in the order met (the fixed `<p>_open`, `_step`, `_text`, `_state`, `_builder`, `_trap`, `_close` and the macros are claimed first, so a record named `trap` becomes `<p>_trap_2`). C is case-sensitive, so `Foo` and `foo` are two names with no rule. A name with no ASCII spelling is refused.
- **Comments the Program supports**: a declaration's, a field's and a step parameter's `///` (the AST keeps these three and nothing else: not a `//`, not an enum member's or a union case's), a `Control`'s label for its port, ranges, `out`/`persist`/`keep` flags, the clock, which functions answer `WB_IDLE` and `WB_NOT_KEPT`. What a stranger needs and the Program does not say (what `shown` holds, which fields are internal) is not written: that is the findings doc's D3.
- **Refused by name** (`HeaderError`): `Decode` and `Encode` (so photo-filter is not an export target), an audio output or clock, a port record holding a list, map, set, `Bytes` or a box, a function value or workbench handle in a state, a name with no C spelling, a Program with no `init` (a `Workbench()` composition: the compose leaf's), a Program that does not lower to memory form.
- **The builder** record is `<p>_builder`'s return type; a field with no C form (a function the Program was built with) is left out and named in the record's comment.
- **The stub** (`Header::stub()`): a library defining every declared function (each answers zero) and a main that includes the header twice, calls every function and reads every member of every struct and enum constant. The tests compile both with `-std=c11 -Wall -Wextra -Werror -pedantic` and run them.
- **Goldens** are `tests/headers/<name>.h` (csv, habits, town, stage, b); `WB_BLESS=1 cargo test -p bench-export --test it header::` rewrites them: read the diff, a golden is the header's shape under review. The two founding game-free Programs, epidemic (`town`: no step) and lens-bench's scene (`stage`: a value input, an event output, a demand clock) serve as the non-game legs.

## Tests

`cargo test -p bench-export` (about 2 s; needs `clang` or a real `gcc`, else the tests say so and return). The interpreter's memory is handed to the C walker as bytes: each test dumps the whole region and the state's address (`LirSession::memory()`) into a file, and a driver built from the generated table and `hash.c` hashes every record.

| File | Holds |
|---|---|
| `tests/it/sha.rs` | NIST's vectors, a million `a`, every length around a block against `wb_base::sha256`, chunked updates; `hash.c` warning-free under `-std=c11 -Wall -Wextra -Werror` (and `-pedantic`) at `-O0`/`-O1`/`-O2`, no allocator call and no writable section in its assembly |
| `tests/it/hash_parity.rs` | the C hash equals `Resident::hash` for the `init` state and generated states of the kinds source, the four stage 2 legs, habit-tracker and photo-filter: 5,000 in all (`Sweep`: the first seeds are fixed, the rest drawn from `WB_SEED`; `WB_SWEEP=full` six times as many) |
| `tests/it/hash_edges.rs` | NaN payloads and `-0`, a `Blob`, a 3,000-deep chain in 4 frames and a left chain refused for want of frames, a byte-flip control, the refusals by name, the tables' size |
| `tests/it/json_edges.rs` | the probes of an independent review: a non-finite number for a float, a number past its range, a NUL in a name, a number token of 150 digits, a list or map past its `max`, a refusal's words, a refused read that took the region, a NUL written whole; no text crashes the reader, no flipped byte makes the writer read past its memory |
| `tests/it/json_reasons.rs` | both readers on a ledger program (not a game: a union, a set of records, a map past its `max`, a tuple, vectors, `Bytes`, wide integers, ranges, optionals and defaults): the same verdict, the same whole reason (words and path) for each of about 120 refused texts, the same hash for each read, and a 40,000-member set |
| `tests/it/json_parity.rs` | `bj_write` equals the Rust writer's text for the corpus and 5,000 generated states; the read of the written text gives memory the hash agrees with (host-level refusals accepted by C alone); a text that does not read refuses with the Rust reader's reason — wrong type, past range, missing field, unknown member or case, unknown field, duplicate key, trailing junk, truncation, invalid UTF-8, a nest past the bound; `json.c` warning-free under `-std=c11 -Wall -Wextra -Werror` (and `-pedantic`), no allocator call, no writable global |
| `tests/it/header.rs` | the goldens (csv-explorer, habit-tracker, epidemic, lens-bench's scene, the kinds source) each compiled with its stub under `-pedantic` and run; every Program of the corpus and the examples compiles or is refused by name; the draft headers' functions equal csv's and habits' generated ones; the naming rule; a port record with a list refused by port name; a union, a value and an event output port |
| `src/header/names.rs` (unit tests) | the keyword rule, the collision order, case, a name with no C spelling |
| `tests/it/fixtures.rs` | the programs: the kinds source (every type kind), the legs, the two examples |

## Traps

- **A header golden differs after a change to wb-run's ports or a Program's `///`** → the header is generated from them; run with `WB_BLESS=1`, read the diff, commit it with the change. (confirmed 2026-12-12)
- **`gcc` on macOS is clang** → `cc::compilers()` lists a real gcc only when `gcc --version` does not say clang; the header tests ran clang only here. (confirmed 2026-12-12)
- **A C hash differs from `Resident::hash` only in a name's integer** → bench-rt writes a `<Name>.Value`'s integer as 8 bytes; the table marks that node `BH_INTX`. (confirmed 2026-12-11)
- **`nm` shows `s _K` for a `static const` table on macOS** → a const section, not a writable global; the test reads the compiler's assembly for `.data`/`.bss` instead. (confirmed 2026-12-11)

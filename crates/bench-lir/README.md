# bench-lir: the memory LIR under bench-wasm

Scalar code over one linear memory, which compiled Bench is lowered to before any backend. bench-wasm lowers Bench IR to this LIR, then encodes it as wasm; a later C backend reuses it ([the design](../../project/2026-12-05-bench-wasm-design.md), sections 1 to 3). Layout, reference counts, copy-on-write, budgets and traps are decided here once, backend-neutral, and run natively by an interpreter so `cargo test` can hold the lowering to bench-eval. This crate holds the LIR's data, the **layout function** every consumer shares, the **run block**, the **region**, the **runtime prelude written in LIR**, a **verifier**, a deterministic **printer** and the **interpreter**. No lowering, no encoder. No I/O, no crate beyond the workspace's, builds for `wasm32-unknown-unknown`. There is no serialized form.

```rust
use bench_lir::*;
use bench_rt::Budget;

// fn twice(x: i32) -> i32 { return x + x }
let mut b = FuncBuilder::new("twice", &[ScalarTy::I32], &[ScalarTy::I32], false);
let x = b.param(0);
let s = b.let_(ScalarTy::I32, Op::Bin(BinKind::Add, ScalarTy::I32, x.into(), x.into()));
b.emit(Stmt::Return(vec![s.into()]));
let mut p = Program::default();
let f = p.add_func(b.finish());

assert!(verify::verify(&p).is_empty());
let run = Machine::new(&p).run(f, &[Const::I32(21)], Budget::default(), &mut NoImports);
assert_eq!(run.result, Ok(Returned::Value(vec![Const::I32(42)])));
println!("{}", print::print_program(&p));
```

## API

| Item | Does |
|---|---|
| `Program { funcs, imports, sites, heaps, runtime, data, params, prims }` | the whole program (`lir.rs`); `add_func`, `add_site`, `add_import`, `func`, `find_func`. `params` is the param table: a `ParamSlot { id, ty, at, mem, build }` per param of the IR program. `prims` is the primitive table: a `PrimEntry { name, args, result }` per bridged primitive and types (below, "The primitive bridge") |
| `codec::write_params(mem, &table, &[(ParamId, bits)])`, `Codec::param_bits` | what a host writes before each call: every table entry, the live bits of a param it set (`param_bits` checks the record's declaration and form) and the build bits of the rest |
| `Func { name, params, locals, results, status, blocks, body }` | one function: `locals[..params]` are the parameters, every local starts at zero; a block arena, `body` the root block; `status` means an `i32` status comes before the results |
| `Stmt`, `Op`, `Operand`, `Const`, `Callee`, `Mem`, `UnKind`, `BinKind`, `ScalarTy` | the nodes (below); `Const` compares floats by bits |
| `LocalId`, `FuncId`, `ImportId`, `SiteId`, `HeapId`, `BlockId`, `Label` | indexes; a label is unique in its function |
| `Import`, `Site`, `Heap`, `HeapKind`, `Runtime` | a host function (`status`: it returns a status first and a call of it passes a trap up, as the bridge's `RT_PRIM` does); a trap site; a counted block kind; the prelude's function ids |
| `bridge::Bridge` | the primitive bridge (below): `Bridge::new(&ir, &lir)`, `call(mem, block, prim, site, args, result) -> status`, `calls()` (bridged calls per primitive, the debug counter), `reset_calls` |
| `FuncBuilder` | builds a function with a cursor (`let_`, `emit`, `block`, `loop_`, `if_`, `if_else`); checks nothing, so a test can break any rule |
| `layout(&TypeTable, TypeId) -> Result<Layout, LayoutError>` | **the** layout function (below): `Layout { flat, size, align, shape }` |
| `Shape`, `box_contents`, `is_boxed`, `heap_table`, `pointers_of`, `align_up` | a value's slots and offsets; a boxed type's contents; whether a type is boxed; every block kind the given types reach, in first-met order (the program's `heaps`) |
| `add_prelude(&mut Program)` | appends the prelude's functions and the `rt_chunk` import, generated from `heaps`, and sets `runtime` |
| `Machine::new(&Program)`, `run`, `begin`, `call`, `region`, `with_memory_limit` | the interpreter (below) |
| `Region` | the interpreter's memory: run block, chunks, bounds-checked access, `counts`, `trap`, `live_blocks`, `copies` |
| `run_block::*` | the run block's field offsets, `trap_code`/`trap_kind`, `STATUS_OK`/`FAILED`/`TRAPPED`; its operations as Rust over `BlockMem` (`charge`, `settle`, `reserve`, `fits`, `record_trap`): the one expansion the interpreter's `Charge`/`Settle`/`Reserve` and the bridge share |
| `Returned`, `LirError`, `Run`, `Imports`, `NoImports` | a call's values or failure; a trap (bench-rt's `Trap`) or an internal error; the host's imports (`Imports::bridge` hands the machine the program's bridge, with which it serves `rt_prim`) |
| `verify::verify(&Program) -> Vec<Finding>`, `Rule::code()` | the verifier (below) |
| `print::print_program`, `print::shape`, `print::konst` | the text the goldens compare (below) |
| `ops::{bin, un, convert}` | the scalar operations' meaning, on bits |

## The LIR

**Three-address and structured.** An operation's operands are locals or constants, never nested operations, so the only nesting is control, bounded by `MAX_NEST` (512). Statements:

| Kind | Statements |
|---|---|
| compute | `Set { dst, op }` with `Op`: `Move`, `Un`, `Bin`, `Convert`, `Reinterpret`, `Select`, `Load { mem, addr, offset }`, `RunBlock` (the run block's address) |
| memory | `Store { mem, addr, offset, value }`, `Copy { dst, src, len }` (overlap-safe), `Fill { dst, byte, len }` |
| calls | `Call { dsts, callee: Func(f) \| Import(i), args }`; no indirect calls |
| control | `Block { label, body }` (a `Br` leaves it), `Loop { label, body }` (a `Br` starts the next pass; falling off leaves), `If { cond, then, els }`, `Br`, `BrIf`, `BrTable` (an index past the end takes the default), `Return`, `Fail` |
| budgets | `Tick(site)`, `Enter(site)`, `Leave`, `Charge { n, site }`, `Reserve { n, site }`, `Hold`, `Settle(site)`, `TrapIf { cond, kind, site }` |
| heap | `Alloc { dst, size }`, `Dup(p)`, `Drop { value, heap }`, `Unique { dst, value, heap }` |

Semantics a backend must keep: integer arithmetic wraps; integer division and remainder by zero, and `DivS` of the lowest value by -1, never reach the instruction (the lowering tests first; the interpreter calls one an internal error); shifts take the count modulo the width; `Min`/`Max` are wasm's (a NaN wins, -0 is below +0); `Nearest` rounds half to even; **a float-to-integer `Convert` saturates** (NaN gives 0: wasm's `trunc_sat`), so it never traps; 8- and 16-bit `Mem`s load into `i32`, signed or not, and store the low bits. Conditions are `i32`, true when not zero.

The budget statements match bench-rt's `Meter` exactly: `Tick` counts the step, then traps `steps` if over (the trapping step is counted); `Enter` traps `depth` before raising the depth, else raises it and keeps the peak; `Charge` counts `n` cells (an `i32` read unsigned), then traps `cells` if over; while a `Hold` is open it adds `n` to the held count instead, and `Settle` closes the hold and charges the count; `Reserve` traps `cells` if `n` more would pass the budget, counting nothing.

The heap statements expand to the prelude's functions: `Alloc` to `rt_alloc`, `Dup` to `rt_dup`, `Drop` to `rt_drop(p, h)`, `Unique` to `rt_unique_<h>`. `rt_grow(list, need, items_at, stride) -> list` (list growth) is a plain `Call` of `runtime.grow`.

## The status protocol

A function with `status` returns an `i32` before its results: **0** returned, **1** failed (`Fail`, with the failure's values in the result slots), **2** trapped. A statement that can trap (`Tick`, `Enter`, `Charge`, `Reserve`, `Settle`, `TrapIf`, a call of a status function) stands only in a status function (L106). On a trap it writes the kind and site to the run block and **returns 2 from the function at once**, with the result slots unspecified. A `Call` of a status function takes the status into `dsts[0]` and the results after; when the callee returned 2 the caller returns 2 at once too, so `dsts[0]` only ever sees 0 or 1 and the lowering tests it only for a failure. **Depth ceiling.** The engine stacks at most `MAX_FRAMES` frames and `MAX_STACK_WORDS` local words (so a few huge frames cannot take gigabytes outside the region limit). A call past either traps `depth`, at the site of the latest `Enter`, however large the depth budget: the ceiling is the engine's, so its count need not match bench-eval's (host-stack-bound) and a counted recursion can reach the trap before its own budget. Code that never passed an `Enter` has no site and ends in `LirError::Internal`. `MAX_FRAMES` is the one constant for the frame count; the compiled engine's ceiling is separate and measured apart. (decided 2026-12-06, UIiTjC)

**Calling conventions the lowering must meet.** `Charge` reads `n` as an unsigned `i32` (the lowering clamps a negative count first). `rt_grow` frees its input list, so it must be handed a unique one (`Unique` first); a shared list passed in is a use after free.

A trap never unwinds counts or depth: the run is over, and the region is freed whole. The prelude and imports have no status, but for an import marked `status` (the bridge's `rt_prim`): a call of it takes the status into `dsts[0]` and passes a 2 up as a call of a status function does; the import wrote the record, and a record of kind 0 is its internal error (`LirError::Internal`). The interpreter reports a top-level 2 as `LirError::Trap(Trap { kind, file, span, function })` from the site table, and 1 as `Returned::Failed`.

## The layout table

`layout(types, ty)` is the one definition of where a value sits (design section 1). Flat slots are what a local, parameter or result holds; memory is a list item's or a box's bytes. Fields are naturally aligned in declaration order, and `size` is rounded up to `align`, so it is also the stride.

| bench-ir type | Flat slots | In memory |
|---|---|---|
| `u8`, `bool` | one `i32` | 1 byte, unsigned |
| `i16` / `u16` | one `i32` | 2 bytes, signed / unsigned |
| `i32`, `u32`, `Char` | one `i32` | 4 bytes |
| enum | one `i32` | 1 byte up to 256 members, 2 up to 65,536, else 4 |
| `f64` / `f32` | one `f64` / `f32` | 8 / 4 bytes |
| `vec2`..`vec4` (`f64` or `f32`) | n floats | n floats inline |
| record, tuple | the fields' slots in order | the fields inline, aligned, in order |
| a `Param` record (`RecordKind::Param`: `ParamF64`, `ParamInt`) | its `value` slot, then an `i32` **reference slot**: 0 for a plain record, else one more than its param's place in `Program::params` | `value`, then the reference as 4 bytes at its alignment |
| `T?` | a presence `i32`, then `T`'s slots | a presence byte, then `T` at its alignment |
| union, closure union | a tag `i32`, then the **pool**: for `i32`, `i64`, `f32`, `f64` in that order, as many slots as the case needing most of that type; a case's k-th slot of type t is the pool's k-th slot of type t | the tag (sized as an enum), then every case's fields from one payload offset (the tag rounded up to the largest case alignment); size covers the largest case |
| list, `String`, `Bytes`, map, set | one `i32` pointer | the pointer (4 bytes) |
| a nominal type that holds itself without passing a list, string, map or set (every nominal type on such a cycle) | one `i32` pointer to a counted box | the pointer |
| `Unit` | none | 0 bytes |

`Shape` carries, at every scalar, its flat `slot` and memory `offset` within the whole value, so a field's slots and offsets are read off its sub-shape. `Shape::Pointer { ty }` names the type whose block it points at.

**Heap blocks** (`HeapKind`, made by `heap_table`; every word little-endian): a **list** is `[count: u32][len: u32][cap: u32]`, then `cap` items of `stride` bytes from `items_at` = 12 rounded up to the item's alignment (16 for `f64` items); `Bytes` is a list of `u8`; a **string** is `[count][byte length][code point count]`, then UTF-8 bytes from 12; a **box** is `[count]`, then the value at 4 rounded up to its alignment. A count of **0 is immortal** (constants): `dup` and `drop` leave it alone, and so they do a null pointer. A **map** or **set** is `[count][len][cap][index]` (four words), then `cap` entries from `items_at` = 16 rounded up to the entry's alignment, **in insertion order**: a map's entry is the tuple `(key, value)` by the layout function, a set's the key alone (`entry_layout`). `index` is 0 or a raw block the map owns (below); `rt_grow` serves maps as it serves lists (the index word moves with the block), `rt_kids` frees the index, and `rt_unique` makes a copy that has none. `Bytes` is a list of `u8`.

## The run block

At one address (`Op::RunBlock`; an imported global in wasm). Little-endian fields, offsets in `run_block`:

| Offset | Field | Type |
|---|---|---|
| 0 | steps left (wraps below zero on the trapping step) | `u64` |
| 8 | cells left (wraps likewise) | `u64` |
| 16 | current depth | `u32` |
| 20 | peak depth | `u32` |
| 24 | depth budget | `u32` |
| 28 | held count of an open hold, -1 when none | `i32` |
| 32 | trap kind (`trap_code`: 1 and up in bench-rt's order, 0 none) | `u32` |
| 36 | trap site | `u32` |
| 40 | live value blocks (allocated, not freed) | `u32` |
| 44 | copies `Unique` made | `u32` |
| 48 / 52 | the allocator's bump pointer and chunk end | `u32` |
| 56 / 60 / 64 | the drop loop's pending stack: block, length, capacity | `u32` |
| 72 | free-list heads, one per size class (28) | `u32` each |
| 184 / 188 / 192 | the comparison loops' pending stack (`==`, `contains`, key hashing): block, length, capacity, in 12-byte entries | `u32` each |

Counts are read back as bench-rt's `Counts`: steps and cells are the budget minus what is left (wrapping), depth is the peak.

## The region and the prelude

The interpreter's `Region` is a linear memory: a 16-byte null guard, the run block, then **chunks** handed out by `rt_chunk(bytes) -> address` (16-aligned, zeroed, never moved). A new run (`Machine::begin`) frees every chunk at once, as the core frees a run's chunks when it ends or traps. Every access is bounds-checked: outside the memory or in the null guard is an internal error.

`add_prelude` generates the prelude in LIR from the heap table, so every backend runs the same code: `rt_alloc_raw` and `rt_alloc` (a block from its class's free list, else bumped from the current chunk, else a new chunk of at least 64 KiB; `rt_alloc` sets the count to 1 and counts it live), `rt_free_raw` and `rt_free`, `rt_dup`, `rt_release` (one count less; at zero, onto the pending stack), `rt_drop` (release, then pop pending blocks until none is left: **iterative**, so a 100,000-deep chain never deepens a stack), `rt_grow`, `rt_walk_push` (a pending entry for the comparison loops), and per heap kind `rt_kids_<h>` (release a dead block's heap fields, testing optional flags and union tags, then free it) and `rt_unique_<h>` (the block itself at count 1; else a copy, its heap fields dup'd, one count less on the original, and one more in `copies`).

## The interpreter

`Machine::new(&prog).run(func, args, budget, imports)` begins a run and calls a function; `begin` and `call` split it, so a codec can write arguments into the region between them, and `region()` reads results after. Frames and control live on the heap: no program grows the host stack. A run reports `Run { result, counts }`: `Returned::Value` or `Failed`, or `LirError::Trap` (bench-rt's `Trap` with the site's kind, file, span and function) or `LirError::Internal` (a bad id, an unguarded division, an access outside memory, a missing import, uncounted recursion past `MAX_FRAMES` frames, a function with results that falls off its end). It never panics. Imports other than `rt_chunk` go to the host's `Imports`.

## The printer

One line per declaration and statement; blocks indent by two spaces and close with `}`; operations print wasm-flavored (`i32.add l0, 1:i32`, `load.i16s l9 +4`, `convert.s f64->f32 l1`); constants as `<value>:<type>` (a NaN with its bits, `nan(0x7ff8000000000000):f64`); heaps with their shapes (`list items_at=16 stride=8 f64@0#0`: mem, offset, slot). A bad block prints as `b?<n>` and control past `MAX_NEST` as `...`; it never panics. The goldens are `tests/golden/`.

```text
fn f0 every(l0: i32, l1: f64) -> (i32) status
  local l2: i32
  tick s0
  enter s0
  l2 = i32.add l0, 1:i32
  ...
  leave
  return l6
```

## The verifier

A finding is a kit bug, never the author's: `Finding { rule, func, message }`. It never panics and walks control by recursion bounded by `MAX_NEST`.

| Code | Name | Refuses |
|---|---|---|
| L101 | bad-id | a function, local, block, import, site or heap id outside its table; a runtime naming a missing function or import, or not one unique function per heap |
| L102 | type-mismatch | an operand, argument, stored value, result or destination of the wrong scalar type; a condition, address or count that is not `i32` |
| L103 | bad-arity | a call's arguments or destinations, or a `Return`'s or `Fail`'s values, of the wrong count |
| L104 | bad-label | a branch to a label no enclosing block or loop binds; a label bound twice |
| L105 | shared-block | a block reached from two statements (or a cycle) |
| L106 | no-status | a statement that can trap, a `Fail`, or a call of a status function in a function without a status |
| L107 | bad-site | a site whose kinds lack the statement's (`Tick` steps, `Enter` depth, `Charge`/`Reserve`/`Settle` cells, `TrapIf` its kind) |
| L108 | unbalanced | `Enter`/`Leave` that do not match on every path that does not trap: a return, a fail or the body's end at a depth other than 0, a leave with no enter, branches or arms meeting at two depths |
| L109 | too-deep | control nested past `MAX_NEST` |
| L110 | no-runtime | a heap statement in a program with no prelude |
| L111 | bad-operation | an operation at a type it does not take (`Div` on an integer, `Clz` on a float, a conversion to the same type) |
| L112 | no-return | a function with results whose body can end without `Return` or `Fail` |

Not checked, on purpose: that a charge sits where bench-eval charges (the parity tests do), that an address is in bounds, that a division was guarded.

## Lowering from Bench IR

`bench_lir::lower::lower(&bench_ir::Program, &[&str]) -> Result<lir::Program, NotCompiled>` lowers scalars, checked integers, vectors, records, tuples, optionals, unions and closure unions (flattened by `layout`), **lists and strings**, **recursive types as boxes**, **maps, sets and `Bytes`**, control, counted calls, failure and `inout`, and **every other primitive through the bridge** (below). Anything else is `NotCompiled { form, span }`, never internal, and a program with any such form is not compiled (the per-program fallback); what is still refused is listed under "Refusals" below. Each entry becomes a wrapper `entry$<name>(args, result) -> status` that reads its arguments from memory (a `u32` count first), runs entry defaults, calls, drops the value arguments the host made, and stores the result; then `heap_table` (rooted at the pointer types the code used, so a type's index is its `HeapId`) and `add_prelude`. `LirEngine` implements bench-rt's `Engine` over the interpreter with the shared codec (`codec.rs`, over the `CodecMem` trait, so the wasm engine reuses it); it releases what it read out, and `live_blocks()` is the count left (zero unless something leaked). Code: `src/lower/`; the file map is the module list in `lower/mod.rs`.

- **Counted calls are charged by the caller**: `Tick; Enter; Call; Leave` at the call's span, since a callee does not know it. Core bodies are lowered once per entering span, so their traps and charges report at the user's call. Every function has a status. Result slots are the result, then the failure, then each `inout`, unshared. Constants are inlined from the IR's computed values. `charge`/`reserve` clamp a negative count to 0. Float `%` and bench-math functions are imports, named once in `lower/arith.rs` (`host_math`); a host serves the same names.
- **Reference counts** (`lower/own.rs` has the rules): parameters are borrowed; a local owns its pointers and is dropped, and its slots zeroed, at its scope's end or where a `break`/`continue` leaves it (a `return` drops every live scope); an expression value is owned or borrowed, and a consumer that keeps it `dup`s a borrowed one while one that only looks drops an owned one. An `inout` argument is moved out of its place (the slot zeroed) and written back from the result slots. A pointer inside an optional or a union is touched only under a test of its flag or tag, because a union's pool slots are overlaid.
- **Copy-on-write**: a change through a place (`walk` in `lower/place.rs`) `Unique`s every list on the path and writes the unique pointer back; a list held once is changed where it is. `for x in list` holds its own count of the list, so a change inside the body copies it.
- **Boxes** (leaf `IoXK6F`; `lower/boxed.rs`). A boxed type's value is one `i32` pointer to a counted box; the box holds `box_contents` (the type's own fields, with a field of the same type a pointer again) at `align_up(4, align)`. Making a record or case builds the flat contents by the contents layout and allocates the box; a field read, a `switch` and a case test load the contents (or only the tag) from the box, borrowing its pointers, and a temporary box that is read is released after its part is kept. A place step into a boxed value `Unique`s the box and writes the unique pointer back where it was found (a box held once changes in place; each shared box on the path copies once); the target is then the box's memory, like a list item. Constants are immortal box blocks in the image. A `Param` record that is boxed is refused. `==` on a boxed value is refused until the equality leaf. The codec is iterative over boxes: a write puts each box's contents on a pending stack, a read builds the boxes a value reaches inside out (`ReadCx`), so a 100,000-deep value crosses on a 256 KiB thread; every other codec recursion follows the type, which is bounded.
- **Equality, order and keys** (leaf `fdnNAQ`; `lower/equal.rs`, `hash.rs`, `find.rs`). `==` and `!=` on any type the lowering lays out (lists, strings, tuples, records, optionals, unions, boxes) is bench-rt's `eq_one`: IEEE, so a `nan` is unequal to itself, a typed name's `int` equals the `float` of its value, and an absent optional equals an absent one. The same walk, in SameValueZero mode (`nan` equals `nan`; `-0 == 0` holds in both), serves `contains`, `indexOf` and `lastIndexOf` on a list (native; the item type must be the needle's) and is the key compare for maps. It follows the type and the shape together; what lies behind a counted pointer is compared by a loop with a pending stack in the run block (`rt_walk_push`): one *step* function per list or box type compares a block's own parts and pushes the pairs inside, and one driver `rt_eq` pops pairs and dispatches on the heap kind, so a 100,000-deep value costs no stack. A pair of identical pointers is skipped under SameValueZero, and under IEEE when the pointee's type holds no float or vector (`float_free`: a value equals itself there, but a `nan` inside does not). Strings compare in place; a string's order is `str_cmp` over bytes (UTF-8 byte order is code point order). Comparing counts nothing and never traps. `==` on a type holding a map, set or `Bytes` stays refused until the maps leaf. **The key hash** (`hash_values`) is murmur3's mix over 32-bit words, finished with `fmix32`: one word for an integer, boolean, character or enum member, two for a float after `-0` becomes `0` and every `nan` one `nan`, one for a string (FNV-1a over its bytes), a list's length then its items, an optional's flag then its value, a union's tag then its case's fields; a typed name's `int` and `float` mix as the float they equal. Blocks inside are visited later from the same pending stack, in an order equal values share. A key holding a map or set is refused (its equality ignores order, so its hash would need an order-free sum). `probe_eq` and `probe_key_hash` (hidden) lower one function over a type for the tests that hold both to bench-rt's `val_eq`, `same_value_zero` and SameValueZero.
- **Maps, sets and `Bytes`** (leaf `0ToOZQ`; `lower/map_fn.rs`, `lower/maps.rs`). Per map type the lowering generates `map_find(m, key...) -> position or -1`, `map_slot(m, key...) -> (m, position, added)` (the entry of a key, added with a zero value and the key counted for the map when missing; `m` unique) and `map_remove(m, key...) -> m` (the entry's counts go, later entries move down, the index is dropped: O(n), as bench-rt's `OrderedMap::remove`); everything below calls them. **Keys** compare as SameValueZero and hash by `hash.rs`, so a record, list, tuple, string, float or boxed value may be a key; a map or set as a key is refused. **The index** is a raw block `[slots]` then pairs `[hash][position + 1]`, open addressing with linear probing, never more than half full: a map is scanned while it has at most `INDEX_THRESHOLD` entries; a lookup in a larger one with no index builds it (the first lookup of a map made by a loop does), except in an immortal constant map, which is always scanned, an insert that would fill it half drops it for the next lookup to rebuild at twice the size, and a copy-on-write copy starts without one. The index never moves an entry, so insertion order is all a program, the codec and the binary form see. **Forms**: literals (`MakeMap`/`MakeSet`: the later of two equal keys' values, the first one's place), an empty `[]` of a map or set type is a block of its own (not the immortal constant: the first change must not copy it), `m[k]` as `get` (`<V>?`, the value counted when the map was a temporary), `contains`, `count`, `keys`, `values` and a set's `items` (a new list, its length charged before it is built), `Set(<list>)` (the distinct members, charged once built), `KeyMissing` (a walk that bails out instead of trapping), `insert` on a set (one cell if new), `remove` on a set or map, `for (k, v) in <map>` (the entries as a list's items, the map held for the loop), and a place step through an entry. A place walk that *changes* makes each map on its path unique, finds or adds the entry (a zero value; the key's cell is charged once the whole walk is done, one `Charge` of 1 each, so an open hold adds them to its held count) and is then the entry's value in memory like a list item. `==` on maps and sets ignores order (`eq_map_step`: the lengths agree and each entry of the first has its key, as SameValueZero, in the second with an equal value). **`Bytes`**: the literal and `Bytes(<[u8]>)` (the same block, a cell per byte), `count`, index, `for`, `+` and `==` are native (`list_info` serves it as a list of `u8`); its other primitives are bridged.
- **Cells**: `push` charges one per item after the capacity checks (none in a core body); `+` on lists charges the added items after the capacity check, on strings the characters of the right side; `concat` charges the characters of the text made, once; literals, copies, assignment and index are free. `rt_grow` is called through a stand-in id patched when the prelude is added.
- **Constants** of a heap type are immortal blocks in `Program::data`, an image the backend places, and the lowering holds absolute addresses into it: `lower` addresses it from `region::DATA_BASE` (the interpreter's memory); `lower_at(p, entries, data_base)` takes the address of a backend whose memory is not the interpreter's (the core's linear memory, where the image sits in a chunk the core allocated). A module has no data section, so the core writes the image once at instantiation with `codec::place_data`.
- **Live params** (leaf `BBesb8`; `lower/param.rs`). The image starts with a **param table**: 8 bytes per param of the IR program (`bench_ir::Program::params`, in that order), each holding its build-time value; `Program::params` says where each sits and how (`mem`). A read of a param's constant (`Const`) loads the value from its table entry and makes a reference (reference slot = place + 1); a constant or literal that holds a reference (`Value::Param`) is inlined with its copy and its reference slot; `value` on a `Param` record (a `Field`, or a place read) is the table entry `table + (r - 1) * 8` when the reference slot `r` is nonzero (one `if`), else the record's own slot; a place write to `value` zeroes the reference slot (the record becomes plain, as bench-eval's place does). A `Param` record made in code (`Make`) is plain. The codec writes a `Val::Param` with its reference slot and reads a nonzero one back as a `Val::Param` of the param it names. `==` on a type that holds a `Param` record is `NotCompiled` ("== on a Param"): bench-rt compares the copies and ignores the reference, the shape's compare would compare the reference slots. `LirEngine::set_param` keeps the live bits and writes the table after `Machine::begin` places the image, before each call.
- **Typed-name values** use the ordinary tagged layout (the IR's union is transparent only in the IR interpreter).
- **Layout limits**: `layout` refuses past `MAX_FLAT_SLOTS` slots or `MAX_VALUE_BYTES` bytes with `LayoutError::TooLarge` (a doubling tuple is memoized per `(type, unbox)` and stops at the first overflow), and the lowering reports it as `NotCompiled`.
- **Parity** (`tests/lower_corpus.rs`, `lower_edges.rs`, `lower_heap.rs`, `lower_ports.rs`, `lower_seeds.rs`; bench-ir's `run_common` and `progen` included by path): the corpus programs, the three ports (optics' raw and aimed rays bit for bit, the timing driver's `spotWork`/`rawWork`, `fm.bench`'s `voice`) and every cut-budget run agree with bench-eval on value, trap and counts, with no block live after a result is read out. A vector's lanes past its size are zeroed on both sides before comparing (`norm`). Progen seeds all hold a map, set or `Bytes`: all 200 fast seeds and all 5,000 of the prerelease sweep (seeds 1,000 to 6,000) compile and agree, at the sweep's budget and with each budget cut one short.

## Refusals

What `lower` still answers with `NotCompiled { form, span }`, after the corpus (264 of the 275 programs compile, 10 of the others being refused by bench-ir itself and 1 by the first row below), the three ports (every entry), the stage 2 legs' hooks (696 hook runs, none refused) and 5,200 generated programs. The program runs interpreted instead.

| Form | When | Why |
|---|---|---|
| `constant that traps` | a top-level constant whose initializer traps | bench-ir keeps no value for it, and bench-eval reports the trap at build under the run's budget; compiled code runs no initializers |
| `change next` | `next()` on the kit's `Rng` (a hook's `inout Rng`) | the draw is bench-rt's (`core_call_named("next")`) and the bridge has no changing call yet; a hook that draws runs interpreted |
| `== on a Param` | `==` on a type that holds a `Param` record | bench-rt compares the copies and ignores the reference slot (see "Live params") |
| `key hash of a map, set or Bytes`... | a map or set whose key type holds a map or a set | equal maps may be in different orders, so their hash needs an order-free sum; nothing needs one |
| `recursive Param record` | a boxed type that is a `Param` record | none exists |
| `prim <name> given a function` | a bridged primitive handed a function value | bench-rt would call it back; none is reached (the higher-order functions are Bench bodies) |
| `expression nested too deep`, `control nesting`, `type (TooLarge/TooDeep)` | the lowering's own limits (160 nested expressions, 440 nested blocks, `MAX_FLAT_SLOTS`, `MAX_VALUE_BYTES`) | the lowering recurses on the host stack; a layout past the limits is refused, never wrapped |

**A constant's initializer is not charged.** bench-eval computes every top-level constant first, under the run's budget, then resets its counts; compiled code takes each constant as a value (`Program::data`), so a budget smaller than a constant's own cost traps in bench-eval's initializer and not in compiled code. Only a budget below the initializer's cost shows it, so the cut-budget tests (`lower_corpus`, `review54b_probes`) skip a cut run that trapped before `main` counted anything. The faithful fix is to run the program's `inits` first and reset the counts (the host's `LirEngine::run` and bench-wasm's engine both); not built.

## The primitive bridge

Every bench-rt primitive without a native lowering (`split`, `slice`, `trim`, `show`, `format`, `join`, `chars`, `toInt`, `first` of a list of strings, `min` of a list, ...) runs bench-rt's own code on values read from the region (leaf `LAGjfu`; [the slice 2 plan](../../project/2026-12-06-bench-wasm-slice2-plan.md), section 2). Native are list `count`, `+` on lists and strings, `concat` of strings, `Char`, the budget primitives and the scalar math in `lower/arith.rs`; a primitive over heap values, or a scalar one `arith.rs` does not lower, is bridged. Code: `src/bridge.rs` (the call) and `src/lower/bridge.rs` (the lowering).

- **The import.** `env.rt_prim(prim, site, args, result) -> status`, a status import added the first time a program bridges a primitive (a program that bridges none does not import it, so its module needs no `rt_prim` from its host). `prim` numbers the **primitive table** (`Program::prims`): one `PrimEntry { name, args: [(type, offset)], result }` per primitive name and types, so the bridge knows the bench-rt name and the types without guessing. `site` is the call's trap site. `args` and `result` are two areas laid out by the layout function: each argument at its alignment from 0 of the args area, the result at 0 of the result area.
- **The areas are in the constants image**, one pair per table entry, not allocated per call: a bridged primitive never calls back into Bench code, so no two bridged calls are in flight at once, and an entry's areas are free again once its result is loaded. The arguments are stored borrowed (the bridge only reads them); the result's blocks are fresh (count 1) and owned by the caller, which drops them by the ordinary rules.
- **One implementation.** `Bridge::call` reads the arguments into `Val`s with the shared codec, runs bench-ir's `interp::call_prim` (the IR interpreter's own primitive dispatch, which ends in bench-rt's `core_call_named`), and writes the result back with the codec. The LIR interpreter serves the import natively (the host's `Imports::bridge`); the core's wasm exports `rt_prim`, which bench-wasm's engine routes to the running module's bridge (bench-wasm's README).
- **The meter is the run block.** The bridge's `CoreHost` charges with `run_block::charge` (the LIR's `Charge` exactly: held while a hold is open, else counted, then the cells trap), guards with `run_block::fits` (`Reserve`), and on any trap writes the kind and the call's site (`record_trap`) and returns 2. So a bridged primitive counts and traps as the interpreters do: it is their code. Status 0 means the result is written; a primitive never fails, so the bridge never returns 1. An internal error (a bad table entry, a value the codec cannot read or write) is status 2 with trap kind 0.
- **What it refuses.** A primitive given or giving a function value (`NotCompiled`, "prim <name> given a function"): bench-rt would call it back (`CoreHost::call_value`), and compiled code is not re-entered from a primitive. None is reached today: the higher-order core functions (`map`, `filter`, `sorted`, `splitBefore`, ...) are Bench bodies (`core_bodies.bench`), lowered like any other code, so no `Prim` node takes a function. The bridge's `call_value` is an internal error should one appear.
- **The counter.** `Bridge::calls()` counts bridged calls per primitive name, for the measurement leaf's ranked list; `LirEngine::bridge_calls()` and bench-wasm's `Compiler::bridge_calls(ir, entry)` read it.
- **Room to optimize.** Each bridged primitive is one table entry: lowering one natively later changes the dispatch in `expr_heap.rs`/`arith.rs` and no caller, no other entry, no area.
- **Before and after.** `cargo test -p bench-lir --test lower_corpus -- --nocapture`: 169 corpus programs compiled before the bridge, 220 with it, and no `prim` form is refused any more; every cut-budget run agrees (502 of them, all trapping).
- **A hold and a bridged charge.** The bridge charges as `Charge` does, so a bridged primitive inside an open hold would add to the held count. No program reaches that shape today: `hold`/`settle` bracket only the default stores of a place walk through maps (bench-ir's `flush_inserts`), which hold no primitive call, and maps are not compiled. The IR interpreter's own `CoreHost::charge` does not look at its held count; if a primitive ever runs inside a hold, the two must be made to agree first (`tests/run_block.rs` holds the run block's side).

## Decisions

The leaf's open items, and the choices this crate made where the design was silent; each with the option passed over.

- **Per-type dup and drop are generated LIR functions**, one `rt_kids_<h>` and one `rt_unique_<h>` per heap kind, walked from the layout's shapes, under one generic iterative drop loop. *Passed over*: a descriptor table in memory interpreted by a fixed prelude (no per-program code, but a small interpreter written in LIR, slower per field, with tag-conditional descriptors for unions). Right if the module's size matters more than drop speed.
- **Size classes are powers of two from 16 bytes** (class c is `16 << c`, 28 classes up to 2 GiB), each with a free list, bumped from chunks of at least 64 KiB. *Passed over*: finer classes (about 1.25x apart), which waste less. Right if the speed leaf finds memory, not time, the limit.
- **The printer's syntax** is line-per-statement with wasm-flavored names and bench-ir's `<value>:<type>` constants. *Passed over*: wasm's S-expression text. Nothing parses the LIR, so readability won.
- **Three-address form.** *Passed over*: expression trees, which save the encoder some `local.get`/`local.set` (wasm engines remove them anyway) but make a deep IR expression a deep LIR tree that every walk must handle with explicit stacks.
- **A call passes a trap up implicitly**; the status is still a real result in `dsts[0]`. *Passed over*: the lowering writing the test after every call (more LIR, the same wasm).
- **Named labels**, unique per function; the encoder turns them into relative depths. **Locals start at zero**, as in wasm.
- **The drop loop dispatches on the heap id by a chain of `if`s** (cost per freed block grows with the number of heap kinds). *Passed over*: `br_table`, whose nesting grows with the heap count toward `MAX_NEST`. Right to revisit if a profile shows drop dispatch.
- **List items and box values start at their alignment** (`items_at`, `at`), so an `f64` item is 8-aligned for a C backend.
- **The param table is a block of the constants image the host writes before each call** (`codec::write_params`). Compiled code reads a param with a load from a constant address (a top-level `.value`) or one computed from the reference slot (a held reference), so no JavaScript and no host call is on the read path; the host writes at most 8 bytes per param per call, in Rust, through the same memory interface the codec uses. *Passed over*: wasm globals the host sets (a mutable imported global per param: the core is itself wasm and cannot set another instance's global without JavaScript or an exported setter per param, and a held reference would need a `br_table` over the globals to pick one); a pointer to a host-owned table in the run block (one more load on every read, and a run block that grows per program); an import call `param(id)` (a call per read, through the thin layer's import resolution).
- **The bridge allocates with the program's own `rt_alloc`, called once more while compiled code runs** (leaf `LAGjfu`'s open item). In the LIR interpreter the machine serves `rt_prim` itself, and the codec's `alloc` is a nested run of the machine (`Machine` is a `CodecMem`; `rt_alloc` calls only the machine's own `rt_chunk`, so the nesting is one level and its frames are a fresh stack). In wasm the core calls the module's exported `rt_alloc` through its table slot, as the codec already does between calls. Sound because the allocator's whole state is the run block and the region, which the nested call updates in place, and nothing above it holds a copy. *Passed over*: a Rust twin of the prelude's allocator (no nested call, but a second definition of the size classes, free lists and live count, which only the live-block counter would catch drifting, and late). Right if a nested call proves unsound on some backend (a C backend with no re-entrant entry, say).
- **A bridged call is a status import**, not a plain import followed by a `TrapIf`: the bridge already wrote the trap's kind, which a `TrapIf` would have to name statically. *Passed over*: a new statement that returns 2 without writing a record (one more statement every backend must know, for one caller).
- **The bridge runs bench-ir's primitive dispatch**, moved out of the IR interpreter into `interp::call_prim` over any `CoreHost`. *Passed over*: a copy of the IR interpreter's pre-dispatch (`show`, `format`, `String.chars`, `charsOf`, ...) in bench-lir, a twin the type checker cannot hold to the first.
- **The map index threshold is 8 entries and its probing is linear, with each slot's hash stored** (leaf `0ToOZQ`). A map scans while it has at most 8 entries and builds its index on the next lookup past that; slots are `[hash][position + 1]`, so a probe compares keys only where the 32-bit hashes agree. Measured on the PEG port's memo (a map of `MemoKey` records holding a string, thousands of entries) with the interp-speed runner built once per threshold: `node scripts/interp-speed/time.mjs --only peg --samples 5 --skip-interp --depth 100 --wasm <runner built at threshold T>` (`--depth 100` because the port's widest frame is 742 locals and the engine's 800,000-byte compiled stack fits 100 of them, not the default 372), twice per threshold, load averages 16.5 to 5.4 (`uptime`, 2026-12-06; ratios within one run): never indexing (T = 1,000,000) 5.6 to 6.1 ms a statement; T = 0, 4, 8, 16 and 32 all 3.8 to 4.8 ms, within the spread of each other (runs 1 and 2: 4.75, 4.73, 4.77, 4.66, 4.41 and 4.02, 3.99, 3.91, 3.83, 3.97). So the index is worth about 25% on this workload and the threshold within 0 to 32 is not measurable here; 8 is kept (a scan of 8 entries is a few compares, and a map of 9 pays one build). *Passed over*: quadratic or double-hash probing (the table is kept at most half full, where linear probing's chains are short and its loads are adjacent); a separate hash column in the entries (the stored hash in the index covers the same use without changing the entry layout the codec and `for` read). **Right to revisit** when the speed leaf finds lookups, not the bridge or the allocator, in a profile: the compiled PEG row is 200 to 330 times warm JavaScript (a statement 4 ms against 17 us), so something else dominates and the map's cost is the smaller part.
- **A map's index is a raw block**, allocated and freed with `rt_alloc_raw`/`rt_free_raw` (in `Runtime`), so an index costs no live block that `live_blocks` would count; the leak test (`dropped_maps_free_their_index_blocks`) holds the region's size, not the live count, for it. *Passed over*: a counted block (a lookup in a constant map would leave one live for the run).

  > Corrected 2026-12-06 (rev56e): this entry first said a lookup in an immortal constant map may build an index. That was wrong: the constants image is the module's and shared by every call of a cached wasm module while the region is freed between calls, so the next call probed through a pointer into freed memory (a throw, then a hang). `map_find` now scans an immortal map (count 0) at any size; an index for constants would have to be built into the image at lowering (not done). Test: `a_run_never_writes_the_constants_image` in `tests/review56e_probes.rs`.
- **The key hash is murmur3's 32-bit mix, not a 64-bit hash** (leaf `fdnNAQ`). It uses only 32-bit integer operations, which are the same in wasm, C and the interpreter, has no seed or table, and is fast for the keys that matter (a record of a string and an integer, a short string, a number). *Passed over*: wyhash or xxhash (faster on long inputs, but 64-bit multiplies and more code per key type); a per-run seed (a map's order is its insertion order, so a seed changes nothing observable, and costs a run block field). Right to revisit if a profile shows long string keys.
- **Comparison walks do not remember the pairs they compared.** bench-rt's `eq` skips a pair of nodes it has seen after 64 comparisons, so a doubling DAG (a value that shares a child twice at every level) compares in time linear in its distinct nodes; the LIR's loop compares every path, except that identical pointers are skipped (see Equality): a doubling DAG compared with itself is fast, two separate doubling DAGs are not (`red_probe_two_distinct_doubling_dags_compare_without_visiting_every_path`, ignored). Nothing counts comparison work, so such a value costs wall time and no budget. *Passed over*: a visited set in the region (a hash table of pointer pairs per comparison). Right if a program builds and compares a doubling DAG.
- **The run block also holds the allocator's state** (bump, free lists, pending stack, live and copies counters). *Passed over*: a separate region header with a second imported address.

## Tests

`cargo test -p bench-lir` (under a second; the crate builds at `opt-level = 3` in dev, beside bench-ir).

| File | Holds |
|---|---|
| `tests/interp.rs` | a hand-built program per operation and control kind with its expected values; calls, imports, failure; ticks, depth, cells, hold and settle against bench-rt's counting; a trap's kind, file, span, function and counts; internal errors on bad programs |
| `tests/heap.rs` | loads, stores, copy and fill; the allocator's reuse; dup, drop, unique and growth with the live-block counter at zero after each run; a 100,000-deep boxed chain dropped on a 256 KiB thread; the prelude on garbage arguments never panics |
| `tests/lower_*.rs` | the lowering against bench-eval (above) |
| `tests/lower_list_changes.rs` | `removeFirst`, `removeLast`, `truncate`, `swapAt` of plain and counted items, in map entries, with bad indexes and empty lists, and a `match` on a string, against bench-eval |
| `tests/lir_packages.rs` | bench-ir's `parity_packages` scripts (the four stage 2 legs, their describe and cut-budget runs) with every hook also on the LIR engine against bench-eval: 696 hook runs, none refused |
| `tests/lower_maps.rs` | every map, set and `Bytes` form against bench-eval at every cut budget: literals, reads, stores, defaults, removals, order, copy-on-write, `inout`, keys past the index threshold, float and record keys under SameValueZero, `==` in any order, constants, boxes as values; the codec both ways in insertion order; the copies counter (0 for 100,000 inserts, 1 for a shared map); the index freed with its map (the region's size does not grow with the passes) |
| `tests/lower_equal.rs` | `==` on every heap type, every pair of generated edge values (`nan`, `-0`, empty, nested), string order, SameValueZero `contains`/`indexOf`/`lastIndexOf` with no primitive bridged, two 100,000-deep values on a 256 KiB thread |
| `tests/lower_hash.rs` | the key hash and the compare through `probe_key_hash`/`probe_eq`: equal keys hash alike (every `nan` bit pattern, `-0`, nested, a typed name's `int` and `float`), different ones do not, a 100,000-deep value hashes on a 256 KiB thread; the compare against bench-rt's `val_eq` and `same_value_zero` over a typed name, lists and optional records |
| `tests/lower_boxed.rs` | recursive unions and records: make, match, field read, place writes through boxes, constants, trees in lists, every cut budget; the copies counter on a shared and an unshared chain; a 100,000-deep value built, read out, passed in and dropped on a 256 KiB thread |
| `tests/lower_bridge.rs` | bridged primitives (string ones, `show` and `format`, in loops and called functions) against bench-eval at every cut budget with zero live blocks; a cells trap inside `split` and `repeat`; the import and the table in the printed program; the call counter; a trapped call leaves the engine usable |
| `tests/run_block.rs` | the run block's Rust operations against bench-rt's `Meter`: charge, a charge inside an open hold, settle, reserve and fits, the trap record, memory out of reach |
| `tests/lower_params.rs` | live params on the LIR engine before and after `set_param` (bench-ir's `tests/live_params_common/`, included by path), the three engines agreeing after a set, a refused set, the table's ids, `==` on a Param refused |
| `tests/layout.rs` | every type kind of the layout table: sizes, alignment, offsets, the union pool, boxing, the heap table, bad and deep types |
| `tests/verify_rules.rs` | for each rule, a passing program and one change that breaks it; the prelude verifies clean; the rule table against this README |
| `tests/print.rs` | `tests/golden/every_node.txt` (every node kind) and `tests/golden/prelude.txt`; `BLESS_GOLDEN=1` rewrites them, then read the new text by hand |

## Traps

- **A fuzz or garbage-argument test runs for minutes** → a function given a huge count builds that much; give the machine `with_memory_limit` and fuzz the prelude, not a builder of user values. (confirmed 2026-12-05)
- **A write to the constants image passes every bench-lir test but breaks a cached wasm module's next call** → the LIR interpreter re-places the image per run; test repeat calls through the real wasm (review56e.test.mjs) and assert a run leaves the image unchanged. (confirmed 2026-12-06)
- **`r - q` in an allocator test is off by 1 KiB** → the first drop allocates the pending stack (64 entries, the 1 KiB class) from the same bump pointer; count it in. (confirmed 2026-12-05)

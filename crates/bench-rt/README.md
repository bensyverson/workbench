# bench-rt: the run-time under every Bench interpreter

The values, traps, budgets, core primitives and value encodings that [bench-eval](../bench-eval/README.md) (the tree walker) and the IR interpreter ([bench-ir](../bench-ir/README.md), heap frames, no host recursion) share. Two independent copies of `split` would test `split` twice; one copy means a difference between the engines is a lowering bug, not a hunt for whose `split` is wrong ([the IR design](../../project/2026-12-04-bench-ir-design.md), "The two interpreters, and parity"). It holds no interpreter: no tree walking, no control flow beyond what a primitive needs. Math comes from `bench-math`. No I/O, no crate beyond the workspace's, builds for `wasm32-unknown-unknown`.

```rust
use bench_rt::{Budget, Meter, TrapKind};

let mut meter = Meter::new(Budget { steps: 2, depth: 4, cells: 100 });
assert!(meter.tick().is_ok() && meter.tick().is_ok());
assert_eq!(meter.tick(), Err(TrapKind::Steps));
```

## API

| Item | Does |
|---|---|
| `Val`, `Rec`, `FuncVal`, `Key`; `val_eq`, `same_value_zero`, `val_cmp` | the run-time value: an `Rc` per heap value, changed by `Rc::make_mut`; `==` is IEEE, keys and `contains` are SameValueZero (`value.rs`) |
| `Val::Param(ParamId, Rc<Rec>)`, `ParamId` | a reference to a top-level param (`[param.id]`, below): the id is the param's `let`'s place in `const_order`, the record a plain `Param` record copying its value when the reference was made |
| `TrapKind`, `Trap { kind, file, span, function }`, `TrapKind::code()` | the names of `[decide.trap-names]`: `index`, `overflow`, `division-by-zero`, `conversion`, `capacity`, `negative-exponent`, `steps`, `depth`, `cells`, `name-type` (`[decide.value-write]`, MODULES.md Q1) and `unset` (`[decide.partial-builder]`: a required builder field read before its step was called; not yet in LANGUAGE.md's `[decide.trap-names]`). An engine makes a trap with `Trap::new` and names the function once, where it leaves the run (`Trap::name_function`) |
| `Budget`, `Meter`, `Counts` | the limits and the counters that enforce them by `[decide.budgets]`: `tick` (a loop pass or a call), `enter`/`leave` (depth), `charge`/`guard` (cells); `Counts` is steps, **peak** depth and cells |
| `Engine::execute(entry, args, budget) -> Execution` | what an interpreter offers: the outcome or error (`Execution::result`) and the counts, also for a run that trapped. A call owns its stack |
| `Engine::set_param(id, value) -> bool` | a top-level param's live value for every later call: `.value` of the param, and of every reference to it, reads `value` (a plain `Param` record of the param's declaration); `false`, nothing changed, for another kind (`Rec::accepts_param`: the same declaration, each field the form it had, an integer within `i32`, which is all a compiled engine stores) or an id that is no param. All four engines (bench-eval, the IR interpreter, the LIR engine, the compiled engine) implement it |
| `Budget::stack_bytes`, `default_stack_bytes`, `NATIVE_STACK_CAP`, `WASM_STACK_BYTES` | the stack a call needs for its depth budget; a native engine runs the call on a thread of `default_stack_bytes` (the budget's, up to the cap), a wasm build on its link-time stack |
| `Outcome`, `RunError`, `Internal`, `Flow`, `R` | a value or a failure; why a run gave neither (a trap, an internal error, a bad call); the interpreters' control flow |
| `HostCalls` | functions a host adds to the core file (`handles(name)`, `call(&self, name, args)`: shared, so an engine holds it as `Rc<dyn HostCalls>` and stays covariant); `CoreHost::host_call` asks it first, and an engine with no host says none. Only the tree walker takes one |
| `CoreHost`, `CoreCx` | what the primitives ask of an engine (`charge`, `guard`, `trap_at`, `call_value`, type kinds); `core_call` (by `DeclRef`), `core_call_named` (by name and first parameter type, for an engine with no `DeclRef`, as the IR interpreter), `core_by_value` and `property` are its provided methods: every string, list, map, set, math and parsing primitive with its traps and cell charge |
| `num`, `fmt` | integer and float arithmetic per type with its trap kinds; `String(x)`, `toFixed` and the rest as JavaScript prints them, with Bench's words |
| `binary::{encode, decode, decode_within, state_hash, schema}` | the canonical binary form (below); `decode` takes a cell limit (default `Budget::default().cells`, 10,000,000), `decode_within` another |
| `binary::{encode_with, state_hash_with, ValueReader, ValReader, Shape, Dynamic}` | the same encoder over any holder of a value: `ValueReader` is what the encoder asks of a value at each type kind (below); `ValReader` reads a `Val` and is what `encode` and `state_hash` use |
| `json::{val_to_json, json_to_val}` | the JSON form (below); a field's default is run by a callback the host gives |
| `json::json_to_val_names` | `json_to_val` for a host that holds the built program: a name of a kind a Program declares reads from its text when the host's callback says the Program declared it (`json_to_val` refuses such a name; a data kind's name is checked against its file's names by both) |
| `json::file_json_to_val` | a package data file's JSON (`[file.json]`, `[settle.file-types]`), not the form below: a `[String: T]` map is an object, an unknown record key is refused, a ranged number must be in range; the rest reads as `json_to_val` |

## The two encodings

Both are made from the type table (`bench_check::Checked`), once, here. The format and table are in the module docs (`src/binary.rs`, `src/json.rs`); in short:

- **Binary** (replay logs, checkpoints, storage, state hashes). `"BNV"`, a version byte, a schema of the types the value reaches (so a log reads without its program), then an untagged payload. Canonical: **every NaN is one quiet NaN**, `-0` keeps its sign, an `f32` vector (`vec2f`, `vec3f`, `vec4f`; schema tag 16) is its `N` components as `f32` bits, each canonical like an `f32` and none charged a cell, map entries are in insertion order, a name (`<Name>`, `<Name><T>`; schema tag 17 with the kind's name, always written `<Kind>@<file>`: version 2, 2026-12-06 (A3xl7c); version 1 qualified only a spelling another file shared, so adding a helper with a same-spelled private kind changed the first kind's bytes and hash) is its text, a `<Name>.Value` or a per-entry `<T>` (tag 18) is a byte for its run-time form (integer, float, `String`, `bool`, `Char`) and the value, and a ranged number (tag 19, with the base's id and the bounds' bits) is its base's bytes (added 2026-12-05 by leaf `DlGHRP`: every stage 2 package's state holds names, and none could hash). `state_hash` is the sha256 of the bytes (`wb_base::sha256`); two states that differ only in a NaN's bits hash alike, and two maps with the same entries in another order do not (iteration order is observable). Encoding is iterative and has no depth limit; decoding refuses nesting past 256, anything not canonical (a NaN with other bits; a ranged number outside its range; the text of a name that is not an identifier or is a reserved word), and a value of more cells than its limit (counted as a run charges them: one per list or `Bytes` item, map entry, set member and string code point; none for records, tuples, numbers), so a forged length of zero-width items fails at once instead of looping. The refusal is an `Err` whose text says `more than N cells`, never a panic. A change of the format is a change of `binary::VERSION` (a new schema tag for a new type kind, as `vecf`, is not: it leaves every existing byte alone) and of the goldens in `tests/it/encodings.rs`.
- **JSON** (arguments, results, goldens, snippets). Maps are always `[key, value]` pairs in insertion order; a union case is `{"<case>": {<fields>}}` (`"<case>"` with no fields); `nan`, `inf`, `-inf` are strings; `-0` is `-0`. Reading is strict and its errors carry a path (`$.rays[3].dir[1]: expected f64, got "x"`): unknown fields, duplicate keys and members, a list past its `max`, an integer not whole or out of range, an `f32` out of range are all refused.

**The reader.** The bytes are defined once, in `binary::encode_with`: the type walk, the schema and each kind's layout. What a value is at each step comes from a `binary::ValueReader`, whose `Item` is a handle on one value (a `&Val`, or an address in a compiled program's memory). A reader gives, per kind: `unit`; `optional` (none, or the inner handle); `int` (an `i64`; the encoder writes the type's width); `float` (the encoder canonicalizes a NaN and rounds an `f32`); `bool`, `char`, `string` (also a name's text); `len` and `item` for a list, `Bytes` (items by `int`), set and tuple, and `len` and `entry` for a map, all in insertion order; `vec(n)` and `vecf(n)`; `record` (its field count) and `field`; `enum_member`; `case` (index and field count, then `field`); `dynamic` (a `<Name>.Value`'s form and value); nothing for a ranged number, which is its base. A method answers `None` when the handle is not a value of that shape, and the encoder then says the value is not of its type. A second reader (over region memory, leaf `resident` in bench-lir) must not write bytes of its own: it answers these questions, so a state hashes alike whether it is a `Val` or compiled memory. Decoding is not generic; nothing needs it.

A derived field (`out <port> = <path>`) keeps its slot filled (`Rec::refresh`) when a record is made, after every write and after `with`, so every reader (`show`, equality, hashing, both encodings) sees it. Both decoders refresh, so a forged or stale snapshot cannot keep a wrong derived value; the binary bytes of a derived slot are still written and read, so the format does not change.

## Decisions the spec left open

- **A trap's `function` is the last declaration that starts at or before its span** (a function or constant; empty inside a type declaration, as a field default). Found once, where the trap leaves the run, so no hot path looks it up.
- **`Counts::depth` is the peak depth**, because depth is back to 0 when a call ends.
- **A native call's stack is capped at `NATIVE_STACK_CAP` (256 MiB)**, so a depth budget of a billion reserves no more than that and ends in a `depth` trap when the stack is spent. Pages are reserved, not touched.
- **A Param held anywhere is a `Val::Param` reference** (leaf `BBesb8`, replacing `na0iYd`'s id kept in `Rec::index`): a variant, so every consumer that matches `Val` has to decide what a reference is to it, where an id in a record field was dropped silently by any code that rebuilt the record. A reference carries a copy of the param's record, and everything that does not resolve params sees the copy: `==` and hashing treat a reference as the record it copied (a reference equals a plain record of the same value; `HashFrame` hashes both as tag 3), `show` prints the copy, `show_ids` prints `{param#<n>}` (what wb-run compares constants by, so a moved slider leaves a constant that holds the param equal), the JSON and binary forms write the copy (so a state's JSON and hash show the value from when the reference was made, and decoding gives a plain record). Only `.value`, in an engine, reads the live param. *Passed over*: a reference with no copy (`Val::Param(ParamId)`), which every printer, encoder and hash would have to resolve through the engine's table, and an `Option<ParamId>` field on `Rec` (about forty struct literals, and silent wherever a consumer ignores it).
- **Hashing hashes a node from its parts**, so a shared node is hashed once; hash values changed from before (they are process-local and were never stored).
- **A decode refuses a NaN that is not the canonical one** rather than read it, so the bytes of a value are the only bytes that decode to it.
- **The binary header carries the schema; `decode` takes the type from the caller's program and refuses a log whose header differs.** Reading a log with no program (printing it from the schema alone) is not built.

## Tests

Integration tests are one binary, `tests/it/main.rs` (`cargo test -p bench-rt --test it [<file name>]`; the file name filters by module). **To add a test file:** put it in `tests/it/`, add `mod <name>;` to `tests/it/main.rs`, and reach a helper folder (`tests/common/`, declared there with `#[path = "../common/mod.rs"]`) as `use crate::common;`, never `mod common;`. A file left loose in `tests/` still builds, as its own binary, but costs a link and runs serially: keep one there only if it needs its own process (a `#[global_allocator]` or process-wide state) and say why in its header. A test over about 2 s goes behind `#[ignore = "prerelease"]`.

`cargo test -p bench-rt`.

| File | Holds |
|---|---|
| `tests/it/names.rs` | names, `<Name>.Value`s, per-entry values and ranged numbers in both encodings: decode's refusals of an out-of-range number and a non-name, two same-spelled kinds' schemas, hand-derived goldens for a name and a range, a round trip, and reading a Program-declared name from JSON only with the host's check |
| `tests/it/reader.rs` | the encoder through `ValueReader`: `ValReader` gives `encode`'s bytes and `state_hash`'s hash, a counting reader sees every read, a refusing reader makes the encoder refuse |
| `tests/it/encodings.rs` | round trips of both encodings over 300 generated values of each of ten types (a recursive union, a recursive map, event records, every scalar, `nan` payloads, `-0`); binary goldens and a pinned state hash (checked against Python's `hashlib`, not this crate); the refusals; a digest of the bytes of 3000 generated values, taken before the encoder read through a trait; a million-deep value on a 256 KiB stack; the JSON error paths and strictness |
| `tests/it/values.rs` | `==`, SameValueZero and hashing over doubling DAGs: linear time, and a `nan` inside makes a value unequal to itself even through one shared pointer |
| `tests/it/param_values.rs` | `Val::Param`: `Val` stays 16 bytes; equality, hashing, `show`, JSON and the state hash see the copy; `show_ids` names the param |
| `tests/common/mod.rs` | the type-directed value generator (also names, typed-name values, ranged numbers and `vecNf`; bench-lir's session tests and the check cdylib include it by path) |

The primitives are tested through the interpreter that calls them (`bench-eval`'s `tests/`), against the rule ids in LANGUAGE.md.

## Traps

- **A new primitive needs the engine's meter** → add what it needs to `CoreHost` (not a field of one engine) so the IR interpreter gets it too; the extension traits `StrOps`, `ListOps`, `MathOps` hold the bodies. (confirmed 2026-12-04)
- **`==` of a value with a `nan` in it was true for the same `Rc`** → never shortcut `Rc::ptr_eq` under IEEE; only SameValueZero is reflexive. `tests/it/values.rs` catches it. (confirmed 2026-12-04)
- **A binary golden changed** → the format changed: bump `binary::VERSION`, then re-derive the hex by hand from the layout in `src/binary.rs`, never by pasting what the encoder printed. (confirmed 2026-12-04)

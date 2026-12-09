# wb-base: the Rust core's shared base

Spans and the UTF-16 offset map, the diagnostic shape and its code registry, an insertion-ordered map, canonical JSON, sha256 and a seeded RNG. Every other crate in the workspace builds on it ([the migration plan](../../project/2026-12-04-rust-core-migration-plan.md), "Architecture"). No dependencies, no I/O, no workbench vocabulary; it builds for `wasm32-unknown-unknown`.

```rust
use wb_base::{canonical, parse, sha256_sri, OffsetMap, Registry, Span, Code, Severity};

let v = parse(r#"{"b":1,"a":[NaN,-0]}"#)?;
assert_eq!(canonical(&v), r#"{"a":[NaN,-0],"b":1}"#);       // the retired JS build module's canonical form
let key = sha256_sri(canonical(&v).as_bytes());              // "sha256-<base64>", as the retired JS build module's sha256

let map = OffsetMap::new("aé\nvar x");
assert_eq!(map.range16(Span::new(3, 6)), Some([2, 5]));      // bytes in, UTF-16 out
```

## API

| Item | Does |
|---|---|
| `Span { start, end }` | half-open range of UTF-8 byte offsets: `new`, `len`, `is_empty`, `contains`, `join` |
| `OffsetMap::new(text)` | byte to UTF-16 map and line table, one entry per non-ASCII character and per line: `utf16(byte)`, `byte(utf16)`, `position(byte)` (line from 1, column in UTF-16 units from 0), `loc(span)`, `range16(span)`; each is `None` for an offset off a character boundary or past the end |
| `Diagnostic { code, severity, message, tip, range, edits }` | one finding, the JS kit's shape (the retired JS parse module `ast.d.ts`; the retired bench `tree.d.ts` had the same) with the same field meanings; `range` is in bytes inside the core |
| `Diagnostic::to_json(&OffsetMap)` | the JS shape as a `Value`: `code, severity, message, tip, loc, range` and `edits` when there are some, with UTF-16 `range`s and `loc` computed from the text; `None` if a range does not fit it |
| `Edit { range, text }`, `Severity` | a machine-applicable replacement; `Error` or `Warning` (`"error"`, `"warning"`) |
| `Code { code, severity, title }` | a crate declares its codes as a `const` slice |
| `Registry` | `add`, `add_all`, `get`, `iter` (registration order), `diagnostic(code, message, tip, range)` which takes the severity the registry holds |
| `OrderedMap<K, V>` | iterates in insertion order; `insert` (an existing key keeps its place), `get`, `get_mut`, `remove` (keeps order), `get_index`, `iter`, `keys`, `values`; `FromIterator`; `PartialEq` compares entries in order |
| `Value`, `parse(text)`, `canonical(&value)`, `number_text(f64)` | JSON with ordered objects; the reader and the canonical writer below |
| `sha256(bytes)`, `Sha256`, `sha256_hex`, `sha256_sri` | FIPS 180-4; one shot or incremental; hex, or `sha256-<base64>` as the retired JS build module and the retired JS package module write keys |
| `Literal::{F64, Int, Bool, Str, Member, Vec, Points}` | the value a write-back writes, one type for the player that decides a write (wb-ui) and the write-back that edits the text (bench-eval); an `f64` place takes `F64`, an `int` place `Int`, and every other kind a Control with `to:` plays has its own (a `String` or a name `Str`, an enum `Member`, a `vec2`/`vec3` or color `Vec`, a `[vec2 max n]` `Points`). Not `Copy` |
| `base64::{encode, decode}` | RFC 4648 base64, padded; `decode` reads as `atob` does (ASCII whitespace skipped, padding may be left off; `None` otherwise) |
| `Rng::new(seed)` | `next_u32`, `next_f64`, `between`, `int` (both ends inclusive), `chance`, `pick`; `state()`, the state now (Bench's `<rng>.next()` keeps it in the `Rng` value between draws, `[decide.rng]`) |

## Invariants

- **Canonical JSON equals the retired JS build module's `canonical`, byte for byte.** Object keys sort by UTF-16 code unit (JavaScript's default `sort`; UTF-8 byte order differs above U+FFFF). Numbers use ECMAScript's `Number::toString` layout (`1e+21`, `1e-7`, `123456789012345680000`); `NaN`, `Infinity`, `-Infinity` and `-0` are spelled out. Strings escape as `JSON.stringify` does (`\b \t \n \f \r`, other controls as `\u00xx`, nothing else). The reader accepts those four tokens so canonical text reads back and writes the same. Proven by the golden in `tests/golden/canonical.json` ([scripts/parity](../../scripts/parity/README.md)).
- **The reader keeps source order and refuses a duplicate object key**, with an error naming the key at the second one's offset (JSON allows duplicates, but no writer of ours makes one, so a repeat means a hand edit or a forgery). Nesting past `MAX_DEPTH` (256) is an error with the bracket's offset. A `\u` escape that is a lone surrogate is an error, because a Rust `String` cannot hold one; the page decodes UTF-16 once at the edge ([the plan](../../project/2026-12-04-rust-core-migration-plan.md), "The boundary"), where a lone surrogate becomes a diagnostic.
- **No observable behavior depends on `HashMap` order.** `OrderedMap` keeps a hash index only to look keys up and never iterates it. Any new code that needs an order says which.
- **Offsets are UTF-8 bytes inside the core and UTF-16 at the edge.** `Span` is bytes. Only `\n` ends a line (a `\r` is a column), as in the JS lexers.
- **The RNG is mulberry32**, the stream the JS tests already use (the retired JS bench-port checker's random.js, `the retired JS run module's test/*-walk.js`), so a Rust test and a JS test given one seed draw the same numbers, which parity goldens rely on (`tests/golden/rng.json`). It has a 32-bit state: fine for fuzz and test inputs, not for anything that must not repeat or resist guessing. `int(lo, hi)` is `lo + floor(next * (hi - lo + 1))`, the JS formula, so it carries the same slight bias for ranges that do not divide 2^32.
- **sha256 is tested against published vectors:** FIPS 180-2 / NIST's "abc", the 448-bit and 896-bit messages and one million `a`, plus the empty string; and against `node:crypto` for lengths on the 55/56/64-byte padding edges.
- **Zero crates, dev-dependencies included.**

## Codes

wb-base defines no diagnostic codes; it holds the registry other crates fill. A code is one or more capital letters then three or more digits (`E001`, `P012`); `Registry::add` refuses a duplicate or a malformed one. Each crate lists its own codes in its README and registers them in one `const` slice.

## Tests

Integration tests are one binary, `tests/it/main.rs` (`cargo test -p wb-base --test it [<file name>]`; the file name filters by module). **To add a test file:** put it in `tests/it/`, add `mod <name>;` to `tests/it/main.rs`, and reach a helper folder (`tests/common/`, declared there with `#[path = "../common/mod.rs"]`) as `use crate::common;`, never `mod common;`. A file left loose in `tests/` still builds, as its own binary, but costs a link and runs serially: keep one there only if it needs its own process (a `#[global_allocator]` or process-wide state) and say why in its header. A test over about 2 s goes behind `#[ignore = "prerelease"]`.

## Traps

- **A test that builds a `Value::Object` and compares it with `==` fails when only the key order differs** → `OrderedMap` equality is order-sensitive on purpose; compare `canonical(&v)` when order is not the point. (confirmed 2026-12-04)
- **`parse` fails on `{"a":1,"a":2}` with `duplicate key "a"`** → intended; fix the text, or dedupe before writing it. (confirmed 2026-12-04)

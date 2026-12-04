# bench-parse: Bench's lexer and parser in Rust, as one .wasm

A measurement spike (job AOdEtb, 2026-12-04), not kit code. It ports `kit/bench`'s lexer and parser
(`lexer.js`, `parser-*.js`, `codes.js`) to Rust with zero crates, compiles to `wasm32-unknown-unknown` with raw
exports, and checks it against the JS parser. Nothing here is wired into `npm test`.

## Rerun

```
cd spike/rust/bench-parse
cargo build --release --target wasm32-unknown-unknown      # -> target/wasm32-unknown-unknown/release/bench_parse.wasm
cd ../../..
node spike/rust/bench-parse/parity.mjs                     # test-runner noise, then the PARITY lines
node spike/rust/bench-parse/measure.mjs optics             # one JSON line; run it several times
node spike/rust/bench-parse/measure.mjs synth              # also writes target/synth10k.bench
cargo build --release --example native_bench --manifest-path spike/rust/bench-parse/Cargo.toml
spike/rust/bench-parse/target/release/examples/native_bench scripts/bench-lang-trial/legs/round7/optics-sonnet/optics.bench 400
spike/rust/bench-parse/target/release/examples/native_bench spike/rust/bench-parse/target/synth10k.bench 30
gzip -9 -c spike/rust/bench-parse/target/wasm32-unknown-unknown/release/bench_parse.wasm | wc -c
```

Files: `src/` (Rust: `lexer.rs`, `core.rs`, `types.rs`, `expr.rs`, `stmt.rs`, `decl.rs` mirror the JS files;
`tree.rs` is the tree and its JSON writer), `shim.js` (`load(bytes)` / `loadFromDisk()` give
`parseBench(src)` with the JS result shape), `parity.mjs` + `capture-hooks.mjs`, `measure.mjs`,
`examples/native_bench.rs`.

Exports (names are prefixed `bp_` because a bare `free` collides with libc on native builds):
`bp_alloc(units)`, `bp_free(ptr, units)`, `bp_parse(ptr, units) -> ptr` to result JSON,
`bp_result_len()`, `bp_parse_only(ptr, units, iters)` (timing, no JSON). Source goes in as UTF-16 code
units, so every range is a JS string offset by construction.

## Parity

`node spike/rust/bench-parse/parity.mjs` runs both parsers and deep-compares the JSON (tree, ranges, locs,
diagnostic codes, messages, tips, ranges, edits):

| Set | Match |
|---|---|
| Corpus `round3`..`round7` `.bench` (only 10 files exist there) | 10/10 |
| Every other `.bench` under `scripts/bench-lang-trial/legs` | 51/51 |
| Distinct strings the `kit/bench/test/*.test.js` files give `parseBench` or `lex` (captured by a module hook while the tests run in-process) | 365/365 |
| Seeded mutation fuzz of corpus and test sources (4,000 mutants, seed 12345) | 3993/4000 |

The 7 fuzz mismatches share one cause: a lone UTF-16 surrogate in source text (a mutant that splits an
emoji) reaches a diagnostic message. The JS message keeps the lone surrogate; the Rust one holds it as a
`String` and prints U+FFFD. Fixing it means carrying `Vec<u16>` instead of `String` for token text. Same
limits, unfixed and unexercised: a lone surrogate in a string or Char literal's value, hex literals above
2^53 (summed in f64, not correctly rounded), and JS's `RangeError` stack-overflow fallback (the 150-deep
nesting cap fires first in every input tried).

## Measurements

Machine: Apple Silicon Mac, Darwin 27.2, Node 26.13, rustc/cargo 1.100.1. **The machine was loaded the whole
time (load average 16 to 25 on 17 sessions); the figures are noisy and only ratios within a run are reliable.**
Inputs: `scripts/bench-lang-trial/legs/round7/optics-sonnet/optics.bench` (355 lines, 11,832 bytes) and a
synthetic file made by `measure.mjs synth` (the optics file minus `bench 1`/`use` lines, repeated: 10,267
lines, 342,932 bytes). "Cold" is the first call after import in a fresh process (median of 5 processes);
"warm" is the median of 400 calls (30 on the big file), median over 5 processes. Build profile: `opt-level=3`,
`lto`, `codegen-units=1`, `panic=abort`.

| | optics cold | optics warm | 10k-line cold | 10k-line warm |
|---|---|---|---|---|
| JS parser (`parseBench`) | 5.0 ms | 0.50 ms | 41 ms | 20 ms |
| wasm, whole path (copy in, parse, write JSON, decode, `JSON.parse`) | 7.1 ms | 1.8 ms | 82 ms | 62 ms |
| wasm without `JSON.parse` (JSON text only) | 0.9 ms | 0.8 ms | 28 ms | 28 ms |
| wasm parse alone (timed inside the module, no JSON) | n/a | 0.39 ms | n/a | 12.9 ms |
| native Rust, parse alone | 0.51 ms (first call) | 0.30 ms | 11 ms | 10.7 ms |
| native Rust, parse + JSON text | n/a | 0.59 ms | n/a | 20 ms |
| wasm instantiate | 0.6 to 1.8 ms | | | |

| Build | Result |
|---|---|
| `.wasm` raw / gzip -9 (release, as built) | 248,851 B / 95,171 B |
| with `-C strip=symbols` | 229,997 B / 90,631 B |
| with `-C strip=symbols -C opt-level=z` | 168,760 B / 70,791 B (speed not measured) |
| the JS it replaces (`kit/bench/*.js`) | 62 KB / 15.8 KB gzip |
| `cargo build --release --target wasm32-unknown-unknown`, clean | 1.07 s |
| same, after touching one source file | 1.1 s (lto relinks the one crate) |
| debug build, clean / incremental | 0.3 s / 0.15 s |
| Rust source | 2,725 lines (JS: 1,788 including tree.d.ts) |

Reading the numbers:
- The parse itself is faster in wasm than in JS (about 1.5x warm on the big file) but the port is not tuned:
  the first literal version ran 0.44 ms (native) on optics, and replacing one `String` allocation per
  punctuation token with a byte compare halved it to 0.23 ms. `Token` clones, a heap `Rc<str>` per token and
  a `Vec<(&str, V)>` per node are the next obvious costs; a typed AST in an arena would be the real design.
- Crossing the boundary costs more than the parse. The tree reaches JS as JSON: writing it is about as
  expensive as parsing it, and `JSON.parse` of the result is another 1 to 35 ms. End to end, wasm is 3x
  slower than JS on the big file and 3.6x slower on optics, because JS builds its tree natively.
  A consumer that stayed in wasm (checker, emitters) or read the tree through typed accessors would not
  pay this; one that wants JS objects does.
- Cold start is a wash on a small file (JS 5 ms of JIT warm-up; wasm 0.6 to 1.8 ms to instantiate plus first
  call).
- Size is the real tax: 95 KB gzip against 16 KB gzip for the JS, for a parser alone, before the checks,
  IR and emitters.

## What the port took

Builds that failed or changed behavior (5 rounds with an edit; the whole port, about 2,700 lines, was
written in one pass before the first build):
1. Compile error: one unbalanced parenthesis (typo). Nothing else failed the borrow checker or type checker.
2. Parity: a logic slip. JS pushes a statement before checking its ending, so a statement whose ending is
   refused stays in the tree; my `and_then` dropped it (3 test inputs).
3. `cargo build` for native: `#[no_mangle] extern "C" fn free` is a hard error against libc's `free`; the
   exports became `bp_*`.
4. Perf: the punctuation hot spot above.
5. Parity script: Node's `isDeepStrictEqual` overflows the stack on deep trees (a script bug, not Rust).

Where Rust shaped the port, by design rather than by fighting:
- **Borrow checker.** Avoided up front, not defeated: tokens are cloned out of the vector (`Rc<str>` text
  keeps that cheap) so no borrow of `self.tokens` spans a `&mut self` call; nodes are built bottom-up and
  moved into their parents; checks that read a child run before it is moved (`is_arithmetic(&left)`).
  JS `try/finally` (`within`, `nested`) became closures that restore state after `f(self)` on both paths;
  `throw Bail` became `Result<_, Bail>` with `?` everywhere, which touches every function signature.
  The interpolation sub-parser (a second `Parser` object in JS) swaps `tokens`, `i`, `sig`, `arm` and
  `last_end` in and out of the same parser, because the two share one diagnostics list.
- **UTF-16.** The cheapest correct answer was to not use `str` for source at all: the lexer works on
  `&[u16]`, the JS shim copies `charCodeAt` into wasm memory, and offsets match with no conversion
  table. Text is converted to `String` only for token text and values, which is where the lone-surrogate
  gap comes from.
- **Dynamic tree.** The tree is `Node { ty, start, end, props }` with a small value enum, mirroring the JS
  objects so the port stays line-for-line. A typed enum AST (one struct per node in `tree.d.ts`, about 60)
  is the production shape and would add several hundred lines and make every `mk` call more verbose. `loc`
  is computed when writing JSON, not per node as JS does.
- **Numbers.** JS `Number(text)` needed a small port (`js_number`) and JSON number printing needed care
  (`-0` prints `0`; non-finite prints `null`, as `JSON.stringify` does).

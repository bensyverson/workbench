# bench-math: Bench's own math

Bench's math functions in Rust, written so a native build and a wasm build give the same bits, always. The transcendental functions are ports of V8's fdlibm-derived `src/base/ieee754.cc` (version 14.6.202.34); `hypot` follows V8's `src/builtins/math.tq`. No dependencies. Part of [the Rust core migration](../../project/2026-12-04-rust-core-migration-plan.md); the rule it serves is that nothing else in the workspace may call std's `sin`, `exp`, `pow`, `hypot` and the like.

## API

All functions take and return `f64`; the `f32` forms compute in `f64` and round once, in the caller ([decide.math]).

| Group | Functions | How the bits are fixed |
|---|---|---|
| Trig | `sin`, `cos`, `tan`, `asin`, `acos`, `atan`, `atan2(y, x)` | fdlibm port |
| Exp and log | `exp`, `log`, `log2`, `log10` | fdlibm port (`log2` and `log10` are FreeBSD's, as V8 carries them) |
| Power | `pow(x, y)`, `cbrt` | fdlibm port (see "pow") |
| Distance | `hypot(a, b)`, `hypot3(a, b, c)`, `hypot_n(&[f64])` | V8's algorithm: scale by the largest, sum the squares (compensated for 3 or more), square root, scale back |
| Exact by IEEE 754 | `sqrt`, `floor`, `ceil`, `trunc`, `abs` | std's, which is the hardware instruction on native and wasm; IEEE requires the exact result |
| Choice by rule | `sign`, `min`, `max` | JavaScript's rules: `sign` keeps a zero's sign and NaN; `min`/`max` give NaN if either is NaN, and `-0` is below `+0` |
| Rounding | `round_half_up`, `round_half_away`, `round_half_even` | [num.round]; `round_half_up` is exactly `Math.round` |
| Constant | `PI` | `Math.PI` |

`sqrt`, `floor`, `ceil`, `trunc` and `abs` use std because their result is fixed by IEEE 754; no other std float math is called. V8 and the spec agree on every function: `round_half_up` is `Math.round` (halves toward +infinity, `-0.3` gives `-0`), the same as `[num.round]`; the other two rounding names have no `Math` equivalent and are tested against the spec's stated rule.

## One algorithm, no contraction

Every multiply and add rounds on its own: no fused multiply-add anywhere, no `mul_add`. Rust never fuses on its own, and wasm has no fused instruction in its baseline, so the same code gives the same bits on native and wasm. This is canonical fdlibm, the arithmetic V8 gives on x86-64.

V8 on arm64 is not this: clang contracts `a*b + c` into a fused multiply-add inside one expression there, so Apple-silicon V8's `Math.sin`, `exp`, `log`, `asin` and the rest differ from the canonical bits in the last bit on about 0.1% of arguments. The goldens therefore come from an exact oracle, not from V8 (below).

## pow

Bench's `pow` is fdlibm's: V8's `base::ieee754::legacy::pow`, which `Math.pow` runs under `node --no-use-std-math-pow`. V8's default `Math.pow` calls the platform's `std::pow` instead, which differs between macOS, glibc and musl; a stock browser's `**` and `Math.pow` may therefore differ from Bench's `pow` by 1 ulp (131 of 2,858 golden cases on macOS). A JS backend that must match bit for bit needs its own fdlibm pow, not `**`.

JavaScript's `pow` rules hold: `pow(x, NaN)` is NaN, `pow(1, inf)` and `pow(-1, inf)` are NaN (IEEE says 1), `pow(x, 0)` is 1 even for NaN.

## Invariants

- No dependency, dev-dependencies included. Not `no_std` (std supplies `sqrt`, `floor`, `ceil`, `trunc`, which core has not stabilized).
- A NaN's payload is unspecified; results are compared with every NaN equal to every NaN.
- Domain errors return NaN (`asin(2)`, `log(-1)`, `pow(-8, 1/3)`); `log(0)` is `-inf`.
- Each fdlibm function keeps its source structure and constants so a diff against V8 reads straight; do not simplify an expression (reordering changes bits). `madd`, `msub`, `nmsub` and `horner` in `src/words.rs` are unfused `a*b+c`, `a*b-c`, `c-a*b` and Horner's form, there to keep each site readable.

## Tests, goldens and the wasm check

- `cargo test -p bench-math` runs `tests/golden.rs` (about 0.01 s): 24 functions, 55,699 cases from `tests/golden/<fn>.txt` (hex u64 words: the arguments, then the result), exact to the bit, plus hand tests for the three roundings and `hypot_n`. The sample is about 2,000 seeded random cases per function plus special values (signed zeros, infinities, NaN, subnormals, huge and tiny, multiples of pi/2 and their neighbors, integer and half-integer exponents, negative bases).
- The goldens come from [`scripts/parity/math-oracle/`](../../scripts/parity/math-oracle/README.md): V8's own `ieee754.cc`, unchanged, built with `clang++ -ffp-contract=off`. Rebuild recipe: [scripts/parity/README.md](../../scripts/parity/README.md), "bench-math".
- **wasm:** `cargo build -p bench-math --example wasm_eval --target wasm32-unknown-unknown --profile wasm-dev`, then `node scripts/parity/math-goldens.mjs --wasm target/wasm32-unknown-unknown/wasm-dev/examples/wasm_eval.wasm` replays every golden through the module and compares bits (0 mismatches on 55,699 cases). `examples/wasm_eval.rs` picks the function by an id that must match the order of `evalFn` in the script.
- **V8 as a cross-check, not a gate:** `node scripts/parity/math-goldens.mjs --v8-check` evaluates this node's `Math` over the goldens and prints the exact fraction (99.87% on Apple silicon, node 26.13.1; the rest within 1 ulp).

## Traps

- **The V8 cross-check shows 99.x% exact, not 100** → expected on arm64, where V8 fuses multiply-adds; only a result more than 1 ulp off is a failure. (confirmed 2026-12-04)
- **A shortened or reordered fdlibm expression gives different bits** → port the expression exactly; `a*b+c` and `c+a*b` agree, but regrouping or hoisting does not. (confirmed 2026-12-04)
- **A literal `2 ** -0.5` in JS gives `...476`, Bench's `pow` gives `...475`** → V8's default pow is `std::pow`; compare with `node --no-use-std-math-pow`. (confirmed 2026-12-04)

## Licenses

The ports carry V8's BSD 3-clause license and fdlibm's Sun notice; both are in [`LICENSE-V8`](LICENSE-V8) and each source file's header keeps the notice.

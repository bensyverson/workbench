# roots: the real roots of a quadratic, cubic or quartic, in Bench

`use roots { solveQuadratic, solveCubic, solveQuartic }`. Coefficients in, highest degree first; the real roots out, as a sorted list. Written entirely in Bench, with no host calls.

```
use roots { solveCubic }

fn <name>(<a>: f64, <b>: f64, <c>: f64, <d>: f64) -> f64? {
  for <x> in solveCubic(<a>, <b>, <c>, <d>) {
    if <x> > 0.0 {
      return <x>                 // ascending, so this is the smallest positive root
    }
  }
  return none
}
```

`roots` is built into the checker, as `png` is (`crates/bench-check/src/builtin.rs`): `use roots` needs no `packages/` folder, in `wb`, in the page and in an artifact. `wb help package roots` prints the signatures. After editing a file here, `wb package hash bench/packages/roots` refills the manifest; the checker holds the new text at its next build.

## API

| Name | Solves |
|---|---|
| `solveQuadratic(a, b, c) -> [f64 max 2]` | `a x^2 + b x + c = 0` |
| `solveCubic(a, b, c, d) -> [f64 max 3]` | `a x^3 + b x^2 + c x + d = 0` |
| `solveQuartic(a, b, c, d, e) -> [f64 max 4]` | `a x^4 + b x^3 + c x^2 + d x + e = 0` |

A leading coefficient of exactly `0.0` lowers the degree. With every coefficient `0.0` the list is empty, as it is when there is no real root. Complex roots are never returned.

## Guaranteed

- Sorted ascending.
- A multiple root is listed once (one exception is under Limits).
- Never a non-root: each value is checked against your polynomial (its residual within 1e-11 of the sum of its terms' sizes), and one that fails is left out.
- Always finite: never `inf` or `nan`. A root too large for an `f64` is left out.

Coefficients may be any finite `f64`.

## Limits

- **Roots very close together are one root.** Two roots are told apart when the polynomial between them rises above about 1e-14 of the sum of its terms' sizes. For two roots of size 1 that is a gap of about 1e-7. A cluster far from 0 compared with its width, or three or four roots together, needs a wider gap, and a triple or quadruple root is less accurate than a simple one.
- **Very small roots.** In the cubic and quartic, every root at least about 1e-60 times the largest is found. A far smaller one can be missing, because a coefficient underflows in the scaled polynomial; it is never replaced by a wrong value. If your coefficients span more than about 60 orders of magnitude, rescale them first.
- **Coefficients near the ends of the `f64` range.** At sizes near 1e-300 or 1e300 the quadratic can miss a root too, and a root that underflows to 0 can appear twice beside a true 0. Both are known faults.
- **Steps.** A quartic with four roots of ordinary size costs about 2,800 steps; the most seen in review was about 17,700. A call has a budget of 10,000,000 steps by default, so solve at most about 500 hard quartics in one call. Measured with `wb bench run <file> <function> '<args>' --stats`, 2026-12-21.
- **CPU only.** A `gpu` function cannot call these: they use `f64`, lists and loops that a shader cannot take, and `wb check` refuses them.

## Method

The roots of a polynomial lie between the roots of its derivative. The quadratic's closed form, in its stable shape, gives the cubic's critical points and the cubic's roots give the quartic's. Each stretch between critical points holds at most one root, found by bisection where the sign changes. `roots.bench` has the details at its head.

## Files

`roots.bench` is the whole package. Only what `export` marks is the package's API.

## Verify

[`scripts/roots-stress/`](../../../scripts/roots-stress/README.md) checks the package against an exact reference (no missing root, no extra one, no non-root). Run it after any change to the solving:

```sh
cargo build -p wb-cli
scripts/roots-stress/stress.py
```

The package's own cases are in `crates/bench-eval/tests/it/roots.rs`.

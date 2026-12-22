# scripts/numeric-stress: `space`, `march` and `chance` against independent references

Reruns the numeric claims of `bench/packages/space`, `march` and `chance` against references that share no formula with them.

```sh
cargo build -p wb-cli                       # the packages are built into `wb`: rebuild after editing one
scripts/numeric-stress/stress.py            # everything, tree engine, seed 1; about 80 s on a debug `wb` (M5 Pro)
scripts/numeric-stress/stress.py --only mat,rot --n 3000 --seed 7
scripts/numeric-stress/stress.py --package space=<folder>    # test a copy of a package instead
```

Flags: `--only` (`mat`, `rot`, `basis`, `long`, `march`, `samplers`, `hash`, `below`, `parity`), `--n` (cases per class, default 300), `--engine` (any `wb bench run --engine`), `--seed`, `--wb` (default `target/debug/wb`), `--examples` (failures printed per check), `--package <name>=<folder>` (repeatable). Python 3, standard library only. The exit status is 1 when any check fails.

## What it checks

| Part | Reference |
|---|---|
| `mat` | products, determinants and inverses in exact rationals; no inverse for an exactly singular matrix, some inverse for a well-conditioned one, error within 8 condition numbers of rounding, never above 0.7 |
| `rot` | the matrix exponential of the axis and angle: `aboutAxis`, `toMat3`, `turn`, compose order, placements, `advance*`, `rate*`, `slerp`, in both widths |
| `basis` | unit, at right angles, right-handed, forward and roll of `lookAt` and `basisAlong`, near and at the pole of `up` |
| `long` | a million composed turns against the closed-form angle |
| `march` | order of convergence on a Kepler orbit, the logistic equation, a list state, damped Verlet and a tumbling body; energy over long runs |
| `samplers` | each sampler over a jittered grid of uniforms against the analytic distribution, on tilted axes and normals too; finite at the extremes of the uniforms |
| `hash` | uniformity, bits, and pairs of streams, keys, lags and key steps (2D chi-square, correlation, difference and sum mod 1), a table of many streams and keys |
| `below` | `intBelow`, `intBelowf` range and value, the trap |
| `parity` | the same output bytes on the tree, ir, lir, wasm and c engines |

The batch drivers are `space.bench`, `march.bench` and `chance.bench`. It does not run a GPU: a GPU's own rounding of `log`, `sqrt`, `sin` and `cos` is not covered here.

## Testing a copy

A project package under a built-in's name with other text is refused (A078). So `--package space=<folder>` copies the folder into a temporary `packages/spacecopy/`, renames the manifest (and `space.bench`, if it is a module), refills the hashes with `wb package hash`, and rewrites the drivers' `use space` and `space.` to `spacecopy`. To see the tool fail, copy a package, break one line, and point `--package` at it.

## Traps

- **A key step `k` repeats keys after `2^32 / gcd(k, 2^32)` of them**, which reads as a non-uniform hash → keep the count below that, as `test_hash` does. (confirmed 2026-12-21)
- **Results do not change after editing a package** → `wb` holds the text compiled in; rebuild, or use `--package`. (confirmed 2026-12-21)

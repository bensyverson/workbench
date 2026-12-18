# scripts/roots-stress: the `roots` package against an exact reference

Reruns the claim "no returned value is a non-root and no root is missing" for `solveQuadratic`, `solveCubic` and `solveQuartic` (`bench/packages/roots`).

```sh
cargo build -p wb-cli                     # the package is built into `wb`: rebuild after editing it
scripts/roots-stress/stress.py            # 1500 cases per degree and class, tree engine, seed 1
scripts/roots-stress/stress.py --n 300 --engine wasm --class double,hugetiny --degree 3,4
```

Flags: `--n` cases per class and degree, `--engine` (any `wb bench run --engine`), `--seed`, `--wb` (the binary, default `target/debug/wb`), `--class`, `--degree`, `--examples` (failing cases printed per class). Python 3 with the standard library only (no numpy).

## How it checks

A case is a polynomial built from known roots in exact rational arithmetic (`fractions.Fraction`) and rounded to `f64` coefficients. The reference counts and locates its distinct real roots exactly with a Sturm sequence. `batch.bench` runs the package over every case in one `wb bench run` call. Classes: `plain`, `scales` (roots of different sizes), `clustered`, `hugetiny`, `neardbl1e-4`, `neardbl1e-6`, `double`, `triple`, `quad`, `mixed` (complex pairs), `allcomplex`, `zeroroot`, `symm`, `intmult` (small integer roots, multiplicities), `tiny` (roots about 1e-12), `wide` (root sizes over 1e-25 to 1e25) `bigscale` (coefficients times 10^-250 to 10^250), `extreme` (random coefficients, exponents uniform in +-60) and `ratio` (one root 1e100 to 1e170 times the others; ).

Columns: `missing` (fewer roots than the reference), `spurious` (more), `walled` (the count differs, but a critical point of the polynomial has |P| within 1e-14 of the sum of its terms' sizes there, so f64 cannot tell the roots around it from a double root: the package's stated resolvability wall, not a failure), `dropped` (fewer roots, but every missing root is smaller than 1e-60 of the largest: documented, allowed), `badroot` (a returned value whose residual relative to the sum of its terms' sizes exceeds 1e-9, walled or not), `nonfinite`, `unsorted`. The last column is the worst forward error as a fraction of the largest root. The exit status is 1 when any of `missing`, `spurious`, `badroot`, `nonfinite` or `unsorted` is nonzero.

## Traps

- **The run takes minutes (the exact Sturm reference dominates, not `wb`)** → narrow with `--class` and `--degree`, or lower `--n`; 1500 cases of all classes took about 6 min. (confirmed 2026-12-18)
- **Results change after editing `roots.bench` without a rebuild** → `wb` holds the package text compiled in; `cargo build -p wb-cli` first. (confirmed 2026-12-18)

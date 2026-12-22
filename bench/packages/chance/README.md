# chance: samples from uniform numbers you supply, in Bench

`use chance { normalPair, inDisk, onSphere, cosineDirection, hashUniform, intBelow }`. Every sampler takes uniforms in 0 ..< 1 that YOU supply — a Program passes `rng.next()`, a `gpu` function a hash of the pixel. The package never holds an `Rng`: one function must give the same picture on the CPU and the GPU. Written entirely in Bench, with no host calls.

```
use chance { hashUniform, onSphere }

fn <point>(<key>: int) -> vec3 {
  return onSphere(hashUniform(<key>, 0), hashUniform(<key>, 1))
}
```

`chance` is built into the checker (`crates/bench-check/src/builtin.rs`): `use chance` needs no `packages/` folder. `wb help package chance` prints the signatures. After editing a file here, `wb package hash bench/packages/chance` refills the manifest.

## API

| Name | Gives |
|---|---|
| `normalPair(u1, u2) -> vec2` | two independent standard normals (mean 0, variance 1), Box-Muller |
| `inDisk(u1, u2) -> vec2` | a point uniform over the unit disk |
| `onSphere(u1, u2) -> vec3` | a point uniform over the unit sphere |
| `cosineDirection(normal, u1, u2) -> vec3` | a unit direction in the hemisphere around the unit `normal`, weighted by the cosine of the angle from it |
| `hashUniform(key, stream = 0) -> f64` | a uniform in 0 ..< 1 from an integer pair: the same on every run and every engine |
| `intBelow(u, count) -> int` | a uniform integer in 0 ..< `count` |

Names ending in f (`normalPairf`, `inDiskf`, `onSpheref`, `cosineDirectionf`, `hashUniformf`, `intBelowf`) work in f32 with `vec2f` and `vec3f`, for `gpu` functions.

## Guaranteed

- **Finite at the input extremes.** A uniform of exactly 0 (the normal's logarithm sees 1, not 0) and the largest value below 1 — `0.9999999999999999` in f64, `0.99999994` in f32, NOT the f64 one, which rounds to 1.0 in f32 — give finite results.
- `cosineDirection` is of unit length for every unit normal, straight down (0, 0, -1) included. It does not normalize `normal` for you.
- `hashUniform` mixes the key and the stream separately before they combine, so one stream is not another shifted by a fixed offset. `hashUniformf` is the same value cut to 24 bits, so it stays below 1.
- `intBelow` and `intBelowf` give an int below `count` for every uniform, a large `count` included.

## A count of 0 or less

No int is in `0 ..< count` then. `intBelow` stops the run with an `index` trap. `intBelowf` cannot stop a shader, so it gives 0: test `count` yourself where it can be 0.

## Files

`chance.bench` is the whole package. Only what `export` marks is the package's API.

## Verify

The package's cases are in `crates/bench-eval/tests/it/chance.rs` (input extremes, directions, hash streams, `intBelow`'s range, dice statistics) and `crates/bench-gpu/tests/it/numeric_kit.rs` (the f forms lower to GLSL).

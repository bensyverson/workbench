# space: camera bases, 3 by 3 matrices, quaternions and placements, in Bench

`use space { lookAt, aboutAxis, turn }`. Frames in 3D, written entirely in Bench, with no host calls, in `f64` and in `f32` (names ending in `f`, for `gpu` functions and `vec3f`).

```
use space { Basisf, lookAtf }

fn <name>(<eye>: vec3f, <target>: vec3f, <pt>: vec2f) -> vec3f {
  let b: Basisf = lookAtf(<eye>, <target>, vec3f(0.0, 0.0, 1.0))
  return normalize(b.forward * <focal> + b.right * <pt>.x + b.up * <pt>.y)
}
```

`space` is built into the checker, as `png` is (`crates/bench-check/src/builtin.rs`): `use space` needs no `packages/` folder. `wb help package space` prints the signatures with each function's doc comment, which states its order of operations. After editing a file here, `wb package hash bench/packages/space` refills the manifest; the checker holds the new text at its next build.

## API

Each name below also has an `f` form (`applyf`, `Quatf`, `lookAtf`).

| Records | Functions |
|---|---|
| `Basis { right, up, forward }` | `lookAt(eye, target, up)`, `basisAlong(forward)`, `inBasis(basis, v)` |
| `Mat3 { col0, col1, col2 }` | `identityMat3()`, `diagonal(d)`, `fromRows(r0, r1, r2)`, `apply(m, v)`, `compose(outer, inner)`, `transpose(m)`, `determinant(m)`, `inverse(m) -> Mat3?` |
| `Quat { w, xyz }` | `noTurn()`, `aboutAxis(axis, angle)`, `composeTurns(outer, inner)`, `reversed(q)`, `renormalized(q)`, `slerp(from, to, t)`, `turn(q, v)`, `turnBack(q, v)`, `toMat3(q)`, `advanceWorld(q, omega, dt)`, `advanceLocal(q, omega, dt)`, `rateWorld(q, omega)`, `rateLocal(q, omega)`, `addScaled(q, rate, h)` |
| `Placement { at, rotation }` | `toWorld(p, local)`, `toLocal(p, world)`, `composePlacements(outer, inner)`, `inversePlacement(p)` |

## Conventions

- A matrix holds columns. `fromRows` takes rows.
- Angles are radians, rotations right-handed. Every `compose` takes the outer one first.
- A basis has `right` cross `up` equal to `-forward`.
- `turn`, `toMat3` and placements take a unit quaternion and do not check it. `composeTurns`, `addScaled` and the rates do not renormalize; `composePlacements` does.

## Where a formula would have a hole

| Input | Answer |
|---|---|
| `basisAlong` of a zero vector | as for (0, 0, -1): right x, up y |
| `lookAt` with the eye at the target | looks toward (0, 0, -1) |
| `lookAt` with `up` zero, or within 1e-5 radians of the view or its opposite | the roll is `basisAlong`'s |
| `aboutAxis` about a zero axis, `renormalized` of a zero quaternion | `noTurn()` |
| `inverse` of a matrix that cannot be told from a singular one | `none` |

`basisAlong`'s roll, and so `lookAt`'s where it falls back to it, jumps where `forward.z` changes sign. A camera that passes over the pole of its `up` turns sharply there, as any look-at does.

## Limits

- The arithmetic functions (`apply`, `compose`, `turn`, `determinant` and the like) do not guard overflow: values near the end of the float give `inf` or `nan`.
- `inverse` answers `none` when the determinant is lost to cancellation: below about 2e-15 of the sum of its terms' sizes in `f64`, 1e-6 in `f32`.
- A long chain of `composeTurnsf` drifts from unit length, so renormalize it.

## Files

`space.bench` is the `f64` form. `spacef.bench` is the same text in `f32`, with its own tolerances; change the two together.

## Verify

The package's cases are in `crates/bench-eval/tests/it/space.rs` (both forms), its engines' agreement in `crates/bench-ir/tests/it/space_parity.rs` and its GLSL in `crates/bench-gpu/tests/it/space.rs`. Two pages that use it: [`scripts/numeric-probes/space/`](../../../scripts/numeric-probes/README.md).

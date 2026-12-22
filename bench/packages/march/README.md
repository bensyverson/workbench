# march: one time step of Euler, Verlet and RK4 over any state, in Bench

`use march { eulerStep, verletStep, rk4Step }`. You bring the functions that know your state (a record, a number or a list); the package calls them in each method's order, so one step serves any state with no per-state code. Written entirely in Bench, with no host calls.

```
use march { rk4Step }

record <State> { <pos>: f64, <vel>: f64 }

fn <rate>(<s>: <State>) -> <State> {
  return <State>(<pos>: <s>.<vel>, <vel>: -<s>.<pos>)     // your dynamics
}

fn <addScaled>(<s>: <State>, <d>: <State>, <h>: f64) -> <State> {
  return <State>(<pos>: <s>.<pos> + <d>.<pos> * <h>, <vel>: <s>.<vel> + <d>.<vel> * <h>)
}

fn <march>(<s>: <State>, <dt>: f64) -> <State> {
  return rk4Step(<s>, <dt>, <rate>, <addScaled>)
}
```

`march` is built into the checker (`crates/bench-check/src/builtin.rs`): `use march` needs no `packages/` folder. `wb help package march` prints the signatures. After editing a file here, `wb package hash bench/packages/march` refills the manifest.

## API

| Name | Step | Order | Energy |
|---|---|---|---|
| `eulerStep(s, dt, kick, drift)` | semi-implicit Euler: kick, then drift | 1 | bounded |
| `verletStep(s, dt, kick, drift)` | velocity Verlet: half a kick, a drift, half a kick (`kick` runs twice a step) | 2 (1 if forces read velocities) | bounded |
| `rk4Step(s, dt, rate, addScaled)` | classical RK4 | 4 | drifts slowly; the accurate one for smooth motion |

"Bounded" is for forces that depend only on positions, at a step short enough to be stable.

Names ending in f (`eulerStepf`, `verletStepf`, `rk4Stepf`) take an f32 step size, for `gpu` functions.

- `kick(s, h)` advances the state's velocities by `h`; `drift(s, h)` advances its positions by `h` at its velocities.
- `rate(s)` gives the derivative of `s` (any type `D`); `addScaled(s, d, h)` gives EXACTLY `s + h * d`.

## Traps

- **Renormalizing, pinning or clamping inside `addScaled` silently drops RK4 to second order.** The body chains `addScaled` over the four stages, so an extra operation there applies between stages: the error then divides by 4 per halving of the step, not 16. Do it after the step.
- **Damping or drag makes `verletStep` first order**, since its force then reads velocities.
- **A wrong step size is on you.** `march` never picks a step: a stiff spring blows up under any fixed step that is too long. Pick `dt` well below the fastest rate in your state.
- **`verletStep` calls `kick` twice a step**, so a costly force function costs twice.

## Files

`march.bench` is the whole package. Only what `export` marks is the package's API.

## Verify

The package's cases are in `crates/bench-eval/tests/it/march.rs` (orders of convergence against a closed form, how an order is lost, a signal filter, a hanging chain) and `crates/bench-gpu/tests/it/numeric_kit.rs` (the f32 step lowers to GLSL).

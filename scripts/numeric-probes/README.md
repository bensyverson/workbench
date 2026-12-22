# numeric-probes: what Bench already does for matrices, integrators and solves

The probes behind [the numeric toolkit design](../../project/2026-12-21-numeric-toolkit-design.md). Each is one Bench file; run them from the repo root with a built `wb` (`cargo build -p wb-cli`).

| Command | Shows |
|---|---|
| `target/debug/wb bench run scripts/numeric-probes/mat.bench many '[10000]' --stats` | a 3 by 3 matrix as a record of three `vec3f` columns; a product costs 5 steps |
| `target/debug/wb gpu scripts/numeric-probes/mat-gpu.bench --grid 4` | the same record in a `gpu` function: a GLSL struct and function |
| `target/debug/wb bench run scripts/numeric-probes/basis.bench legRight '[[0,0,-1]]'` | the basis every 3D leg wrote gives `nan` along its fixed up |
| `target/debug/wb bench run scripts/numeric-probes/basis.bench worst '[100001]'` | a basis that holds for every unit vector: its worst error |
| `target/debug/wb bundle scripts/numeric-probes/space/above.bench --out <page>.html` | the kit's `space` package: a camera straight above a scene, its up along the view |
| `target/debug/wb bundle scripts/numeric-probes/space/tumble.bench --out <page>.html` | `space` with a few lines of RK4: a box spun about its middle axis flips over; `wb bench play <file> --until 20` counts the flips |
| `target/debug/wb bench run scripts/numeric-probes/rk4.bench main` | one generic RK4 over any state record: the error after 100 steps of an oscillator |
| `target/debug/wb gpu scripts/numeric-probes/rk-gpu.bench --grid 4` | a generic integrator that takes functions, specialized into GLSL |
| `target/debug/wb bench run scripts/numeric-probes/solve.bench main '[100]' --stats` | a dense solve with partial pivoting: 358,452 steps at n = 100 |

# A small numeric toolkit: a design (2026-12-21, leaf MboBdT)

**The answer:** no numpy, no matrix type and no language change. Five small kit packages written in Bench, each a page or two, starting with `space` (frames, rotations and placements). **Ben accepted every recommendation in section 7 on 2026-12-21**. `space`, `march` and `chance` are built (2026-12-21), from the signatures in [the paper findings](2026-12-21-numeric-toolkit-paper-findings.md); `solve` and `curves` wait.

Ben's request (2026-12-18): "a baby version of numpy (the 80/20 on what is often needed). Or forgetting numpy, just what you would need to implement a 3D graphics or physics simulation paper."

## 1. What agents write by hand today

From the `.bench` files of the ladder trials (`~/wb-trials/2026-12-17-*`) and earlier trials:

- **Every 3D leg builds a basis with `cross`**, for the camera, for a beam and for scattering off a surface. The camera form is the same three lines in the Sonnet, Haiku and Opus legs' packages: `right = normalize(cross(<forward>, vec3(0.0, 0.0, 1.0)))`. **It gives `nan` when the direction is exactly the fixed up**: a camera given an eye and a target straight below it gets a `nan` basis, so every ray through it is `nan`, and nothing says so. A form that holds for every unit vector (Duff et al., 2017) has a worst error of 4.3e-16 over 100,001 directions.
- **Rotations are three loose `vec3` rows** passed as three parameters (the CAD package's `rotated(pr, r0, r1, r2)`), so nothing but the author's care says whether they are rows or columns.
- **Nobody wrote a 4 by 4 matrix.** The kit has no triangle rasterizer: 3D pictures here are per-pixel surfaces, which need a basis and a point, not homogeneous coordinates.
- **Integrators are written per state**: the pendulum's RK4 names each of four variables four times.
- **Also by hand:** cosine-weighted directions, easing curves, table lookups, Gauss-Legendre quadrature, and the root finding that became `roots`.

## 2. What Bench already does (measured)

Commands: [`scripts/numeric-probes/README.md`](../scripts/numeric-probes/README.md). Run 2026-12-21 at `caef5a81`.

| Question | Result |
|---|---|
| Can a record of three `vec3f` columns be a matrix? | Yes. A product of two is 5 steps; in a `gpu` function it becomes a GLSL struct and a function |
| Can one integrator serve any state? | **Yes, with no language change.** `step(s, dt, rate, along)` is generic over the state and takes two functions; RK4 on an oscillator is within 7.0e-11 after 100 steps of 0.01 |
| Does that generic form reach the GPU? | **Yes.** The second-order version specializes into `rk_vec2f_spinRate_moved` in the GLSL |
| Is a dense solve affordable on the CPU? | Yes at paper size: 952 steps at n = 12, 25,382 at 40, 358,452 at 100, of a 10,000,000 budget |
| Can `<m> * <v>` work on a record? | No (A036). User code declares no overloads (`[call.no-overloading]`) |
| Can one function serve `f32` and `f64`? | No (A025, `[gen.opaque]`): a function comes once per float type, as `shade` does |

## 3. The options

- **A. Matrices in the language**, like `vec3`: `mat3`, `mat3f`, `*`, GLSL's `mat3`. Best to read. Costs a type in the checker, five engines, the C headers, the record format and the wire, and `[vec.order]` would have to fix the operation order of products and inverses, which GLSL's own `inverse` does not honor.
- **B. Packages of records and functions**, in Bench. Works today on every backend with the same bits, and is readable and changeable by an agent. Costs the `*`: a product is a call.
- **C. An n-dimensional array**, as numpy has. Needs shapes in types or shape errors at run time, broadcasting rules, and generic arithmetic, which Bench refuses on purpose. Its real audience is large-array statistics, and a list of lists already serves the sizes the step budget allows.
- **D. Operators on user records** (`fn *(…)`). Serves matrices, quaternions, complex numbers and units alike, and reopens `[call.no-overloading]`, a ruling the language leans on for its error messages.

**Recommended: B.** The evidence shows no leg blocked by a missing `*`. They were hurt by unnamed conventions and a formula with a hole, which a named function fixes and an operator does not. B also does not rule out A or D later: the functions would keep their meaning. **Reopen it if** a dogfood leg composes matrices in the wrong order, or nests three or more calls where a paper writes one product.

## 4. What is in, ranked

Checked against five readers: the spectral tracer; a rigid body (Baraff's notes: a quaternion, an inertia tensor); cloth by position-based dynamics (Müller; XPBD); **a statistics workbench** (a regression, a normal sample); **a signal workbench** (a spectrum). The last two are not graphics.

| Package | Holds | Tracer | Rigid | Cloth | Stats | Signal | GPU |
|---|---|---|---|---|---|---|---|
| **`space`** | a basis from one direction; look-at; a 3 by 3 matrix (apply, compose, transpose, inverse, determinant); a unit quaternion (from axis and angle, compose, turn a vector, slerp, advance by an angular velocity, to a matrix); a placement (rotation and position) with its inverse | yes | yes | collisions | no | no | yes |
| **`chance`** | from uniform numbers the caller supplies: a normal pair, a point in a disk, on a sphere, a cosine-weighted direction; an integer hash to a uniform | yes | no | no | yes | noise | yes |
| **`march`** | one step of semi-implicit Euler, velocity Verlet and RK4 over any state | no | yes | yes | no | filters | yes |
| **`solve`** | a dense solve with pivoting, Cholesky, least squares by QR; a bracketed root of a function; Simpson and Gauss-Legendre integrals | lens design | contacts | no | yes | fits | no |
| **`curves`** | Catmull-Rom, cubic Bezier, a lookup in a table of points | spectra | keyframes | no | yes | envelopes | yes |

`roots` has shipped. `mix`, `cross`, `dot` and `normalize` stay in the core, and `smoothstep` and value noise in `shade`.

**Left out, and what would bring each in:**

- **4 by 4 matrices and perspective projection:** a triangle rasterizer in the kit, or an export to a format that wants one. `space` gives a camera's right, up and forward, which is what a per-pixel picture uses.
- **A Fourier transform:** real, but one reader of five. Take it when a signal workbench is a trial task.
- **Sparse and iterative solvers, eigenvalues, a singular value decomposition:** a task that fails without one (a finite-element or a principal-components workbench).
- **n-dimensional arrays:** a task whose data passes what lists can hold within the budget.

## 5. Rules the packages share

- **The caller brings the randomness.** `chance` takes uniforms, not an `Rng`: a `gpu` function has no `Rng`, and the same function must give the same picture on both. A Program passes `rng.next()`.
- **A convention is in a name or a type, never only in a comment.** A matrix's fields say they are columns; a rotation maps local to world and its inverse is a separate function; angles are radians, as the core's `sin` takes.
- **No silent `nan`.** Where a formula has a hole (looking along up, a zero axis, a singular matrix), the function either has no hole or gives an optional. In a `gpu` function an optional works too (`[gpu.types]`).
- **A fixed order of operations**, written in the doc comment, so all engines agree bit for bit and the GPU stays within the 1e-3 figure.
- **`f32` and `f64` forms where both are used.** `space` and `chance` come in both, the `f32` one with an `f` suffix as `vec3f` has. `march` is generic over the state, but its step size is a float, so it also comes twice. `solve` is `f64` only.
- **`march` never picks a step size.** A stiff spring blows up under any fixed step; the doc comment says which method keeps energy bounded (semi-implicit Euler, Verlet) and which is accurate for smooth motion (RK4).

## 6. Slices

Sizes are estimates, tests included. Each starts from a red probe, has an independent oracle not written by its author (the `roots` lesson: its own tests passed over four wrong answers), and gets two reviews.

1. **`space`** (600 to 900 lines). Red probe: `basis.bench`'s `nan`. Oracle: exact rationals for products and inverses; for turns, length and angle kept over a million compositions. Dogfood: "a box tumbling in zero gravity" (it must show the flip about the middle axis), and a camera straight above a scene.
2. **`march`** (200 to 300). Oracle: closed forms, and the order of convergence (halving the step divides RK4's error by about 16). Dogfood: a cloth or a pendulum chain, as a paper's algorithm pasted into the request.
3. **`chance`** (250 to 400). Oracle: moments and a chi-square over seeded samples. Dogfood: a statistics workbench, not graphics.
4. **`solve`** (500 to 700). Oracle: exact rational solves; ill-conditioned (Hilbert) systems must say so rather than answer wrongly. Dogfood: a regression workbench.
5. **`curves`** (200 to 300). Last: the least evidence of need.

**Before slice 1 is frozen:** two or three fresh Sonnet agents and a Haiku get the draft signatures of `space` and `march` and write the tumbling box and a cloth on paper, per the dogfooding ruling. What they guess wrong changes the names.

> **Done (2026-12-21, leaf qaI0WU):** four legs; neither reopening sign appeared, and [the findings](2026-12-21-numeric-toolkit-paper-findings.md) list the signature changes. The packages are built from those, not from the names in sections 4 and 5.

## 7. For Ben

| # | Question | Recommendation | If you pick another option |
|---|---|---|---|
| 1 | Matrices as a type (A), packages (B), or operators on records (D) | **B** | A or D makes papers read closer to their equations; either is a language change to all five engines, and should come before slice 1, because it changes what `space` is |
| 2 | An array type like numpy's | **No** | It becomes its own project: shapes, broadcasting, and a memory format for each backend |
| 3 | Which slices | **1 to 3 now; 4 and 5 after their dogfood asks** | All five up front costs about 700 to 1,000 more lines before any trial shows they are used |
| 4 | Names: `space`, `march`, `chance`, `solve`, `curves` | as listed; `motion` was avoided because trial legs name their own packages that | Any names; they are cheap to change until slice 1 ships |

> **Ruling (Ben, 2026-12-21):** "I accept the recommendations." Packages, not a matrix type; no array type; `space`, `march` and `chance` now, `solve` and `curves` in [the backlog](backlog.md) until a dogfood asks; the names as listed.

## 8. The leaves

Imported 2026-12-21 under `p6EXn9`; the tracker is the current version, not this block.

```yaml
tasks:
  - title: "Numeric toolkit: the packages space, march and chance"
    children:
      - title: "Paper dogfood: the draft signatures of space, march and chance, before they are frozen"
        ref: paper
        labels: [tier-sonnet]
        desc: |
          Why: the local ruling is to dogfood a design with fresh agents before locking it in, and names are cheap to change only until the first package ships.

          What: draft signatures with doc comments (placeholders, not examples) for the three packages of project/2026-12-21-numeric-toolkit-design.md sections 4 and 5, as local Bench packages a leg can import so `wb check` passes on its code. Two or three fresh Sonnet legs and one Haiku, never Opus, each write a box tumbling in zero gravity, a hanging cloth, and a dice or sampling workbench that is not graphics. Give them the guide, a strict rule set and a check script, as recent trials under scripts/guide-trial do.

          Already decided (Ben, 2026-12-21): packages, no matrix type, no operators on records, no array type, and the package names. Function names and argument order are open; that is what this tests.

          Watch for the design's two reopening signs: matrices composed in the wrong order, and three or more nested calls where a paper writes one product. A leg's guess is friction in our context, not a spec.
        criteria:
          - "A findings doc in project/ has each leg's tokens in and out, wb calls errored and ok, wall time, what it guessed and what misled it"
          - "It says whether either reopening sign appeared, and lists the signature changes to make, each tied to a leg's evidence"
      - title: "The space package: bases, 3 by 3 matrices, unit quaternions and placements"
        ref: space
        blockedBy: [paper]
        labels: [tier-sonnet, dual-review]
        desc: |
          Why: every 3D trial leg hand-writes a camera basis that gives nan when the camera looks straight along the fixed up, and nothing says so. Rotations travel as three loose vectors, so rows and columns get confused.

          What: a kit package in Bench (bench/packages/) with a basis from one direction, look-at, a 3 by 3 matrix, a unit quaternion and a placement with its inverse, in f64 and f32 forms, usable in gpu functions. Contents: section 4 of project/2026-12-21-numeric-toolkit-design.md; shared rules: section 5.

          Already decided: a matrix is a record of columns and a product is a call. No silent nan: a formula with a hole either has none or gives an optional. A convention is in a name or type, not only in a comment.

          Seams: the roots package is the pattern to follow (registration, help listing, README, stress script). Probes: scripts/numeric-probes/.

          Out of scope: 4 by 4 matrices and perspective projection.
        criteria:
          - "A red probe first: the hand-written camera basis gives nan looking along up, and the package's form does not"
          - "An oracle not written by the package's author checks products and inverses against exact rationals, and length and angle over a million composed turns"
          - "The f32 forms lower to GLSL, and a test shows it"
          - "A camera straight above a scene and the tumbling box both run, with a screenshot of each"
      - title: "The march package: one step of semi-implicit Euler, velocity Verlet and RK4 over any state"
        ref: march
        blockedBy: [paper]
        labels: [tier-sonnet, dual-review]
        desc: |
          Why: trial legs write an integrator per state, naming each variable four times for RK4. A generic form already checks, runs and lowers to GLSL with no language change (scripts/numeric-probes/rk4.bench and rk-gpu.bench).

          What: a kit package with the three steps, generic over the state, once for an f64 step size and once for f32. The doc comments say which methods keep energy bounded and which is accurate for smooth motion.

          Already decided: it never picks a step size. Design: project/2026-12-21-numeric-toolkit-design.md, sections 4 and 5. It must serve a signal filter as well as physics.
        criteria:
          - "A test measures each method's order of convergence against a closed form (halving the step divides RK4's error by about 16)"
          - "A gpu function using a step lowers to GLSL, and a test shows it"
          - "A cloth or pendulum chain built on it runs"
      - title: "The chance package: normals, disks, spheres, cosine-weighted directions and a hash, from uniforms the caller supplies"
        ref: chance
        blockedBy: [paper]
        labels: [tier-sonnet, dual-review]
        desc: |
          Why: tracers and statistics workbenches both hand-write these samples.

          What: a kit package in f64 and f32 forms. It takes uniform numbers, never an Rng, because a gpu function has no Rng and one function must give the same picture on both. Design: project/2026-12-21-numeric-toolkit-design.md, sections 4 and 5.

          Risk: the extremes of the input, such as a uniform of exactly 0 in the normal's logarithm, must not give inf or nan.
        criteria:
          - "Seeded samples pass moment and chi-square checks from an oracle the author did not write"
          - "Tests cover uniforms at 0 and just under 1"
          - "A statistics workbench, not graphics, uses it"
```

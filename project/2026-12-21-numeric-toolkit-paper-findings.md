# The paper dogfood of `space`, `march` and `chance` (2026-12-21, leaf qaI0WU)

**The answer:** the shapes hold. All four legs built a working page on the draft packages, no checker error came from a draft signature (no wrong argument order or type), and **neither of [the design](2026-12-21-numeric-toolkit-design.md)'s reopening signs appeared**. Change before shipping: give `space` a quaternion rate, an add-scaled and "a vector in a basis"; make `lookAt` total; say in `march` that its combine function must be plain addition (getting that wrong silently drops RK4 to second order); and fix `chance`'s hash, whose streams overlap.

## The trial

Four blind `claude -p` legs against [`scripts/numeric-trial`](../scripts/numeric-trial/README.md): draft packages with bodies, the assembled guide at `0.2.0+e7820ad6`, requests that name no function, the rules of `LEG-NOTE.md`. Qwen was unavailable. `check.sh` was shown to fail on an empty leg and on a broken Program with an edited draft package before launch.

| Leg | Rules passed | Tokens in (cache included) | Tokens out | `wb` calls errored / ok | Wall |
|---|---|---|---|---|---|
| tumble, Sonnet | 11/11 | 2,433,007 | 35,309 | 2 / 13 | 611 s |
| tumble, Haiku | 11/11 | 13,200,637 | 142,300 | 1 / 32 | 681 s |
| cloth, Sonnet | 11/11 | 3,911,515 | 43,555 | 2 / 19 | 1,334 s |
| dice, Sonnet | 11/11 | 3,620,356 | 40,672 | 7 / 13 | 333 s |

Tokens and calls: `node scripts/guide-trial/metrics.js <leg>.run/transcript.jsonl --json`; wall: `<leg>.run/wall.txt`; legs in `~/wb-trials/2026-12-21-numeric/`. Wall times are inflated: the legs ran a debug `wb` (with its debug core in the page) on a machine shared with other builds. I read each leg's code and report and looked at each page (`sleepy shot`): the box flips, the cloth hangs, the histogram follows the theory curve. **The physics and statistics figures in the legs' reports are their own checks; I did not rerun them.**

## The two reopening signs

- **Matrices composed in the wrong order: no.** No leg composed two matrices at all (`compose` was never called; `fromRows` and `apply` once). Quaternions were composed three times with `composeTurns(<outer>, <inner>)` (two body-frame rates, one camera yaw over pitch), all in the right order.
- **Three or more nested calls for one product in a paper: no.** The deepest nesting of draft-package calls in any leg is two, and it feeds arguments (`normalPair(hashUniform(…), hashUniform(…))`), not a product chain.

This is weak evidence for matrices: none of the three tasks needed a product of matrices, and no leg was given a paper's equations to transcribe.

## What each leg guessed and what misled it

Guess counts are the `GUESS:` lines; most are about the request (sizes, ranges, what "flip" means), none about a draft's argument order.

| Leg | Guesses | What misled it |
|---|---|---|
| tumble, Sonnet | 9 | `march` did not say `along` is chained; that `composeTurns` is the plain Hamilton product (read in the source); actions found only in the reference; a function named `record` gets an unhelpful E001 |
| tumble, Haiku | 8 | **renormalized inside `along`** and lost the order until a convergence test showed it; `drawing.md`'s "3 for space" frame, which a view cannot draw in (A084) |
| cloth, Sonnet | 9 | nothing on 3D (projection, depth order, camera); the same "3 for space"; `if let` |
| dice, Sonnet | 11 | optional ranged builder fields (59 A007 rows); a narrowed optional ranged value does not work as an `f64`; `chance` does not say how `stream` relates to `key` |

## Written by hand although a package offered something close

| By hand | Legs | Why |
|---|---|---|
| The quaternion's rate, and state plus rate times `<h>` | both tumble | `advanceLocal` applies a finite turn, which RK4's rate-and-combine cannot use. **Neither `advanceLocal` nor `advanceWorld` was called by any leg** |
| A world vector in the camera's axes | all three 3D legs | `space` has the basis and nothing that reads through it: three dot products twice, `apply(fromRows(…), …)` once |
| Perspective divide, orbit camera | cloth; Haiku (divide); tumble Sonnet (orbit) | not offered |
| A dead fallback `Basis` after `lookAt` | all three 3D legs | it returns an optional, and their eye is never at the target |
| Inertia as a `vec3` times or over a `vec3` | both tumble | `diagonal` and `apply` "add a matrix for three numbers" |
| A tangent pair with `cross` (guarded) | tumble Sonnet | did not use `basisAlong`; gave no reason (inferred: the name and `right`/`up` read as camera words) |
| A die face `1 + floor(u * sides)`; a normal CDF | dice | not offered |
| A uniform random rotation (Shoemake) | tumble Haiku | `onSphere` plus an angle is not uniform |
| Not `verletStep` | cloth, both tumble | it calls `kick` twice, doubling the force cost (cloth); damping and rigid-body torque depend on velocity, so there is no kick and drift split |

Never used: `Mat3`'s `compose`, `transpose`, `inverse`, `determinant`, `diagonal`, `identityMat3`; `toMat3`, `slerp`, `turnBack`, `Placement` and its functions, `basisAlong`; `cosineDirection`, `inDisk`; `verletStep`; **every `f32` form** (no leg used a `gpu` surface). Unused is untested, not rejected: their names have had no reader.

What worked: all three 3D legs used `lookAt` and none wrote the basis that gives `nan`. Both tumble legs gave `rk4Step` a separate rate type (`<S>` and `<D>`), and passed captured values through lambdas, unprompted.

## Two defects in the drafts, measured

1. **Renormalizing in RK4's combine function drops it to second order.** `rk4Step` chains that function over its own stages. The drift of angular momentum after 10 s divides by 16 per halving of the step with a plain function and by 4 with a renormalizing one. A form that sums the stages and applies the function once keeps 16 either way. `wb bench run scripts/numeric-trial/probes/along-order.bench drift '[<n>,<true or false>]'` and `single '[<n>]'`, `<n>` = 600, 1200, 2400.
2. **`hashUniform`'s streams are one stream shifted.** Stream 1 at `<key>` is stream 0 at `<key>` - 213,608,135, for every key (`wb bench run scripts/numeric-trial/probes/hash-streams.bench shared '[1000]'` gives 1000). The dice leg found it and limited its seeds. The draft's own smoke run passed, as `roots`' tests did: the real package's oracle must test independence across streams, not only within one.

> **Since the packages shipped (2026-12-21):** the two probes above import the draft packages, so a current `wb` refuses them (A078: a built-in has the name). `scripts/numeric-stress/stress.py` now measures both properties on the shipped packages: `--only march` and `--only hash`.

## Recommended signatures

`f` forms mirror each `space` and `chance` function with `f32`, `vec2f`, `vec3f` and `…f` records; `march` takes an `f32` step under `…f`. (Writing them: `pi` is `f64`, so an `f` form needs `f32(pi)`.)

### `space`

```bench-shape
record Mat3 { col0: vec3, col1: vec3, col2: vec3 }
record Quat { w: f64, xyz: vec3 }
record Placement { at: vec3, rotation: Quat }
record Basis { right: vec3, up: vec3, forward: vec3 }

identityMat3() -> Mat3        diagonal(<d>) -> Mat3        fromRows(<row0>, <row1>, <row2>) -> Mat3
apply(<m>, <v>) -> vec3       compose(<outer>, <inner>) -> Mat3
transpose(<m>)                determinant(<m>)             inverse(<m>) -> Mat3?

noTurn()                      aboutAxis(<axis>, <angle>)   composeTurns(<outer>, <inner>)
reversed(<q>)                 renormalized(<q>)            slerp(<from>, <to>, <t>)
turn(<q>, <v>)                turnBack(<q>, <v>)           toMat3(<q>)
advanceWorld(<q>, <omega>, <dt>)    advanceLocal(<q>, <omega>, <dt>)
rateWorld(<q>, <omega>) -> Quat     rateLocal(<q>, <omega>) -> Quat      // new: dq/dt, not of unit length
addScaled(<q>, <rate>, <h>) -> Quat                                      // new: <q> + <h> <rate>, never renormalized

toWorld(<p>, <local>)         toLocal(<p>, <world>)
composePlacements(<outer>, <inner>)          inversePlacement(<p>)

lookAt(<eye>, <target>, <up>) -> Basis       // changed: no optional
basisAlong(<forward>) -> Basis               // changed: no optional
inBasis(<basis>, <v>) -> vec3                // new: (along right, along up, along forward)
```

| Change | Evidence |
|---|---|
| `rateLocal`, `rateWorld`, `addScaled` | both tumble legs built the rate from `composeTurns` with a non-unit quaternion and the sum from the record's fields; the pair mirrors `advanceLocal`/`advanceWorld` |
| `inBasis` | all three 3D legs wrote it |
| `lookAt` and `basisAlong` total, with a documented basis where `<eye>` is `<target>` or `<forward>` is zero | three of three `lookAt` users wrote a fallback that never runs. The design allows it: the formula then has no hole |
| Keep everything else | no leg misread a name or an order; the unused part is untested |

Not yet: an orbit camera and a perspective projection (two legs wrote an orbit, around different up axes; the divide is one line), a uniform random rotation (one leg), a componentwise `vec3` product (belongs to the core if anywhere).

### `march`

```bench-shape
eulerStep<S>(<s>, <dt>, <kick>: (S, f64) -> S, <drift>: (S, f64) -> S) -> S
verletStep<S>(<s>, <dt>, <kick>, <drift>) -> S
rk4Step<S, D>(<s>, <dt>, <rate>: (S) -> D, <addScaled>: (S, D, f64) -> S) -> S
```

| Change | Evidence |
|---|---|
| `along` becomes `addScaled`, documented as exactly `<s> + <h> <d>`, with renormalizing, pinning and clamping after the step; the oracle measures order that way | the Haiku leg renormalized inside it, silently losing two orders; the tumble Sonnet noted the doc did not say |
| `verletStep`'s doc says `<kick>` runs twice a step | the cloth leg read it off the body and chose Euler |

The alternative for the first row is a third function that adds two rates, so `<addScaled>` is applied once: it removes the trap at the price of a longer signature. Take it if a later leg falls in again despite the name. A substep count was wished for twice; it is a two-line loop.

### `chance`

```bench-shape
normalPair(<u1>, <u2>) -> vec2      inDisk(<u1>, <u2>) -> vec2      onSphere(<u1>, <u2>) -> vec3
cosineDirection(<normal>, <u1>, <u2>) -> vec3
hashUniform(<key>, <stream> = 0) -> f64        // changed body: mix <stream> before <key>
intBelow(<u>, <count>) -> int                  // new: uniform in 0 ..< <count>
```

`intBelow` rests on one leg, and its name has had no reader. A normal CDF was wanted once: it is statistics rather than sampling, so it waits with `solve`.

## Outside the three packages

For the guide and checker, not for these leaves: no 3D recipe (all three 3D legs projected by hand); "3 for space" frames that no view can draw (two legs); `if let` missing from `start.md`'s differences (two legs named it, a third hit E007); optional ranged builder fields and narrowed ranged values (dice); `record` as a function name gives E001 with no reason (tumble Sonnet).

## Limits of this trial

One leg per task except the tumble; Haiku only on the tumble. The legs could read the drafts' bodies, which a kit package's `wb help package` does not print, and two learned conventions there. No task exercised the `f32` forms, matrix algebra, placements or a tracer's samplers, and no leg got a paper's algorithm pasted in (the design's `march` slice asks for one).

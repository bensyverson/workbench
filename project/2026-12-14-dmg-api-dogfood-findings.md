# The draft `dmg` API: what four blind legs found

*2026-12-14 · findings · leaf `CV8fh6`, the draft in [scripts/dmg-dogfood](../scripts/dmg-dogfood/README.md), for [the DMG plan](2026-12-14-dmg-in-bench-plan.md).*

**Headline: the shape holds. A Program of art, names and `(World) -> World` rules was written correctly by all four legs, a non-game among them, with no edit to any leg's files. The one real obstacle is that a Program's declared names are visible only inside its builder chain; both Sonnet legs wrote top-level helpers that named them. That is a language question, left to Ben (below).**

## The legs

Tokens and wall time are from each leg's transcript (recorded by the main thread; input includes cache reads). Call counts are each leg's own.

| Leg | `check.sh` runs ok / errored | Other `wb` calls ok / errored | Tokens in / out | Wall | Difficulty (1 to 5) |
|---|---|---|---|---|---|
| mole-sonnet | 1 / 0 | 2 / 2 | 732,178 / 14,511 | 146 s | 2 |
| mole-haiku | 3 / 0 | 4 / 1 | 1,138,109 / 28,836 | 189 s | 2 |
| snake-sonnet | 1 / 1 | 1 / 0 | 554,517 / 12,168 | 94 s | 2 |
| board-haiku (non-game) | 1 / 1 | 1 / 0 | 619,940 / 19,945 | 129 s | 2 |

### Wrong turns and guesses

| Leg | Wrong turns | Guesses |
|---|---|---|
| mole-sonnet | Helpers naming arts, values and events: 18 A001. `let <n>: int` passed to `.every(frames:)`: A056, which was exact and fixed it | A number is written through `vars` (right). Unmarked: integer `/`, later sprites draw over earlier (both right) |
| mole-haiku | `wb help --help` (refused, with a pointer to `wb help topics`). A shade 0 cursor was invisible on blank ground. Wrote no `GUESS:` lines though the rules asked | Nine, listed only in its report: `every` phase and `w.frame`, `ttl` and misses, restart resetting `frame`, the bot's press edge, among others (all held) |
| snake-sonnet | Helpers naming names: 16 A001. Rewrote the step as one long lambda | A top-level `fn` sees names as a lambda does (wrong; the checker disproved it) |
| board-haiku | Its own label contained `FAULT`, so its `lacks=FAULT` failed, and WB026 worded that failure as `has`. Clock arithmetic off by a second | Lists have `contains()` (right) |

No leg reached for classes, mutable sprites, callbacks or timers from another language. "Lambdas cannot change their argument, so copy" headed off mutation.

## Are the games right? By eye

Each leg's Program was run with `wb run` and shot at several moments (`shot file=<f>.png pane=screen`), beyond what its own script asserts.

- **mole-sonnet: right.** Moles come up over holes, the cursor follows the arrows, GAME OVER and the restart show, the bot scores. The cursor is an arrow under the hole.
- **mole-haiku: plays right, looks wrong.** Its cursor box is drawn well above the hole it selects (in the top row the box covers y 18 to 35; the hole starts at y 38 and its mole at y 28), so it reads as selecting the empty space over a mole. Every check passed. The leg also never saw a mole up in its own shots.
- **snake-sonnet: right.** Turning, the wall, GAME OVER and restart are as asked. The leg did not test self-collision; a copy with a six-cell start, steered in a tight loop, ends with `dead=1`. The walls are the screen's edges, undrawn.
- **board-haiku: right.** The cursor wraps upward from the first machine to the last, the clock reads `01:16` after 76 s, all four machines fault and stay faulted. Text only.

So `check.sh` passed a game whose picture is off: an `expect` cannot see placement. Keep the by-eye step.

## Where a declared name is visible (for Ben)

`[name.scope]` (bench/MODULES.md) makes the builder chain one scope. A top-level `fn` is outside it. What it cost: mole-sonnet's `whack` takes five parameters and repeats them at its call site; snake-sonnet folded moving, crashing and eating into one lambda. A helper that takes the names as `Art`, `Var` or `Event` parameters works today. This is not only `dmg`'s: any package with a name kind (the FM synth's operators, a table's columns) has the same boundary.

| Option | What it is | Cost | Weigh |
|---|---|---|---|
| A. Keep the scope; fix the message | A001 on a name some chain in the file declares says so, and says to pass it as a parameter of its kind | Checker only, small: the report needs the file's declared names. No language change | Removes the wrong turn (the current tip invites a second declaration), not the parameter lists |
| B. A file's `fn`s see its Program's names | A bare identifier in a place typed `<Name>` resolves to the chain's name from a top-level `fn` | Checker and `[name.scope]`: two Programs in one file, an `export fn` a different Program calls, locals of the same spelling (`[decide.name-vs-local]`) all need rules | What the legs reached for. A `fn`'s meaning would depend on the Program beside it |
| C. A `fn` says whose names it uses | New syntax on the signature naming the Program | Parser, checker, docs; ordering, since the chain calls the `fn` and the `fn` reads the chain | Explicit and unambiguous; no blind agent would guess it |
| D. Helpers declared in the chain | A step holding a named function, in the chain's scope | A builder feature with parameters on lambdas; every package or the language | Heaviest, and a second way to write a `fn` |
| E. `dmg` lets a Program bring its own state | Fields of the Program's record replace `.var` and `.list`, visible anywhere as ordinary Bench | Package redesign, needs a probe (a builder generic over the state) | Also answers snake's enum and list-of-cells strains; helps `dmg` only |
| F. Documentation only | `DMG.md` says where names are visible and shows the parameter pattern | Done | Unproven until the next batch |

**Recommendation: F now (done), then A.** Take up B or C only if a second package's legs hit the same wall. E is a separate question about `dmg`'s shape (next section).

## Other behaviors the legs wanted

| Wanted | Ways to enable it | Now |
|---|---|---|
| Typed values in the world: an enum heading, a list of cells (snake) | ints and packed cells (today); richer `.var` kinds (bool, enum); lists of records; the Program's own state and `step` (E above); a data-only rule set | **Open, and the largest design question.** snake-sonnet would rather write its own state and step; mole-sonnet would keep the fixed world. Probe before the package is built out |
| Nine of a thing without nine lines, addressed as a group (both moles) | `.begin` loop (works today); a `.sprites` step with a lambda of the index; a named group on `Sprite`; tiles instead of sprites; grid helpers | Documented the `.begin` loop. Grouping waits for the DMG rewrite, whose per-thing updates will show what it needs |
| Write a number as easily as `value()` reads it | document `vars[<name>] = <n>`; `setValue` and `addValue` functions | Documented; no new functions, since the guess at the existing form was right |
| Seconds, not frames | document 60 frames a second; `seconds:` on `.every` | Documented |
| Assert more: a number above a bound, the art at a cell, sprite placement | text-hook lines per cell; a numeric read of one map entry in `wb run`; screenshots | Documented matching the number's line. The rest left |
| A game-over phase instead of repeating a condition | a `phase` in the world; a condition on rules; leave it | Left: returning `""` and an early `return` work |

## What changed

`scripts/dmg-dogfood/DMG.md`:

- A new section, "Where a declared name is visible": only inside the chain; the A001 tip does not apply; helpers take `Art`, `Var` or `Event` parameters.
- How to write a number; `frame` is 0 in the first frame; `every` first runs after `<n>` frames and takes a literal or a ranged `let`.
- Shade 0 shows nothing on blank ground; `x`, `y` is a sprite's top left, and how to put one picture around another.
- Draw order and sprite indexes; many sprites come from a loop in `.begin`; a restart keeps the held buttons.
- The import list with the types (`Pad`, `Art`, `Var`, `Event`, `World`, `Sprite`).
- `shot` writes `<name>-screen-image1.png` and `<name>-screen.html`, not a single PNG.
- No command compares one number with `above=`.

`scripts/dmg-dogfood/packages/dmg/types.bench`: the same facts as doc comments (the legs read it), and the package hash. No behavior changed. The new sentences were checked with a probe Program under `wb run` (`every` phase, `frame`, a held `start`, `ttl`, draw order, the three parameter kinds).

After the change, with `wb` built from main: the reference scripts pass on the tree and `--engine c` runs, and each leg's `check.sh` prints `all passed`. That shows the change broke nothing; it does not show the new text helps. It rides in the next dogfood batch.

> **Corrected 2026-12-14 ([typed-state probe](2026-12-14-dmg-typed-state-probe.md)):** the `--engine c` runs never ran C. The compiler refuses every Program on this draft (`p.bot(st.world)`), so `c` and the page's `wasm` both fall back to the tree walker, about 10 ms a frame on an M5 Pro.

## Kit findings, not fixed here

- **A001's tip suggests declaring a name the chain already declares**: `crates/bench-check/src/expr.rs:430` (`report_unknown_name`). Option A above.
- **WB026 for a failed `lacks=` reads `has "<words>": …`**, which looks like a failed `has=`: `crates/wb-core/src/headless/expect.rs:296-300`.
- **What `shot` writes is described three ways.** `crates/wb-verbs/src/docs.rs:355` ("a panel is a PNG, a view is markup") and `guide/topics/testing.md:89` ("a view an `.svg`") leave out that an HTML view is `.html` and that each `image` node is written as its own PNG. The behavior is stated correctly in `crates/wb-core/src/headless/shot.rs:4-9`.
- Not a bug: `wb help --help` does point to `wb help topics` (`crates/wb-commands/src/help_pages.rs:250`), though mole-haiku reported otherwise.

## What tilts this

The legs read the package source, which a user of a shipped package may not; two of three tasks are games and one is the founding one; one run per leg.

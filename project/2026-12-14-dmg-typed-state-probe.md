# Can a `dmg` Program bring its own typed state?

*2026-12-14 · probe · follows [the dogfood findings](2026-12-14-dmg-api-dogfood-findings.md) (option E, "Typed values in the world"), for [the DMG plan](2026-12-14-dmg-in-bench-plan.md). Probe code: [scripts/dmg-dogfood/probes](../scripts/dmg-dogfood/probes/README.md). The choice is Ben's.*

**Headline: not through the package's builder, which cannot be generic. It can today if the game declares its own `State`, `language` and `ui` and the package is only a library. That removes all four snake strains but costs about 30 lines of hooks in every game, and it departs from the 2026-12-14 ruling that the package's builder says how a Program assembles. Recommendation: keep the builder for DMG.**

> Corrected 2026-12-14, after this probe: the draft's fall to the tree walker is fixed in `1fef26ef` (issue `NPOWji`), so the draft games run compiled and the package-only workaround below is not needed. Compiled speed and timings here were not re-measured.

**Separately, and more urgent: no Program on the draft runs compiled.** One line of the package sends every one to the tree walker, at about 10 ms a frame on an M5 Pro.

## What Bench allows

`wb bench check` on [probes/refused](../scripts/dmg-dogfood/probes/refused):

| Tried | Answer |
|---|---|
| `builder <B><S>`, `language <B><S>` | E001: no such syntax |
| `record <R><S>` | A089, only functions are generic |
| A union case whose lambdas fix `<T>` together, with no name | E001 |
| The same with a typed name whose kind lists the game's record | A062: a kind lists numbers, `String`, `Char`, `bool`, enums. The list is the package's, so not even a Program's enum |
| `language <B>` in a Program file for the package's builder | A067: a `language` sits with its builder. (A `ui` block may be borrowed; a `language` may not) |

Encoding the game's record into the fixed `World` has no support: `json` decodes to a `Json` union, not to a record.

**What works:** the library shape. The package exports concrete types and functions; the game is its own small language.

```
use <package> { Console, Pad, hear, blank, blit, say }

record <Game> { <field>: <T> = <start>, … }
fn play(g: inout <Game>, con: inout Console) { … }      // the rules
fn picture(g: <Game>) -> Bytes { … }

pub builder <Name> { seed: int = 1 }
pub record State { game: <Game> = <Game>(), console: Console = Console(), pixels: Bytes }
pub language <Name> { clock · init · step · text }
pub ui <Name> { control pad · fn screen }
pub let game = <Name>()
```

The probe library is 99 lines ([console.bench](../scripts/dmg-dogfood/probes/packages/dmgkit/console.bench)) plus the font.

| Asked | In the library shape |
|---|---|
| Rules, helper fns | Ordinary fns over `inout <Game>`. No declared names, so the scope question does not arise |
| View | A fn of the game's record that returns the pixels |
| Bot | `fn bot(g: <Game>) -> Pad`, chosen in `step`. It must let go between presses, as the draft's bot must |
| `expect state=` | Works, by field: `state=game.body[3].row`. Sharper than the draft, where `state=world.vars` is one whole map. An enum reads `right`, not `.right` |
| `expect text=` | Works, but each game writes the hook: a record does not print in `{…}` (A019) |
| Tree walker, C, the page's wasm | All three: acceptance scripts pass on tree and `--engine c`; `engine.used` is `wasm` and `c` |

## Snake, both ways

[probes/snake.bench](../scripts/dmg-dogfood/probes/snake.bench) against [reference/snake.bench](../scripts/dmg-dogfood/reference/snake.bench). Board (the non-game) and mole were ported too, as checks against judging from the one game that suits typed state. All three pass their unchanged `tasks/<task>.wbrun`.

`node scripts/dmg-dogfood/probes/count.mjs`. Code lines leave out blanks and comments; "rest" leaves out picture rows, hooks and the bot. The draft mole's bot is about 14 lines, counted by eye.

| Game | Draft, code lines | Typed, code lines | of which hooks | Draft rest | Typed rest |
|---|---|---|---|---|---|
| snake | 76 | 128 (14 are a bot the draft one lacks) | 30 | 74 | 82 |
| mole | 181 | 161 | 28 | about 119 | 77 |
| board (non-game) | 76 | 73 | 28 | 76 | 45 |

So the game itself gets shorter where the draft was encoding data (board's `f0` to `f3` became `[Machine]`, mole's 19 `.sprite` lines became `[Hole]`), not for snake, and the hooks eat most of the gain.

**Strains removed**, the snake leg's four: a heading enum in place of four int constants; helpers that reach the game's values; a `[Cell]` body in place of packed ints; a step split into fns. Also gone: `var next = w … return next`, and the snake map doubling as memory (the picture is drawn from the record, so the two cannot drift).

**What got worse:**

- **Every game writes about 30 lines of wiring:** the clock, the seed, `hear`, repainting, the key list, the bot toggle. Each is a place to be wrong, and agents will copy them from an example.
- **The package checks nothing.** The draft refuses a ragged art row or an unsized tile, at its line. The library draws what it can.
- **No common test surface.** Each game's `text` is its own, so an outside script cannot rely on it. The acceptance scripts pass only because the ports repeat the draft's lines.
- **What the world did for free** (sprites, `ttl` and `expire`, events, `every`, `restart`) is written per game. Restart became easier (`g = <Game>()`); mole's `ttl` became a loop.
- **A live edit that changes the game's record restarts the run.** Probed with `wb run`'s `edit`: after adding a field, `frames` started over; after adding a `.var` to the draft, the run went on.
- **Art is a `let`, not a builder field,** so no Control or `set path=` can bind to it. Untried.
- **The founding example stops being a language,** which is how the plan described this alternative.

## Step time

`node scripts/dmg-dogfood/probes/step-time.mjs --wasm target/wasm32-unknown-unknown/wasm-dev/wb_wasm.wasm <program>:<package dir> …`: the page's core with its compiler, 600 `liveframe` calls 1000/60 ms apart. M5 Pro, load average about 23 to 39 (shared machine), so read the medians. It times the run worker (step, view, patches), not the browser putting the image on screen.

| Game | Draft as it is (tree walker) median / p95 ms | Draft with the fix (compiled) | Typed state (compiled) |
|---|---|---|---|
| snake | 9.4 / 82 | 0.33 / 0.74 | 0.31 / 0.65 |
| mole | 9.9 / 23 | 0.30 / 0.70 | 0.24 / 0.61 |
| board | 12.8 / 47 | 0.49 / 2.0 | 0.43 / 2.3 |

At load 46 to 54 the compiled medians were 0.37 to 0.48 and the uncompiled ones 10 to 19. **The shape of the state does not matter to speed.** Compiled, either is far inside 16.7 ms on an M1 at twice the time; uncompiled, the draft is over half the budget here and would miss 60 a second on an M1.

## Kit findings, not fixed here

1. **Calling an optional function field is not lowered.** `if p.<f> != none { … p.<f>(<x>) }` checks and runs on the tree walker, but the compiler and the IR interpreter refuse the whole Program: `internal: a function value whose type is not a function type` (`crates/bench-ir/src/lower/shape.rs:145`). In the draft it is `p.bot(st.world)`, `dmg.bench:167`; a Program need not set a bot to hit it. Repro: [probes/optional-fn-lowering.bench](../scripts/dmg-dogfood/probes/optional-fn-lowering.bench) with `wb bench play … --program counter --until 0.05 --engine wasm --json`.
2. **The obvious workaround is refused.** `let f = p.<f>; if f != none { f(<x>) }` is A010, and names the type `(int) -> int?` where it means `((int) -> int)?`.
3. **`expect state=` reads JSON** (`right`, `{"col":19,"row":5}`), while its help says Bench text, and `value=.right` fails.

**The package-only fix for 1**, tried on a copy (the legs' draft is untouched): `bot: (World) -> Pad = (w) => w.held,` in place of `((World) -> Pad)?`, and `st.auto` in place of `st.auto && p.bot != none`; then `wb package hash`. All three reference games report `wasm`. The build leaf needs this or the kit fix, and a gate test that asserts the engine, since a fallback passes every `expect`.

## Options

| Option | Gets | Cost | Weigh |
|---|---|---|---|
| **A. Keep the builder, ints and lists** | One small shape; the package checks art; a common `text`; edits keep the run | Snake's strains stay | What all four legs wrote correctly |
| B. Library shape | The game's own types and fns, today, no kit change | about 30 lines of wiring a game; the losses above; reverses the ruling | For games that are mostly state and logic |
| C. Both | Each game picks | Two ways to do one thing, two sets of docs; an agent must choose first | The library under the builder is sound code, but a second public surface |
| D. Package grows typed fields (`.flag`, `.dir`, `.points`) | Snake's enum and cell list, inside the builder. *Not probed* | A step per type; a game's own record (board's machines) still has no place; helpers still cannot name names | The vocabulary grows with each game |
| E. Kit: a builder and `language` generic over the state | Both: the builder's shape and the game's types | Generic builders, records and unions, which `[none.list]` excludes; checker, evaluator, IR and the page's state. Not estimated. A narrower form (one opaque type the Program fills, the package checked against it) is as unestimated | The real answer to the question; too big for one example |

**Recommendation: A.** Fix finding 1 first. The ruling named the condition for switching (legs that cannot write rules without fighting `var next = w`), and they did not: difficulty 2 of 5, all four. Pick **B** if a game's own types matter more than the founding example being a language. Take up **E** only when a second package, not DMG, needs a Program's types; **D** if the next batch's legs keep packing cells and headings into ints.

## What tilts this

One author wrote both sides and knew the answer; **no blind leg has written the library shape**, so "30 lines of wiring is error-prone" is a judgment. It would take one batch to test before choosing B. The reference games were not written to be short. Load on the machine was high throughout.

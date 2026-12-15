# DMG, in Bench

The founding example rewritten in Bench: a workbench for small games under a handheld console's limits. The screen is 160 by 144 pixels in four shades, 20 by 18 tiles of 8 by 8. A Program gives the `dmg` package pictures drawn as rows of text and **rules**, functions from the world to the next world; the package runs them 60 times a second and draws the picture. Nothing in it is only for games: its words are a screen's. Plan and design record: [the DMG plan](../../project/2026-12-14-dmg-in-bench-plan.md), [what blind legs found in the API](../../project/2026-12-14-dmg-api-dogfood-findings.md), [the typed-state probe](../../project/2026-12-14-dmg-typed-state-probe.md) (why the builder shape, not a game-owned state).

| Path | Is |
|---|---|
| `mole.bench` | whack-a-mole: nine holes, arrows move the cursor, X (or the on-screen A) whacks, five misses end it, Enter plays again; a bot toggle plays; original art, a grass tile map, a score line in the built-in font |
| `mole.wbrun` | its acceptance script for `wb run` (a miss, the bot) |
| `snake.bench` | Coil, a snake game: the body lives in the background tile map (`setTile`/`tileAt`) since the screen allows only 40 sprites; the head and the berry are the only two sprites; arrows steer, a step runs every ten frames, the berry grows it, the wall ring or its own body ends it, Enter plays again; a bot toggle plays; original art |
| `snake.wbrun` | its acceptance script for `wb run` (eating, the bot) |
| `book/quick-start.md` | the Quick Start for both games: play, press, bot, palette, seed, the package's source. Its links name nothing of either game's file, since both entries read this one folder (see the Traps) |
| `packages/dmg/sound.bench` | sound: a rule calls `sound(&<next>, .square or .noise, <hz>, <frames>)` and the package mixes up to 8 voices into the block a frame makes (an audio clock of 800 samples at 48000 is exactly one frame, so every Dmg program waits for the first click); both games beep; the shorter ring is `?audio-ring=<ms>`: [the design](../../project/2026-12-15-dmg-audio-design.md) |
| `packages/dmg/` | the package: `types.bench` (names, records, rules, `value`, `random`, `emit`, `setTile`), `dmg.bench` (the `Dmg` builder, the run, the `ui` block: `pad`, `auto` and `palette` Controls, the `screen` and on-screen `buttons` views), `paint.bench` (the picture), `font.bench` (the 5 by 7 font, ASCII 32 to 90) |

## Play it

```sh
cargo build --release --target wasm32-unknown-unknown -p wb-wasm
cargo run -p wb-cli -- bundle examples/dmg/mole.bench \
  --wasm target/wasm32-unknown-unknown/release/wb_wasm.wasm --out mole.html
cargo run -p wb-cli -- run examples/dmg/mole.bench < examples/dmg/mole.wbrun   # headless
```

The page runs it compiled (`wb bench play examples/dmg/mole.bench --program game --until 5 --engine wasm --json` reports `engine.used`); the tree walker is about 10 to 27 ms a step. Pause, step and scrub are the timeline's. The palette tabs write `.palette(...)` back into the text.

## What a Program writes

`<placeholders>` are yours to fill. `<w>` is a `World`; names are written bare wherever one is wanted.

```bench-shape
use dmg { Dmg, <what you call: World, Sprite, Pad, Art, Var, Event, value, random, emit, setTile, tileAt> }

pub let <program> = Dmg()
  .seed(<n>)                                  // picks the random numbers
  .palette(.<green | gray | amber>)           // the four shades
  .art(<art name>, [<row>, <row>, …])         // a picture: `.` clear, `0` lightest to `3` darkest, rows of one width
  .var(<value name>, <first int>)             // a number the world keeps
  .list(<list name>)                          // a list of ints, empty at first
  .sprite(art: <art name>, x: <px>, y: <px>)  // also shown:, ttl:, data:
  .tile(art: <art name>, col: <c>, row: <r>, cols: <n>, rows: <n>)   // background tiles; the art is 8 by 8
  .text(col: <c>, row: <r>, say: (<w>) => <string>)                  // a line in the built-in font, every frame
  .<rule>(…)
  .bot((<w>) => <Pad>)                        // optional: holds buttons for the person
```

| Rule | Runs |
|---|---|
| `.begin((<w>) => …)` | once before the first frame, and again after a restart |
| `.frame((<w>) => …)` | every frame (60 a second) |
| `.every(frames: <n>, run: (<w>) => …)` | every `<n>` frames, first after `<n>` |
| `.press(button: .<button>, run: (<w>) => …)` | the frame a button goes down: `up down left right a b start` |
| `.on(<event name>, run: (<w>, <at>) => …)` | once for each `emit(&<next>, <event name>, <at>)` |
| `.expire((<w>, <i>) => …)` | when sprite `<i>`'s `ttl` runs out (it is hidden first) |

A rule copies the world, changes the copy and returns it: `var <next> = <w>` … `return <next>`. A number is written as `<next>.vars[<value name>] = <n>`.

A beep is `sound(&<next>, .square, <hz>, <frames>)` or `.noise` (the hz is ignored for noise): up to 8 voices play at once, mixed into each frame's block of audio. A game with sound waits for the first click, as any audio workbench does.

**An art, value, list or event name is visible only inside the `Dmg()...` chain**; a top-level `fn` takes it as a parameter typed `Art`, `Var` or `Event` (`mole.bench`'s `nudge` and `whack` do). The chain has no loops: build many sprites in `.begin`.

## The screen's limits

At most 40 sprites; a run that adds a forty-first stops with a trap. A scan line draws at most 10 sprites, the 10 lowest indexes that cover it (a shown sprite covers a line by its picture's rows, clear pixels included); each higher one is dropped on that line. Sprites draw in index order, later over earlier, and text over all. The `text` hook says what the limit did: `budget busiest=<most sprites on one line> dropped=<sprite rows not drawn>`. Shade 0 on blank ground shows nothing.

## Tests

`cargo test -p wb-cli --test it dmg::` (`crates/wb-cli/tests/it/dmg.rs`): the game checks with `--deny-warnings` and previews; a hit scores, a miss does not; five misses end it and Start plays again; the shipped script passes; Coil checks and previews, is driven headlessly through a steer, a meal, a growth, a death on the wall ring and a restart, and its bot eats within the first frames; a twelve-sprite line's panel counts (`busiest=12 dropped=2`, the game's own ink count `12`) are checked against hand-computed numbers; the compiled engines (`wasm`, `lir`) run it, asserted by `engine.used`, with the tree walker's state hash; Programs of the package's own place 10, 11 and 41 sprites and read the pixels of `shot`: the eleventh on a line is dropped, the lower index is the one kept, a hidden sprite is not counted, 40 is the most.

## Traps

- **A book link that names `mole.bench` (`reveal`, `edit`) is M002 under `snake.bench`, and the other way round** → both entries read `book/` here, so keep its links to `game`, the Controls and `game.seed`; a per-game book needs the games in folders of their own. (confirmed 2026-12-15)

- **`expect text=<program> has="<line>\n"` fails on the text's last line** → the final newline is not part of the text the run reads; keep a line you assert on off the end (the `budget` line is second for this). (confirmed 2026-12-15)
- **`wb bench check` says K006 after you edit the package** → run `wb package hash examples/dmg/packages/dmg`. (confirmed 2026-12-15)
- **`tileAt` gives `none` for a blank cell and for an off-screen cell alike** → check col and row bounds yourself to tell the field's edge from empty ground; a snake dies on the bounds, not on the `none`. (confirmed undefined)

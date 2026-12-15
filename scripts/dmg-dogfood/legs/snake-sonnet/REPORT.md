**Result:** the snake game passes `check.sh` on the second run (task script 16 ok, mine 25 ok). I looked at both screen shots and they are right. Nothing was left out.

Files are in `/Users/ben/git/workbench/scripts/dmg-dogfood/legs/snake-sonnet/`: `snake.bench`, `snake.wbrun`, and `playing-screen.html`, `playing-screen-image1.png`, `over-screen.html`, `over-screen-image1.png`.

## 1. Runs
- Run 1: errored. 16 x `A001 <name> is not defined here`, for `heading`, `wish`, `apple`, `dead`, `body`, `skin`, `face` and `score`, all used inside top-level fns. I moved the move and food code into lambdas in the builder (`.every`, plus `emit` and `.on(ate, …)`), and passed `Var` parameters into `steer`.
- Run 2: ok.
- Check runs: 1 errored, 1 ok. Other `wb` calls: 0 errored, 1 ok (`wb help run-verbs`).

## 2. How hard
2 of 5. The hardest part was learning that declared names exist only inside the builder chain, which shapes how the whole Program is factored.

## 3. Per component
- **DMG.md:** the step table, the frame order and the `expect text` format let me predict timing and write exact body assertions that passed first time. It misled me with "Names are written bare wherever one is wanted, and a lambda may name them too". It does not say that a top-level fn cannot, and "too" suggests names are widely visible.
- **Package source:** `text` and `advance` settled the order of press, frame, ttl, events and restart, and showed `value`, `tileAt` and `setTile`. It does not show how a builder name gets its scope.
- **Kit pages:** `shell.md` and `traps.md` were fine but mostly not about this kind of Program. `testing.md` was useful for `expect`.
- **wb messages:** A001 pointed at the right places. Its tip ("Declare it with `let`, `fn`…, or import it with `use`") misled, because the names were declared, in the Program. It should say that the name is a Program name, visible only in the chain, and can be passed as a `Var` or `Art` parameter.
- **wb run and verbs:** `control name=pad press=…`, `wait` and `expect text= has=` worked as described. `shot file=playing.png pane=screen` wrote `playing-screen.html` and `playing-screen-image1.png`. DMG.md says it writes a PNG, and `help run-verbs` and `testing.md` say a view is markup or `.svg`. None of them gives the real file names.

## 4. Guesses
No `GUESS:` lines remain. I had one, "a top-level fn may name `heading` and `wish` bare, as a lambda may". The checker disproved it and I removed it. A sentence in DMG.md on where names are visible would have settled it.

Unmarked assumptions that turned out right:
- `tileAt(…) == apple` compares `Art?` with a name.
- `emit(&out, ate)` may appear before `.on(ate, …)` in the chain.

## 5. Strains
- `STRAIN:` an enum for the heading kept in the world. A `.var` holds only an int, so I used four int constants.
- `STRAIN:` `steer` naming `heading` and `wish` itself. A top-level fn cannot see the Program's names, so every call hands them over.
- `STRAIN:` helper fns for moving and crashing. They cannot name the arts, vars or list, so the whole step is one long lambda.
- `STRAIN:` a list of (col, row) records. A `.list` holds only ints, so cells are `col + row * 20`, matching the package's private `cell`.

## 6. What I reached for first
- Helper fns `feed`, `crash` and `crawl` that used names globally. The checker answered with the 16 A001 findings.
- Nothing else from other libraries was written. The "lambdas cannot change their argument" note stopped me from trying mutation.

## 7. Design
- **State:** vars `score`, `dead`, `heading` and `wish`; list `body` of cell indices; snake and apple as background tiles, which also serve as the collision map. No sprites or sprite data.
- **What had no place:** enum or record values in the world, and a way to share helpers that use names.
- **Events:** one `ate` event, used mainly to keep the food code out of the move lambda. Things that go away are handled by `setTile(…, none)`.
- **Random:** `random(&out, n)` over a list of free cells.
- **Setup and restart:** `.tile` for the opening picture, `.begin` for the list, `restart = true` to start again. Restart was very pleasant.
- The opening snake is stated twice, as tiles and as list indices `[183, 184, 185]`, and the two can drift apart. Setting both in `.begin` would avoid that.
- **Which style:** I would rather write my own state and step. The game is essentially one step function, and a typed state (a `Heading` enum, a `[Point]` body) with ordinary helper fns would remove all four strains. Data with no lambdas could not express the movement and collision rules.

## 8. The test
`snake.wbrun` checks that:
- a reverse press is ignored;
- a turn and eating give `score=1`, a body of `[168 148 128 108]`, one apple and the score text;
- a second turn keeps the snake alive;
- hitting a wall gives `dead=1` and GAME OVER;
- `start` resets score, dead flag and body, and clears the message.

What I could not or did not assert:
- Where the new apple is, or that it is on a free cell. Only the count shows.
- Which art is at a given cell, so head against body is checked only by eye.
- Self-collision is not tested, since it needs a length of at least 5.

## 9. What I would change, most important first
1. Let top-level fns in the Program file name declared arts, vars, lists and events, or else say plainly in DMG.md that they cannot and show the `Var`/`Art` parameter pattern.
2. Give A001 a specific tip for a name that the chain declares.
3. Allow typed values in the world (enum vars, lists of a record), or let the Program bring its own state.
4. Add a tile-at-cell assertion to the `text` output, such as cells per art.
5. Correct the `shot` wording in DMG.md to give the files it really writes.

## 10. Counts
`snake.bench` is 128 lines, `snake.wbrun` 31. There are 0 `GUESS:` lines and 4 `STRAIN:` lines. Nothing was left out. I did not write a bot, which is optional.

---
Recorded by the main thread from the leg's transcript: tokens in (incl. cache) 554,517 / out 12,168; wall 94 s.

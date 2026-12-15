Leg `mole-sonnet`, task `mole`. `check.sh` printed "all passed" on its first run.

Files are in /Users/ben/git/workbench/scripts/dmg-dogfood/legs/mole-sonnet/: `mole.bench`, `mole.wbrun`, and `scratch-*` files (a probe script, a Python edit script, screen shots). I wrote nowhere else.

**1. Runs**

I ran the check script once.
- Run 1: `ok`. Check ok, acceptance 18 ok / 0 failed, my script 35 ok / 0 failed.

Counts:
- Check script: 0 errored, 1 ok.
- Other `wb` calls: 2 ok (`wb help run-verbs`, one `bench check`), 2 errored.
  - The first `bench check` had 19 findings: 18 A001 and 1 A056.
  - A `wb run` probe failed on an `expect` I wrote to fail, so it would print the state.

The message that misled me was A001: "`holeLeft` is not defined here. tip: Declare it with `let`, `fn` or another declaration, or import it with `use`." `holeLeft` was declared, by `.art(holeLeft, ...)`. The real cause is that arts, vars and events are in scope only inside the Program chain, not in top-level functions. Following the tip would have created a second, different thing. I passed the names into the helpers as `Art`, `Var` and `Event` parameters instead.

**2. How hard it was:** 2 of 5. The hardest part was learning where the declared names are visible. The rest worked on the first try.

**3. Per component**
- **`DMG.md`:** The step table, frame order and test verbs were enough to write the game. Two gaps:
  - "Names are written bare... a lambda may name them too" does not say that a top-level `fn` cannot.
  - It never shows how to write a number. It shows `value()` to read, and the dictionary forms only for `data` and `lists`.
  - It says `shot file=<name>.png pane=screen` gives "a PNG you can open". It wrote `<name>-screen.html` (117 bytes) plus `<name>-screen-image1.png`.
- **Package source:** `types.bench` confirmed which types I could import and that `vars` is a plain dictionary. `dmg.bench` showed that sprite index order is world order, and that restart builds a fresh world with `frame` 0 and keeps the buttons held. The held buttons matter so that `start` does not fire again, and `DMG.md` does not say it.
- **Kit pages:** The "Bench is not JavaScript" list helped (values copy, no top-level `var`, ranged types). `testing.md` says `shot` writes a view as `.svg`; for this screen it wrote `.html` and a PNG.
- **`wb` messages:** A056 was exact and gave the fix. A001 is described above.
- **`wb run` and its verbs:** Clear, and the failed `expect` showing the state was a useful probe. It cuts off after a few lines, and finding where the first mole appears is the only way to script a manual hit.

**4. Guesses**
- `GUESS: a number is written through vars, like a dictionary` (`next.vars[cursor] = to`). One line in `DMG.md` under "The world" would have settled it.

These I assumed but did not mark:
- Integer `/` works on `int` (`hole / 3`).
- Later sprites draw over earlier ones.
- Several `control name=pad` taps each count as a new press. I put a short wait between them anyway.

**5. Strains**
- `STRAIN: a helper cannot name the Program's arts and numbers, so each is passed in`. I wanted `fn whack(w)` to use `score`, `misses` and `missed` directly. It takes five parameters, and every call site repeats them.

Two more I should have marked and did not:
- Moles are addressed as sprite index `1 + hole`, which depends on the cursor being sprite 0. I wanted to name a group of sprites.
- The nine moles are pushed in `.begin` in a loop, because `.sprite` would need nine hand-written lines.

**6. What I reached for first**
- Helper functions that see the Program's names: A001.
- `let SPAWN_FRAMES: int` passed to `.every(frames:)`: A056, fixed with `int in 1...3600`.
- I did not try classes, argument mutation or callbacks. The copy-and-return pattern in `DMG.md` headed that off.

**7. The design**
- **State:** `score`, `misses` and `cursor` are vars. Each mole's up or down state is its sprite's `shown` and `ttl`. The holes are background tiles. There are no lists and no sprite data.
- **Wanted and missing:** named or grouped sprites (a grid of nine), and a game-over state or phase. I repeat `misses >= LAST_MISS` in six or seven places. A text step that only shows under a condition would also help; I return `""`.
- **Events:** `missed` is sent both by `expire` and by an empty whack, with one `.on` rule. This worked well.
- **Things that go away:** `ttl` with `.expire` fit exactly. A hit sets `shown = false` and `ttl = 0`.
- **Random, setup, restart:** `random(&next, 9)`, `.begin` and `restart = true` each did the job with no surprises. A spawn that picks an occupied hole is skipped.
- **Own state and step, or data only:** I would keep this design. Lambdas over a fixed world were less work than writing my own state and `step`. Data alone could not express the cursor limits or the bot.

**8. The test**

`mole.wbrun` covers these, using seed 7, where the first mole is in hole 0:
- A manual hit scores 1.
- Whacking the now-empty hole is one miss.
- Left alone, the game reaches 5 misses and shows GAME OVER with no moles.
- `a` then does nothing.
- `start` resets the game.
- The bot plays 30 s with no miss and a non-zero score.

It could not assert:
- A minimum bot score, since `has` is substring only and there is no numeric compare on a var that I found (the final shot shows 39).
- That no mole is up in the first half second (the acceptance script's job).
- Anything about the picture, which I checked by eye.

**9. What I would change**
1. Let top-level functions name the Program's arts, vars, events and lists. Failing that, have A001 say "declared by `.art`; only the Program's lambdas can name it, so pass it as an `Art` parameter", and say the same in `DMG.md`.
2. Show how to write a var, or add `setValue` / `add` functions beside `value`.
3. Offer grouped or named sprites, so index arithmetic is not needed.
4. Correct the `shot` output description in `DMG.md` and `testing.md`.
5. Say in `DMG.md` that a restart keeps the held buttons.

**10. Counts**
- `mole.bench` is 181 lines and `mole.wbrun` is 41.
- 1 `GUESS:` line and 1 `STRAIN:` line.
- Nothing in the task was left out. I did not run `wb preview` or write a Quick Start, which `shell.md` lists under "done" but the brief did not ask for.

---
Recorded by the main thread from the leg's transcript: tokens in (incl. cache) 732,178 / out 14,511; wall 146 s.

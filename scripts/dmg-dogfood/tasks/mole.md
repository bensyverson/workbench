# Task: whack-a-mole

Write a whack-a-mole game as one Program in `dmg`, with your own pictures.

- A grid of holes (9 is a good number). Moles come up in random holes, at random or regular times, and go down again by themselves after a while.
- The arrow buttons move a cursor over the holes; button `a` whacks the hole under it.
- A mole that is hit goes down and scores a point. Whacking an empty hole, or a mole that gets away by itself, is a miss.
- Five misses end the game: moles stop, `a` does nothing, and the screen says GAME OVER.
- `start` begins a new game once it is over.
- The score and the misses are shown on the screen.
- A bot plays it when its toggle is on.

**The contract the check script relies on** (besides your own script):
- the Program is `pub let game`, in a file named `mole.bench`;
- the numbers are declared as `score` and `misses`, both starting at 0;
- in the first half second of a game no mole is up (so an early whack is a miss);
- the screen's text says `GAME OVER` when the game is over, and not before;
- left alone, the game ends within 30 seconds.

**Your own script** (`mole.wbrun`, beside the Program) must show that a hit scores: the acceptance script cannot know where your moles come up.

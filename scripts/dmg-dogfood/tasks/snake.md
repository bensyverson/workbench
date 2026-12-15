# Task: snake

Write a snake game as one Program in `dmg`, with your own pictures.

- A snake moves over a grid of tiles, one cell at a time. The arrow buttons turn it; it cannot turn straight back on itself.
- Food appears on the grid. Eating it grows the snake by one, scores a point, and puts new food somewhere free.
- Running into a wall or into itself ends the game: the screen says GAME OVER.
- `start` begins a new game once it is over.
- The score is shown on the screen.

**The contract the check script relies on** (besides your own script):
- the Program is `pub let game`, in a file named `snake.bench`;
- the numbers are declared as `score` and `dead` (0 while playing, 1 once over), both 0 at the start of a game;
- the snake is at least 3 cells long at the start, moving right, near the middle row, with no food in its path on that row;
- it moves at least 4 times a second, so that left alone it hits the right wall within 10 seconds.

**Your own script** (`snake.wbrun`, beside the Program) must show at least a turn that keeps it alive and the growth or score from eating (arrange it any way you like, for example by where the food starts, or by a test seed).

# Task: a workshop status board

This is not a game. Write, as one Program in `dmg`, a status board for a workshop with four machines, shown on the small screen.

- Each machine has a name and a status on screen: OK or FAULT. Draw each however you like, with a picture if it helps.
- Every 5 seconds the next machine in order (first, second, third, fourth, first, …) faults; one already faulted stays faulted.
- A cursor marks one machine: `up` and `down` move it, wrapping around.
- `a` clears the fault of the marked machine only.
- The screen shows how long the board has been running, as minutes and seconds (`mm:ss`), and how many machines are faulted.

**The contract the check script relies on** (besides your own script):
- the Program is `pub let game`, in a file named `board.bench`;
- the numbers are declared as `selected` (0 to 3, the marked machine, 0 at first) and `faults` (how many machines are faulted now);
- the first fault happens 5 seconds after the start, then every 5 seconds;
- a faulted machine's text on screen includes `FAULT`.

**Your own script** (`board.wbrun`, beside the Program) should show a fault appearing, clearing the right machine, and the clock.

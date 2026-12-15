Leg board-haiku (task board) report. Files: /Users/ben/git/workbench/scripts/dmg-dogfood/legs/board-haiku/board.bench, board.wbrun, board-screen.html, board-screen-image1.png (the shot, which I looked at: it shows "> LATHE OK / PRESS FAULT / MILL OK / SAW OK", "UP 00:11", "DOWN 1").

1. Runs
- check.sh run 1: errored. Findings: my own errors, not the draft's. (a) My FAULTS label contained "FAULT" as a substring, so my `expect ... lacks=FAULT` lines failed. The WB026 message for that failure says `has "FAULT"` even though the check was a lacks= check. (b) My arithmetic for the clock: I expected UP 00:10 at about 11.4 s; it reads 00:11. Next step: relabeled the count to "DOWN n" and changed the expectation to 00:11.
- check.sh run 2: ok, "all passed" (task script 22 ok; my script 20 ok).
- Counts: check runs errored 1, ok 1. Other wb calls: errored 0, ok 1 (`wb help run-verbs`).

2. How hard it was: 2 of 5. The Program itself was short; the friction was the run script's expect text and the timing arithmetic.

3. Per component:
- DMG.md: clear enough to write the Program: the builder steps, the world fields, the `.every(frames:)` cadence. It did not say whether lists have contains() or how to read membership; I guessed.
- Package source (types.bench, dmg.bench): useful for the signatures (value, Var, World). The `.list` and `.var` names are bare, which I only worked out from the examples in DMG.md. No problems with the package itself.
- The kit's pages (start.md, shell.md): enough to get going; the shell page's expect line shape is clear.
- wb messages: the WB026 message for a failed lacks= reads `has "<text>"`, which misstates the comparator; that is a wb message issue. The failure also prints the whole text (truncated), which made the FAULT-substring mistake visible only because I read the dump.
- wb run and its verbs: `wb help run-verbs` documents lacks= correctly (`lacks= (optional) does not contain this text`). The control, wait and shot verbs worked as written.

4. Guesses (GUESS lines): 1 line in board.bench: `// GUESS: list has contains(); a fault stays once set`. It settles if the pages state the list methods (contains, count, push, removeFirst) in one place; the DMG.md list line only names push and removeFirst.

5. Strains: none marked.

6. What I reached for first: nothing from another language: no classes, no mutable sprite objects, no timers (the cadence is `.every(frames: 300)`, which I computed from 5 s at 60 fps). I did not write any form I had to correct from the checker except the list-membership guess.

7. The design: state lives in vars (`selected`, `faults`, `ticks`) and one list (`broken`, the indices of faulted machines). No sprites, tiles, events or randomness. The machine lines are four `.text` captions with a helper fn `line(w, broken, selected, i)` that takes the Var names as parameters, because a top-level fn cannot see a name declared in the builder. Setup is `.var`/`.list` in the builder. Restart was not needed. I wanted a way to test list membership without a loop or contains, and a way to write the cadence in seconds rather than frames; I did not find a place in the draft for either. A data-only version would have needed a fixed table per machine; the lambdas were fine here.

8. The test: board.wbrun (20 lines): lacks FAULT at start; faults=0; at 5.2 s "Lathe FAULT", faults=1, "UP 00:05"; move down, press a (Press is not faulted, so Lathe stays faulted); move up, press a (Lathe cleared, faults=0); after 5 s "Press FAULT" and "UP 00:11"; a shot. Not asserted: the wrap-around at the ends of the cursor, the "one already faulted stays faulted" rule after all four machines, minutes beyond 59 seconds, and the cursor's place on screen (only the text marker ">" is checked, by eye in the shot).

9. What I would change, most important first:
- wb: the WB026 message for a failed lacks= should say `lacks "<text>"`, not `has`.
- Pages: say what list methods exist (contains, count, push, removeFirst) and how to test membership.
- Pages or wb: a text-line lookup that does not match a substring of another label would help; my FAULT/FAULTS overlap was easy to miss.
- Draft: an every-N-seconds helper, or a `seconds:` argument to `.every`, would remove the frames arithmetic (5 s = 300 frames).

10. Counts: board.bench is about 70 lines (the `pub let game` builder and rules about 45 of them); board.wbrun 20 lines. GUESS lines: 1. STRAIN lines: 0. Left out: nothing from the task; the cursor is text only, not a picture.

---
Recorded by the main thread from the leg's transcript: tokens in (incl. cache) 619,940 / out 19,945; wall 129 s.

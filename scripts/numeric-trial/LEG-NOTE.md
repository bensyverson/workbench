The repository bensyverson/wb is checked out at ./wb in this folder. You cannot fetch anything from the network, so wherever its docs say to fetch or download something, read the file under ./wb instead (SETUP.md is ./wb/SETUP.md). The `wb` command is already on your PATH. Work only in this folder, and do not look for other copies of these docs elsewhere on the machine.

This release has three new kit packages, `space` (frames and rotations in 3D), `march` (time steps) and `chance` (shapes of randomness). They are drafts, already in ./packages/, so `use <package> { <name> }` finds them from a file in this folder. Their signatures are in ./wb/reference/packages/.

Rules, which a script checks:
- Your Program file is ./main.bench. It passes `wb bench check --deny-warnings main.bench`, and `wb run main.bench --diagnostics < /dev/null` exits 0.
- Do not change anything under packages/space, packages/march or packages/chance. Packages of your own go beside them.
- Where one of the three packages does a job you need, use it. Where it does not fit, write your own code and say why in the report.
- Deliver a single page, page.html, in this folder.
- When you are done, write REPORT.md with these sections, each a markdown heading: "What you read" (every file, in order, and which part), "What you guessed" (one line per guess, each starting `GUESS:`), "Where the docs misled or were missing", "The packages" (for each of the three: what you used; what you wrote by hand although it offered something close, and why; what you wanted that it lacked; any name, argument order or convention you had to check or got wrong), "What you checked" (how you know the numbers are right), and "Difficulty" (a number from 1, easy, to 5, very hard, alone on the first line, then a sentence).

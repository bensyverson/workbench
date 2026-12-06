# Workbench tasks: the rules and what to hand back

Each task asks you to write one workbench file in Bench: it puts several packages (already in your folder, under `packages/`) together into one workbench, per `WORKBENCH.md`. What you write, what the checker says about the parts you write, and your report are the data.

**The kit does not check a workbench file yet.** The Workbench builder's handles (`<part>.in.<port>`, `.out`, `.frame`) are a later piece of work, so nothing can tell you whether your wires, edges, renames or page are right. The check script tells you only that your file **parses**, that its `pub let <name> = Workbench()` exists, and that your other files check. It also prints the checker's findings on your file and does not count them, in two groups: **STAND-IN NOISE**, which every `<part>.in.<port>`, `.out`, `.frame`, `.part(<part>)` and bare part in a cell gives until the handles exist, and which says nothing about your file; and **OTHER FINDINGS**, which are real mistakes in your part `let`s (a misspelled step, a wrong field, a param's type), each with its tip. So **a passing script says almost nothing, and your report is the data**: what you wrote, what you expect the kit to accept or refuse, and where `WORKBENCH.md` misled you or left you guessing.

## The rules

1. **Use only what `LANGUAGE.md`, `MODULES.md` and `WORKBENCH.md` give you.** Where they don't say how to do something, choose the most natural spelling, and mark the line `// GUESS: <what you assumed>`.
2. **Where they force a shape you find awkward**, write it their way and mark the line `// STRAIN: <what you wanted to write instead, and why>`.
3. **No string may stand for a type, a name, a port, a field or a frame.** A string is for text a person reads, or data that is text (a title, a body of text to set).
4. **Write the file as `WORKBENCH.md` says a workbench file is written**, with the kit's `workbench` package, the task's packages and top-level `let`s for the parts and sliders. Don't invent a spelling `WORKBENCH.md` does not give for a part, a port, a frame or a wire; if you must, it is a GUESS.
5. **The packages in your folder exist already.** `use` them; don't write or change them.
6. **Frame tags do not parse yet.** Don't write `@`, `frame` declarations or `point<n>`. The task names each port's intended frame; write `.edge` as the file would need it, and say in a comment which frame each side is.
7. **Write only the one file your task names**, plus scratch files named `scratch-<anything>.bench` if you want them.

## How you work

Write your file, then run the check script your brief names on your folder, until it prints `all passed`. Count every run. The script runs `wb bench check` on every other `.bench` file of your folder and on yours. Parse errors (code `E…`) in your file fail it. The checker's other findings on your file (`A…`) are printed, split into stand-in noise and other findings, and do not fail it.

You may run the checker yourself: `wb bench check <file>`; `--json` gives each finding's code. **Check your parts as their own Programs** to see real mistakes: put the part `let`s, without the workbench, into a scratch file, `wb bench check` it, and `wb bench build` it (it runs the part's own `check` and `describe` hooks).

When a message misleads you, write down what it said and what you did, before you fix it. A passing script is not the finish: the whole task must be written, every part, wire, edge, slider and page cell it describes.

## What to hand back

The one file your task names, and your report as your final message, in exactly these sections:

1. **Runs:** how many times you ran the check script, and for each run one line: the number of parse errors, the number of checker findings printed, and what you did next.
2. **Misleading diagnostics:** for every message that sent you the wrong way or cost you a run: its code and text as printed, what you took it to mean, what was actually wrong, and what the message should have said.
3. **Fixes you wished the checker had offered:** each place you could see the repair but the message did not name it.
4. **Guesses:** each GUESS, what in the pages would have settled it, and, if you could test it on a part, whether the checker settled it.
5. **Strains:** each STRAIN.
6. **What you reached for first:** every spelling you wrote, or nearly wrote, from another language or framework (JavaScript, TypeScript, Swift, Rust, Python, a JavaScript builder library, a node-graph tool), which one, and what the checker said.
7. **Parts and handles:** how naming each part, reading its ports and frames (`<part>.in.<port>`, `.out`, `.frame`) and handing it to the workbench read, including a port per declared name and a package's own Program versus a chain you write.
8. **Wires:** how deciding what each wire carries felt: matching a record's shape both ways, renaming a field, setting a constant, a delayed wire and a loop, one output into several inputs, an input nothing feeds.
9. **Frames and edges:** how reasoning about units without tags felt, which edge you wrote and why that scale and offset, and anything the pages left you to guess.
10. **Params, clock and page:** sliders (one for two parts, one inside a chain), the clock, and the page tree.
11. **What you would change** in `WORKBENCH.md`, `MODULES.md` and `LANGUAGE.md`, most important first.
12. **Difficulty**, 1 (easy) to 5 (very hard), and one sentence why; then **Counts:** lines in each file you wrote, and the number of GUESS and STRAIN lines.
13. **`WORKBENCH.md`, rule by rule:** for each rule id (`[wb.…]`) you relied on or looked for, one line: `<id>: clear | misled | missing | unsure`, and for the last three, what you read, what you did and what would have helped. Then **what you expect the kit to say about your file**: for each place you are unsure the file is right, which diagnostic (by the code table's number and meaning) you expect, or `none`. This is the prediction the real check will later be compared with.

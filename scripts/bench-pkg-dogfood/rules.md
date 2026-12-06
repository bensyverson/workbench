# Package tasks: the rules and what to hand back

Each task asks you to define a workbench's language as a Bench module and to write Programs in it, in your folder, which is the package. What the checker accepts, what build time reports, what a play run shows, what you write and your report are the data.

## The rules

1. **Use only what `LANGUAGE.md` and `MODULES.md` give you.** Where they don't say how to do something, choose the most natural spelling, and mark the line `// GUESS: <what you assumed>`.
2. **Where they force a shape you find awkward**, write it their way and mark the line `// STRAIN: <what you wanted to write instead, and why>`.
3. **No string may stand for a type, a name a Program declares, or a field.** A string is for text a person reads, or data that is text.
4. **Give every top-level declaration full types**, as `LANGUAGE.md` requires, except a Program's `let`, which `MODULES.md` says needs none.
5. **The library code and data your task names exist already** in your folder. `use` them; don't write or change them.
6. **Write only the files your task names**, plus scratch files named `scratch-<anything>.bench` if you want them.

## How you work

Run the check script your brief names on your folder. It runs the real checker (`wb bench check`) on every `.bench` file in your folder; then it builds your Program and each `broken-*.bench` (`wb bench build`: every top-level `let` once, then each Program's `check` and `describe`). It passes when every file checks, your Program builds with no error, and each `broken-*.bench` is refused by the checker or reports at least one problem when built. Fix what it reports and run it again, until it prints `all passed` and exits 0. To see your Program's `init` and `step` run, play it: `wb bench play <file> --program <name>` prints the state hash after `init` and after each step, with its `text` and `out` fields; `wb bench play --help` shows how to feed it inputs from a log. Play is not part of the check script's pass, but report what it showed you. Count every run. When a message misleads you, write down what it said and what you did, before you fix it. A passing script is not the finish: the whole task must be written, every input, output, hook and check it describes.

## What to hand back

The files your task names, and your report as your final message, in exactly these sections:

1. **Runs:** how many times you ran the check script, and for each run one line: the number of findings and what you did next.
2. **Misleading diagnostics:** for every message that sent you the wrong way or cost you a run: its code and text as printed, what you took it to mean, what was actually wrong, and what the message should have said.
3. **Fixes you wished the checker had offered:** each place you could see the repair but the message did not name it.
4. **Guesses:** each GUESS, what in the pages would have settled it, and whether the checker or the build settled it later.
5. **Strains:** each STRAIN.
6. **What you reached for first:** every spelling you wrote, or nearly wrote, from another language or framework (JavaScript, TypeScript, Swift, Rust, Python, a JavaScript builder library …), which one, and what the checker said.
7. **The builder:** how deciding each field's form (once, optional, repeated, named) felt, and whether the Program read the way you expected once written.
8. **Build time and run time:** where you were unsure what runs when, or what a lambda may use.
9. **Ports and state:** how matching the task's inputs and outputs to `step`'s parameters and `out` fields felt.
10. **Packages, files and data:** how `use`, `pub`/`export`, `file` declarations and names read from data felt.
11. **What you would change** in `MODULES.md` and `LANGUAGE.md`, most important first.
12. **Difficulty**, 1 (easy) to 5 (very hard), and one sentence why; then **Counts:** lines in each file you wrote, and the number of GUESS and STRAIN lines.

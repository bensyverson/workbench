# dmg tasks: the rules and what to hand back

Each task asks you to write one Program in Bench with `dmg`, a package that is only a draft: a small screen run by rules. The Program runs for real under `wb`: `check.sh` checks it and plays it. What you write, what the checks say, what you guessed and your report are the data.

## The rules

1. **Use only what the pages give you** (your reading list). Where they don't say how to do something, choose the most natural spelling and mark the line `// GUESS: <what you assumed>`.
2. **Where they force a shape you find awkward**, write it their way and mark the line `// STRAIN: <what you wanted to write instead, and why>`.
3. **No string may stand for a type, a name or a field.** A string is for text a person reads, or data that is text.
4. **No JavaScript and no custom view.** The package draws the screen.
5. **Placeholders in the pages' snippets, like `<field>` and `<name>`, are filled from your task**, never copied.
6. **Don't change the package, the check script or the task's script.** If one seems wrong, say so in your report.
7. **Write only** your task's Program (`<task>.bench`), your script (`<task>.wbrun`), files named `scratch-<anything>` and images your script shoots.
8. **Your script has at least 3 `expect` lines**, and each must be able to fail: a script that would pass for a broken game is a finding.

## How you work

Write your Program and script, then run the check script your brief names on your folder, until it prints `all passed`, or a finding is the draft's fault (say which). Count every run, and for each its outcome: `errored` (it printed a finding or a failed command) or `ok`. Also count your other `wb` calls, errored and ok.

When a message misleads you, write down what it said and what you did, before you fix it. A passing check is not the finish: the whole task must be written. Look at your screen (`shot`) before you call it done. You may leave a part out only if you say which and why.

## What to hand back

Your files, and your report as your final message, in exactly these sections:

1. **Runs:** how many times you ran the check script; for each run one line: `errored` or `ok`, the findings, what you did next. Then the counts: check runs errored and ok; other `wb` calls errored and ok.
2. **How hard it was**, 1 (easy) to 5 (very hard), and the hardest part, in a sentence or two.
3. **Per component, what helped and what misled you**, one short paragraph each: `DMG.md`, the package source, the kit's pages, `wb`'s messages, `wb run` and its verbs.
4. **Guesses:** every `GUESS:` line, each `GUESS: <what you assumed>`, then what in the pages would have settled it.
5. **Strains:** every `STRAIN:` line, each `STRAIN: <what you wanted to write, and why>`.
6. **What you reached for first:** every spelling you wrote or nearly wrote from another language or game library (classes, mutation of the argument, timers, sprite objects, callbacks), and what the checker said.
7. **The design:** where did your state live (vars, lists, sprites, sprite data, tiles)? What did you want that the draft has no place for? How did you handle events, things that go away, random choices, setting up the start and starting again? Would you rather the game were written as your own state and step, or only as data with no lambdas? Why?
8. **The test:** your `wb run` script, and what you could not assert with it.
9. **What you would change** in the draft and in the pages, most important first.
10. **Counts:** lines in your Program, number of `GUESS:` and `STRAIN:` lines, and anything left out.

The main thread records tokens and wall time per leg; you cannot see them, so don't estimate them.

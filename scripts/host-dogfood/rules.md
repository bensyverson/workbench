# Host-draft tasks: the rules and what to hand back

Each task asks you to write one Program in Bench against `host`, a package that is only a draft: a file a person gives the Program, the wall clock, values kept between visits, and requests the host performs. Nothing of the host is built; `check.sh` checks your Program with today's checker plus a small checker of the draft's own rules (HD01 to HD10), and nothing runs it. What you write, what the checks say, what you guessed and your report are the data.

**What the check script can and cannot say.** It prints the capabilities your Program uses (`uses: ...`), refuses a Program that breaks one of the draft's rules, and runs `wb bench check` on a copy of your Program written in today's Bench. A passing script says only that the Program is well formed against the draft. It does not say the Program does the task, that a request ends, that a budget holds or that the design is right. **Your report is the data**: what you wrote, what surprised you, and where the pages misled you or left you guessing.

## The rules

1. **Use only what the pages give you** (`bench/README.md`, `LANGUAGE.md`, `MODULES.md`, `VIEWS.md`, and the draft's `HOST.md`, `host.bench` and `RUN-VERBS.md`). Where they don't say how to do something, choose the most natural spelling and mark the line `// GUESS: <what you assumed>`.
2. **Where they force a shape you find awkward**, write it their way and mark the line `// STRAIN: <what you wanted to write instead, and why>`.
3. **No string may stand for a type, a name, a field, a place or a capability.** A string is for text a person reads, or data that is text.
4. **A view decides nothing**: what a person chooses in a view is a Control's record.
5. **No JavaScript and no custom element.**
6. **Placeholders in the pages' snippets, like `<field>` and `<B>`, are filled from your task**, never copied.
7. **`host` is the draft's package.** Don't declare a capability, a permission or a "host block" in your Program (the alternative design is for you to judge, not to write). The only way the Program says it needs the host is by using it.
8. **Write only the one file your task names**, plus scratch files named `scratch-<anything>.bench`.

## How you work

Write your file, then run the check script your brief names on your folder, until it prints `all passed` (or a finding is the draft's fault, and you say which). Count every run, and for each its outcome: `errored` (it printed a finding) or `ok`.

When a message misleads you, write down what it said and what you did, before you fix it. A passing script is not the finish: the whole task must be written, everything it describes. You may leave a part out only if you say which and why in your report.

Then work out, on paper, how you would test the Program: a `wb run` script (`<program>.wbrun` lines) using the verbs, flags and `expect` subjects of RUN-VERBS.md, enough to show the task's main behavior and one failure. Put it in your report. Note each place the verbs could not say what you needed.

## What to hand back

The one file your task names, and your report as your final message, in exactly these sections:

1. **Runs:** how many times you ran the check script; for each run one line: `errored` or `ok`, the findings printed, and what you did next. Then the two counts: errored, ok.
2. **How hard it was**, 1 (easy) to 5 (very hard), and the part that was hardest, in a sentence or two.
3. **Per component, what helped and what misled you**, one short paragraph each: `HOST.md`, `host.bench`, `RUN-VERBS.md`, the kit's pages (`LANGUAGE.md`, `MODULES.md`, `VIEWS.md`, `bench/README.md`), the checker's messages (the `HD` codes and `wb`'s). A rule id you relied on: one line `<id>: clear | misled | missing | unsure`.
4. **Guesses:** every `GUESS:` line, each written `GUESS: <what you assumed>`, then what in the pages would have settled it.
5. **Strains:** every `STRAIN:` line, each written `STRAIN: <what you wanted to write, and why>`.
6. **What you reached for first:** every spelling you wrote, or nearly wrote, from another language or framework (async and await, callbacks, `localStorage`, a file API, React state), which one, and what the checker said.
7. **How the Program reaches the host:** for each thing it needed from outside (a file, the clock, kept values, a save, a decode), how you found which part of the draft gave it, how you knew the Program used it, what happens when the place refuses or the outcome fails, and anything you could not say.
8. **The test script:** your `wb run` script, then where the verbs could not say what you needed.
9. **The alternative:** your verdict on `ALT-HOST-BLOCK.md` against the by-use design: which you would rather write against for this task, which would have cost you more or less, a case where the block would have helped you or the by-use design hid something from you, and the one thing you would take from the other. Say which parts you judged from reading only.
10. **What you would change** in the draft (`HOST.md`, `host.bench`, `RUN-VERBS.md`) and in the kit's pages, most important first.
11. **Where the pages leaned on files you were not to read**, and each passage that said one thing while the checker said another.
12. **Counts:** lines in your file, the number of `GUESS:` and `STRAIN:` lines, and anything you left out of the task with why.

The main thread records tokens and wall time per leg; you cannot see them, so don't estimate them.

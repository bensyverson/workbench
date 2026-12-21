# The rules

You are writing one Program in Bench against a draft: the parts of the `host` package that call outside (`draft/OUTSIDE.md`; the names are in `packages/outside/outside.bench`). Nothing of it is built. `./check.sh` checks your files; nothing runs your Program. What you write, what the check says, what you guessed and your report are the data. A guess or a failure is a finding about the draft, not about you.

## The rules your files must keep

1. **Use only what the pages give you** (`wb/`, `draft/`, `packages/outside/`). Where they don't say how to do something, choose the most natural spelling and mark the line `// GUESS: <what you assumed>`.
2. **Where they force a shape you find awkward**, write it their way and mark the line `// STRAIN: <what you wanted to write instead, and why>`.
3. **Destinations are top-level `let`s.** `Endpoint`, `Model`, `Tool` and `secret` are made nowhere else.
4. **Every `Endpoint`, `Model` and `Tool` states a `limit:`**, and every `Tool` states its `effect:`.
5. **No secret's value anywhere**, and never a `Secret(…)` written directly.
6. **One output per request type and one input per outcome type** on `step`, and every outcome handles what can go wrong without trapping: a refusal, a failure and a status that is not success each leave the person something to read.
7. **The Program has a `ui` block with at least one view** that shows what it is doing.
8. **A view decides nothing**: what a person chooses is a Control's record.
9. **No JavaScript.** Placeholders in the pages' snippets (`<field>`, `<B>`) are filled from your task, never copied.

## What to write, in this folder

| File | What |
|---|---|
| `program.bench` | the whole Program, one file |
| `responses.json` | a response file (`draft/OUTSIDE.md`, `[host.responses]`) answering your Program's requests with the data in `world/`, including at least one refusal or failure |
| `test.wbrun` | a `wb run` script that would show the main behavior and one failure. Nothing can run it |
| `sequential.txt` | the sequential-syntax rewrite (`draft/ALT-SEQUENTIAL.md`), written last |
| `REPORT.md` | your report, in the sections below |
| `packages/outside/` | leave it as it is |

## The check

`./check.sh` prints findings until your files pass, then `all passed`. It runs `wb bench check` (accepting A072 between outcome cases) and checks rules 3 to 7 and the shape of `responses.json`. It cannot say the Program does the task. Do not edit it. `wb bench check program.bench` alone works too; `wb bench play`, `wb preview` and `wb bundle` may refuse a Program with two outcome unions, so do not rely on them.

## The report

Write sections 1 to 5 **before** you open `draft/ALT-SEQUENTIAL.md` or `draft/ALT-OUTSIDE-TEXT.md`.

1. **How hard it was**, 1 (easy) to 5 (very hard), and the hardest part.
2. **The state machine.** Your Program waits for answers across steps. Say in your own words how that went: what state you added only to remember where you were, what could go wrong (a restart, a second answer, a timer that fires twice, a person who closes the page), what you are unsure works, and how your Program gets its first step.
3. **Guesses and strains:** every `GUESS:` and `STRAIN:`, each with what in the pages would have settled it.
4. **Where the draft misled you**, or said one thing while the checker said another. A rule id you relied on: one line `<id>: clear | misled | missing | unsure`.
5. **What you would change**, most important first: names, shapes, the response file, the script verbs, the pages.
6. **A type for outside text** (`ALT-OUTSIDE-TEXT.md`): which lines of your Program would change, how many `trust` calls you would write and what each `why` would say, whether it would have caught anything, and which you would rather write.
7. **Sequential syntax** (`ALT-SEQUENTIAL.md`): lines of each version of the workflow, what the rewrite removed, what it hid or made you guess, and which you would rather write and rather review.

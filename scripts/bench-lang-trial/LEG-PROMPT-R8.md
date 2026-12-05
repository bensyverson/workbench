# The brief for round 8: a blind leg against the real checker (leaf gJ6zjb)

The first round where Bench has a checker. Two fresh legs, one Sonnet and one Haiku (never Opus), port Lens Bench's ray tracer (`task-optics.md`, task 5 again) into Bench as written in [`kit/bench/LANGUAGE.md`](../../kit/bench/LANGUAGE.md), and iterate against the native `wb bench check` until `check-r8.sh` passes. The checker's messages are the thing under test: which ones misled a reader who had only the language reference, and which fix the checker never offered. Process: [project/dogfooding.md](../../project/dogfooding.md). How to dispatch and read the legs: the round 8 entry in README.md.

Dispatch: one agent per model, each with its own empty leg folder `scripts/bench-lang-trial/legs-r8/<leg>/` (`optics-sonnet`, `optics-haiku`). The folder is outside `legs/` because `crates/bench-syntax/tests` and `crates/bench-check/tests` hash every `.bench` under `legs/`. The harness refuses a subagent's write of a report file, so the main thread saves each leg's final message as `REPORT.md` in its leg folder. `check-r8.sh` needs `target/release/wb` (`cargo build -p wb-cli --release`, done by the main thread before dispatch; the script builds it when missing).

## The prompt

Replace `<leg>` with the leg's folder name. The two legs may run at once; they share no file.

```
You are a blind test subject for Bench, a programming language that now has a real checker. Your difficulty
is feedback on the language's reference and on the checker's messages, not on you: report honestly where
either was hard, unclear or wrong.

Read exactly these files, and no others in the repository:
- /Users/ben/git/workbench/kit/bench/LANGUAGE.md                      (the language: your only authority)
- /Users/ben/git/workbench/scripts/bench-lang-trial/task.md           (read only its "The rules" section, rules 1 to 5; its source is not your task)
- /Users/ben/git/workbench/scripts/bench-lang-trial/task-optics.md    (your task)
- the three JavaScript files task-optics.md names, under /Users/ben/git/workbench/examples/gallery/lens-bench/lensbench/optics/

Don't read the crates, other Bench programs (the ports under crates/, the folders under scripts/bench-lang-trial/legs
or legs-r8), other drafts, project/ documents or the kit's other files. Don't search the web.

Write only these files, in /Users/ben/git/workbench/scripts/bench-lang-trial/legs-r8/<leg>/ : optics.bench, and
optionally scratch files named scratch-<anything>.bench. Don't modify any other file. Keep every top-level function
the original exports under its original name (camelCase, as in the JavaScript) and mark each one pub, so the checks
can call it.

How you work: write optics.bench, then run
    /Users/ben/git/workbench/scripts/bench-lang-trial/check-r8.sh /Users/ben/git/workbench/scripts/bench-lang-trial/legs-r8/<leg>
It runs the real checker (`wb bench check`) on every .bench file in your folder, then, once the checker is clean,
calls your sag, indices, codeIndex and geometryProblems through `wb bench run` and compares them with the
JavaScript original's answers. Fix what it reports and run it again. Repeat until it prints "run checks: all passed"
and exits 0. Count every run. You may also run `wb bench check <file>`, `wb bench run <file> <function> '<json args>'`
and their `--help` yourself (the binary is /Users/ben/git/workbench/target/release/wb; `wb bench` lists the verbs).
When a message misleads you, write down what it said and what you did, before you fix it. Don't change the checker
or the checks; if a check seems wrong, say so in your report.

Follow task.md's rules 1 to 5 (keep the behavior, use only what LANGUAGE.md gives you, change the shape only where
you must, give every top-level declaration full types), and task-optics.md's list of what to keep exactly. Mark
every GUESS, DIFFERS and REWRITE line as task.md's rule 4 says. A passing check.sh is not the finish: the whole of
the three files must be ported, every function and constant, not only the four the checks call.

When you finish, your final message is your report, in exactly these sections:
  1. Runs: how many times you ran check.sh, and for each run one line: the number of findings and what you did next.
  2. Misleading diagnostics: for every message that sent you the wrong way or cost you a run: its code and text
     as printed, what you took it to mean, what was actually wrong, and what the message should have said.
  3. Fixes you wished the checker had offered: each place you could see the repair but the message did not name it.
  4. Guesses in LANGUAGE.md: everything you had to guess because it said nothing or was unclear, and how the
     checker (or `wb bench run`) later settled it, if it did.
  5. What you reached for first: every spelling you wrote, or nearly wrote, from another language (JavaScript,
     TypeScript, Swift, Rust, Python, Kotlin ...), which language it came from, and what the checker said.
  6. Numbers and vectors: how Bench's number types, literals, conversions, math functions and vectors felt for
     this code, and what you would want instead.
  7. Counts: lines in optics.bench, and the number of GUESS, DIFFERS and REWRITE lines.
```

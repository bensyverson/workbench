# Module tasks: the rules and what to hand back

Each module task asks you to define a workbench's language as a Bench module, and to write one Program in it. Nothing parses or runs: what you write and your report are the data. Your task file describes the workbench in words; there is no source code to port.

## The rules

1. **Use only what `bench.md` and `modules.md` give you.** Where they don't say how to do something, choose the most natural spelling, and mark the line `// GUESS: <what you assumed>`.
2. **Where they force a shape you find awkward**, write it their way and mark the line `// STRAIN: <what you wanted to write instead, and why>`.
3. **No string may stand for a type, a name a Program declares, or a field.** A string is for text a person reads, or data that is text.
4. **Give every top-level declaration full types**, as `bench.md` requires, except a Program's `let`, which `modules.md` says needs none.
5. **Library functions your task names exist already** in the files it names, with the signatures it gives. `use` them; don't write them.
6. Write only the files your brief names. Run `bash /Users/ben/git/workbench/scripts/bench-lang-trial/check-modules.sh <out>` when you finish, and fix what it flags, or say in your report why not.

## What to hand back

The files your brief names, and your report as your final message, with these sections:

1. **Difficulty**, 1 (easy) to 5 (very hard), and one sentence why.
2. **Guesses:** each GUESS, and what in the pages would have settled it.
3. **Strains:** each STRAIN.
4. **Where the pages misled you:** a sentence that said one thing and turned out to mean another, or that you read wrong first.
5. **What you reached for first:** every place you first wrote, or nearly wrote, a spelling from another language or framework (JavaScript, TypeScript, Swift, Rust, Python, a JavaScript builder library …), which one, and whether the pages accepted it.
6. **The builder:** how deciding each field's form (once, optional, repeated, named) felt, and whether the Program read the way you expected once written.
7. **Build time and run time:** where you were unsure what runs when, or what a lambda may use.
8. **Ports and state:** how matching the task's inputs and outputs to `step`'s parameters and `out` fields felt.
9. **What you would change** in `modules.md`, most important first.

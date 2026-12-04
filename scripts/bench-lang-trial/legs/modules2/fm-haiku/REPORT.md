# Report: FM synth module, Haiku (modules round 2)

Saved by the main thread from the leg's final message (condensed). check-modules.sh: no flags; GUESS 8, STRAIN 2. Also wrote graph.bench (read "a file of your own module" as its to write). Left the patch copies out of the state, following modules.md over the task.

1. **Difficulty: 3.** Builder forms and the step-with-name rule clear; time went on the state, turning a plain f64 into a ranged place, and the optional velocity curve.
2. **Guesses:** graph.bench and fm.bench `use` each other (a file cycle); `pub name OpName` exports a name; the "usual" settings as field defaults; a `pub builder` naming private record types; `((f64 in 0...1) -> f64)?`; `voice: [Voice] max 16` in a record and `[Voice]()` as its empty value; `param(1.0, in: 0.0...2.0)` with decimals so it is `Param<f64>`; wrote `order` in full since the brief reads both ways.
3. **Strains:** the curve returns a plain f64 into a ranged `Voice.velocity`, so `loud.clamped()`: noise a reader can't tell from a bug. Wanted `p.note.map((n) => n.number).max()`, used a loop, unsure a list of ranged numbers gives a usable `int` list.
4. **Misled:** `max` has two spellings: `[<T> max <n>]` (bench.md, inside a type) and `<f>: [<T>] max <n>` (modules.md, after a builder type); which does a record field take? The brief and the pages disagree on copies in the state. Exporting a name is not said.
5. **Reached for first:** Rust's `x!` (used `== none`); `[]` in a record (wrote `[Voice]()`).
6. **The builder:** easy; `operator: [OpName: Operator] max 8`, `carrier: [OpName] min 1` read as expected; epiano reads as the brief describes.
7. **Build time and run time:** took top-level `param(...)` as built once; took check's lambdas as able to read `p`; a lambda in graph.bench reads a `var` (taken as allowed, not stated).
8. **Ports and state:** simple. What an `out` field holds before the first step, and whether `init` must set it, unstated.
9. **Change:** unify the `max` spelling across bench.md and modules.md; how a name is exported and whether two files may `use` each other; ranged types in function types, and whether a lambda's result must go through `clamped()`; the empty value of a bounded list; an `out` field before the first step; one rule on state copies for views.

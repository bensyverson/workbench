# Report: FM synth module, Sonnet (modules round 2)

Saved by the main thread from the leg's final message (condensed). check-modules.sh: no flags; GUESS 3, STRAIN 1. Did not write graph.bench (the task says it exists).

1. **Difficulty: 2.** The builder table maps almost one to one onto the task; the hooks are plain Bench. Friction at edges: ranges in function types, `.clamped()` inference, and the state-copy contradiction.
2. **Guesses:** `((f64 in 0...1) -> f64 in 0...1)?` (ranges inside a function type); `voices: [Voice max 16] = []` as a capped-list default and `State()` in init (the pages allow `<Rec>()` only "from a library"); `.clamped()` taking its range from a lambda's return type. Guessed but unmarked: `int in … = <default>`; `site(p.operator[name])` with a loop key; `[Voice max 16]` as a record field; a pattern field `note` shadowing.
3. **Strains:** the task says the state keeps a copy of the patch for the views; modules.md says views get `p`. Followed modules.md. (The task contradicts the reference: the main thread's fault.)
4. **Misled:** forward names in record fields (`envelope: body`) worked but unconfirmed; whether a name kind may be keyed by several map fields or none; a required record field whose record has defaults.
5. **Reached for first:** `p.operator.map(…)` on a map (used `.keys`); `guard let` (used `!= none`).
6. **The builder:** easy, the table's rows mirror the task's phrases. `.note(note: 60, …)` repeats the field name as a label. A top-level `let` felt like the only route for a lambda to capture a param.
7. **Build time and run time:** the lambda rule is exact. Unsure whether check's own lambdas may close over `p`.
8. **Ports and state:** direct. Unclear: an `out` field with a default also set by `State()`; ranges in port records under shape matching; "voices sounding" undefined; `while count >= voices { removeFirst() }` needs `voices >= 1` to rule out a trap.
9. **Change:** (1) ranges in function types and how `.clamped()` finds its target in a lambda; (2) the state-copy contradiction; (3) a name kind keyed by several fields or none; (4) a builder record mixing defaulted and required fields, and a ranged int with a default; (5) `State()` and `[T max n] = []` for local records; (6) which hook lambdas may close over `p`.

# Report: langplay module, Sonnet (modules round 1)

Saved by the main thread from the leg's final message. check-modules.sh: one flag (`.language("lisp")`: a language id is data from languages.json, left); GUESS 8, STRAIN 4.

1. **Difficulty: 3.** The builder and Program were easy. Ordering the six inputs across kinds, the hook block's shape, and building an initial State when `Analysis` can't be constructed by hand took real guessing.

2. **Guesses**
- `use "analyze.bench" {…}` takes a bare file name.
- A ranged type may take a default (`int in 1...24 = 24`).
- A ranged int is accepted where a plain `int` is expected (`depth: p.depth`): say ranges are subtypes.
- `analyze` accepts empty strings: called once in `blankState` only to get an `Analysis` value for `State`. Say how to start a State holding a library record, or allow optional or defaulted records.
- `roundHalfUp` for "round it" (task ambiguity). A nan depth is ignored (unstated).
- The six hooks are written inside `pub language` with bodies, calling top-level helpers; the page shows only signatures.
- One union port `input: [Input] max 40`, cases `source`, `grammar`, `pick`, `select`, `depth`, `simplify`. "Delivered as one list in the order they were sent" is ambiguous: one list across all cases, or per case?
- Binding several fields in a pattern, `.pick(language, example)`, by field name: not stated.
- `Report`, `Site`, `site(…)`, `Clock`, `Time`, `Level` in scope without a `use`: assumed.

3. **Strains**
- The language id is a String checked against the data file. Wanted a kind of name filled from a file, so a typo is a type error.
- `Problem.severity` and `evalState` are Strings compared and matched; wanted enums (the library fixed them).
- Six event inputs, each with its own max (8, 8, 4, 8, 8, 4), ordered across all six: used one union port with max 40, which loses the per-kind limits.

4. **Where the pages misled**
- "One event input per case … delivered as one list" could mean per-case lists.
- The language block lists signatures, but check and describe are also described as standalone `fn`s: where does the body go?
- "A builder value is the only record that may hold a function" gave no hint about holding library records like `Analysis` in State.

5. **Reached for first:** `if let`/`guard let` (recalled the refusal); `Math.round`; `switch` or enums for severity and evalState; a TypeScript `interface` for Query; `+=` on a map entry and `throw` (not needed); a builder-library `.language(id)` returning a typed id.

6. **The builder:** easy. Every field at most once via a default, each a single value: `.language("lisp").example(1).depth(12).simplify(false)` reads as expected. The ranged `depth` with its literal check was pleasant. `.language(…)` next to the `language` block keyword is slightly odd.

7. **Build time and run time:** mostly sure. Unsure whether helpers that read the file constant are fine at run time (assumed yes). No lambdas in the Program.

8. **Ports and state:** the eight value outputs map cleanly onto `out` fields, but are copied from `analysis` after each `analyze` (duplication). Event inputs were the hard part. Unclear whether a union port's parameter name matters. `depth` as a float needed nan and range guards before `int()`.

9. **What to change**, most important first
- Whether a union port is one ordered list across cases, and how a per-case `max` is written.
- A worked `language` block with bodies, or say the hooks are named top-level functions.
- How to initialize a State holding a library record you can't construct.
- A `name`-like kind (or checked enum) whose values come from a data file.
- Ranges are subtypes of their base types; show a ranged default.
- Which kit names (`Report`, `Site`, `site`, `Clock`, `Time`, `Rng`, `Level`) are in scope without `use`.
- How a union pattern binds several fields.

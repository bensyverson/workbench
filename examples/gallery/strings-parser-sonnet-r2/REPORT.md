# Report

## Difficulty
2. The idioms page covers nearly everything needed. The only real design pressure was the 372-call depth budget, which forced an explicit-stack parser.

## What I built
The `run` lambda is `(src) => runSrc(src)` in `workbench.js`, with top-level helpers. `lex` turns the code units into a token list (kind, number, start, end, line, column). The tokens include newline, `;`, bad characters (one or two units) and an end token placed at the end of the input. `parse` is iterative: a state machine with an operator stack and an operand stack, using precedence climbing with neg at precedence 3 and `^` right-associative at 4. It pushes nodes into one arena list of flat records (`kind, a, b, val, name`), children before parents. `evalAll` walks the arena once in index order, with `names`/`bound` as parallel lists. It returns the failing node's index, and `runSrc` builds the message from it. No recursion anywhere, so depth cost is constant.

## What I guessed
- Number literals are built as digits accumulated into an integer divided by `10 ** fractionDigits`. This is exact for ordinary literals but may differ from JavaScript's `Number()` by an ulp for very long literals (more than 15 digits). No string-to-number intrinsic exists.
- The wording of the syntax-error messages (`unexpected end of input`, `unexpected newline`, `unexpected <token text>`, `unexpected character <char>`) is my own choice; the task only fixes the stray-character case.
- `x ** y` is assumed to behave as JavaScript's `**`.
- I assumed an early `return` inside a loop in a helper is accepted. It was.

## Where the docs or rules misled me
- lambdas.md says a slot "accepts an arrow written in place, the name of a top-level helper, or the arrow's source". Passing `.run(run)` where `run` was a `function run(){}` declaration gave B007 "a function expression is not a Runtime Lambda". I wrapped it as `(src) => runSrc(src)`. I did not test whether `const runSrc = (src) => …` passed by name works. The page is unclear about it.

## Where the kit stopped me
No N015 trap and no L-code stopped me. Recursion depth (372) was avoided by design rather than hit, so I do not know how the checker's deepest inputs fare against the budget beyond the checker's pass. Style limits I worked around, none blocking: no `??` in a `while` test (helpers `at`, `kindAt`, `topOp` return defaults), and empty lists typed by a throwaway push/pop (`[0]` then `pop()`) in `parse` and `runSrc`.

## Kit gaps
None blocking. A string-to-number intrinsic would give exact literals.

## Checker runs
4. Run 1: B007 (function declaration passed to `.run`). Run 2: the same B007; my `sed` fix had failed. Run 3: only ST180 (no REPORT.md); the code passed, with the note "checked 142 sources". Run 4, after writing this report: see the final reply.

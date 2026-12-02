# REPORT

## Difficulty

3 of 5. The parser, evaluator and package fit the kit well once the parsing was put in a trusted runtime module. The costs were Bench and the CPU tier both having no strings, and a capacity check that failed at the declared 4000 and passed at 4096 with no message saying why.

## What I built

`langplay`, a Dialect package with a `workbench.js` beside it.

- **Grammar as data.** A calculator language (`let`, `fn`, `+ - * / ^`, unary `-`, `sqrt`/`min`/`max`) is defined by a PEG grammar in the notation `task.md` fixes. That grammar is the starting text of the `grammar` Control.
- **Interpreter.** `peg.js` reads grammar text at run time into rules. It checks undefined rules, unclosed literals and classes, duplicate rules, left recursion and repeats of something that can match nothing. It then runs the rules over the source with a packrat memo, a step budget and the farthest-failure rule. Failures inside `!` and `&` are not counted.
- **Tree and evaluation.** `analyze.js` lists the tree. `calc.js` evaluates it by rule name.
- **Package contents.** Dialect, Grammar, UI, runtime, four views and one example (`examples/calculator.js`).
- **Ports.** The Event inputs are `source` and `grammar`. The value outputs are `parsed`, `ok`, `value`, `errorLine`, `errorColumn` and `grammarOk`.

**How a person uses it.** The page shows a native source textarea and a native grammar textarea in one `render` view (`editors`), each bound to its text Control. Under the source box, a line shows the parse error with a caret under the column.

- Editing the source re-parses at once and updates the tree, the result and the errors.
- Editing a rule in the grammar box changes what parses. Remove the `^` rule and `2^3` stops parsing.
- A broken grammar does not stop the part. The Errors panel names the lines, `grammarOk` is false, and parsing resumes when the text is good again.

The three panels are `tree`, `result` and `problems`. The tree view collapses single-child chains (`Expr > Sum > Term > ...`) and hides nodes that are only blanks.

## Where Bench stopped me

I wrote throwaway Programs with a Bench slot `probe(str) -> f64` and ran `./check.sh` on them. The kit refused these:

- `(s) => s.length` gave **L002** "str has no member 'length'" (fix: "str has no members").
- `s.charCodeAt(0)` gave **L002** "str has no member 'charCodeAt'".
- `s[0]` gave **L009** "A dynamic property name cannot be checked".
- `const xs = []; xs.push(1)` gave **L012** "An empty array literal has no item type, and a list filled at run time is the CPU tier's" and a second **L012** "push is lowered as a statement only".
- `while (i < 3)` gave **S101** "A while loop has no bound the compiler can check".
- `s === "ab" ? 1 : 0` was accepted. So Bench can compare whole strings but cannot look inside one.

So a parser cannot be written in Bench: it cannot see characters, grow a tree or memo table, or recurse. I did not try a counted `for` over a list in Bench, because a string is not a list. I did not try a Bench list parameter either, because only trusted JS could build one from the text.

## What I did instead

All parsing runs in **trusted runtime JavaScript**, in the package's own modules (`peg.js`, `calc.js`, `analyze.js`) called from `langplay.runtime.js`.

- **What worked there.** `init` computes the starting analysis. `step` takes the last record of each input and recomputes only when a text changed. The state holds every result as plain fields, so the views and outputs just read it. The runtime is a demand part and the workbench clock is `"none"`.
- **Limits of that choice.** The parser is recursive JavaScript, so a source nested very deeply (a 2,000-character run of `(`, or a right-recursive grammar over a 2,000-character source) hits the engine's stack. I catch that and report "nested too deeply for this parser". Runaway backtracking is caught by a deterministic step budget (3,000,000). I use no clock because the dev run steps twice and compares.
- **CPU tier (`tier: "cpu"`), tried.** The same strings are refused. `s.length` and `s.charCodeAt` in a CPU slot each gave L002, `s[0]` gave L009, and a closure `const f = (n) => n` gave **S111**. What the CPU tier did accept, over a `list("f64", 2000)` of char codes that trusted JS passes in: a `while` loop, a growable `[]` with `push`, `?? 0` on a read, and a self-recursive top-level helper. A kernel counting digit codes plus `fact(5)` ran from the runtime's `init` and returned the 7 items I expected. I checked that by making `init` throw otherwise.
- **Not tried.** A full PEG interpreter in the CPU tier. It would need a text as a list of codes, a grammar as flat numeric lists, and a tree and memo as numeric lists. I judged it possible in principle but not a sensible way to build it, and I did not try it.
- **View.** The views only draw state. None of them parses or evaluates.
- **Calling a kernel.** Under `ctx.kernels` a CPU kernel appeared under a generated id and `ctx.kernels.scan` was not a function (see the docs section).

I removed the probe slot and examples afterwards, so the delivered package has no lambdas.

## The text Controls

- **What it gave.**
  - A `text` Control with `value`, `max` and `lines`. It sends `Event<{ value: str }>`: the whole text on each change, which the host never clamps.
  - A native `<textarea wb-control="source">` in a `render` view works as the docs say, so GAP-source-view is met: `check.sh` printed "kit gap met".
  - Both Controls reached `source` and `grammar` unchanged when wired from `page.out.<name>`.
- **What it did not give.**
  - No place of a Control's own to mark a parse error. I had to write my own view with a textarea and a caret line.
  - No statement of a maximum `max` or of what happens past it.
  - No declared line limit beyond `lines`.
- **Capacity.** With `max: 4000` on the grammar Control, `check.sh` reported T190 "a grammar of 4,000 characters was refused or not taken" (two runs). With `max: 100000` and then `max: 4096` it reported "kit gap met: GAP-capacity". I can't tell from the message why exactly 4000 failed. My parser handles a 4000-character grammar and a 2000-character source in milliseconds (tested locally), so I suspect the checker sends slightly more than 4000 characters, or counts differently, but that is a guess. I kept `max: 4096` for the grammar, `max: 2000` for the source (it passed), and `maxlength` in the textarea equal to each.

## Where the docs misled me

- **`API.md` "A runtime" and `run/README.md` (kernels).** They say a part's own lambdas are also at `kernels.<slot>`. In my experiment (a non-`once` `decl` slot) `ctx.kernels.scan` was not a function. I called the kernel through its first key, which is presumably the `<instance>.<slot>#0` id. I did not confirm that id.
- **Panel scroll (`API.md` "A panel").** The layout section names `scroll` as a prop but not that it needs a box height of `"fill"` or a number. My three panels failed with G005 until I added `height: "fill"` (the G005 fix line says so).
- **Manifest `tests`.** `package/README.md` says the check runs them and reports H006 to H008. `./check.sh` did not run my test. A deliberately wrong expected state (`digits:99`) produced no code, so I could not rely on tests.
- **The text Control `max`.** The docs give 256 as the default and say a record is refused past `max`. Nothing says what the host takes in practice, and a 4000 `max` was reported as not meeting a 4000-character grammar.
- **`START.md` "Don't read the kit's source".** I didn't, and I could not see why T190 fired, since the checker's messages are all I had.

## What I guessed

- **Statement separators.** A `;` or a newline, then any blanks and newlines. `1;;2` is a parse error, and a leading or trailing `;` is not allowed. I read "separated by" strictly. Blank lines and spaces at either end are allowed.
- **Names.** `let` and `fn` alone are ordinary names (undefined when evaluated). A zero-argument call `f()` is a parse error, because `fn` has one or more parameters.
- **Redefinition.** A user `let` or `fn` may redefine a name and may shadow `sqrt`, `min` and `max`. A user function wins over a `let` of the same name in calls. A function body sees the `let`s present at call time plus its parameters. Two parameters with one name is an evaluation error.
- **Non-finite results.** Only the final result must be finite. A non-finite value stored in a `let` is allowed if it is not the result.
- **Evaluator coupling.** `calc.js` reads trees by rule name (`Program`, `Stmt`, `Let`, `Fn`, `Sum`, ...), so a grammar that renames them parses but cannot be evaluated: `parsed` may be true while `ok` is false, with a message naming the missing rule. I thought that better than inventing a way to declare an evaluator in grammar text.
- **Error place when the first rule stops short.** If the first rule matches a prefix and nothing failed further on, the error is at the end of the match, "expected end of input". If no test failed at all, the place is index 0.
- **Notation extras.** `\r` is accepted in a class, though the task does not list it. An unknown escape is a grammar error. A class cannot be empty. A range written backwards is a grammar error.
- **Grammar checks.**
  - Two rules with one name is an error.
  - Left recursion is any rule that can reach itself through left positions, with nullable prefixes counted.
  - A `*` or `+` over something that can match nothing is an error.
- **Tree listing.** It is capped at 2000 lines and 40 levels of indentation.
- **Error message length.** The "expected" text lists at most 8 terminal names.
- **Layout.** `controls` is not placed. My `editors` view holds both text boxes, and the workbench file has `.clock("none")`.
- **Stretch goal.** I did not do the stack-machine listing.

## APIs I fought

- **Slotless Dialect with state.** It needed `text(state)`, and the Program needed a root with no slots. That built without trouble.
- **`rules` scope.** I declared it inside a `try` in `peg.js`, so `init` threw "rules is not defined". The kit showed that as N004 plus T121 (outputs missing). The T121 message points at ports, not at the init throw.
- **Panel `height`.** G005 forced the `height: "fill"` rewrite.
- **Bench probes.** To see the kit's refusals I had to put a probe slot into the real Dialect and Program and the workbench file, because examples are not lowered by the check. Errors for the examples appeared only once the workbench played the Program. I then removed it all.
- **Calling a kernel.** See the docs section.

## Kit gaps

- **GAP-capacity: not a gap I can claim.** It passed once I declared `max: 4096` for the grammar. But `max: 4000` did not pass, which is odd. The smallest change that would help is a checker or doc statement of the exact limit and unit, or a message saying how long the refused text was.
- **GAP-source-view: met.** A native textarea bound with `wb-control="source"` works in a `render` view, and the parse error's place is shown under it.
- **Strings in Bench and the CPU tier.** Neither tier can index a string, read its length or call string methods, so a text parser cannot be written in a lambda. The smallest change is `length` and a char-code read (`charCodeAt`) on `str` in the CPU tier, or a built-in `codes(str) -> list<f64, N>` intrinsic.
- **Manifest tests not run by `check.sh`.** A failing test gave no code, so the runtime could not be tested through the kit with this checker.
- **No way for a Control to mark a place in its text.** That is what GAP-source-view works around.

## Docs I could not reach

None. Every link I needed was inside `docs/`. I did not open `docs/project/...` drafts, which the docs link to but which I did not need.

## Checker runs

15 runs of `./check.sh` in all (counted from its log). Codes in order:

1. T121, N004, T180
2. G005 (three panels), T180, T190
3. T180, T190
4. T180 (after `max: 100000`; GAP-capacity met)
5. T180 (`max: 4096`)
6. T180
7. L002, L002, L009, L012, L012, S101, L002, L002, L009, S111, T180 (Bench and CPU probes)
8. B001, T180 (my probe edit)
9. T121, N004, T180 (kernel called by a name that is not there)
10. T180 (CPU kernel ran)
11. T180
12. T180
13. T180
14. T180 (clean package restored, no REPORT.md yet)
15. no violations, exit 0 (with this report)

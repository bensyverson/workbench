# COMPLETE: what a person playing with small languages expects

Derived from the domain (a place to design and try tiny languages: pick one, change its grammar, type programs, see how the text was understood, run it, find out why it broke), written before building and not from what the sketch had. Each item says how to check it. Verdicts are in `REPORT.md`.

## Starting out

1. **Several starter languages, one click each.** At least four, of different kinds (an expression language, a data format, a Lisp, a logic notation, an esoteric one), plus an empty-ish one to write your own in. Check: the bar lists them; each loads its own grammar and a source.
2. **Examples that teach.** Each language has several named programs, each with a one-line lesson (precedence, associativity, a trap), and at least one that fails on purpose. Check: every language lists three or more; the broken ones fail where the note says.
3. **A way back.** After experiments, one click restores a starter's grammar and source. Check: edit, click the same example, text is restored.
4. **A notation cheat sheet in the page**, so nobody has to leave to learn the grammar syntax, including the silent-rule convention and the limits. Check: the Help tab.

## Editing

5. **The grammar is text you edit, and it takes effect at once.** Check: delete a rule's alternative and a source stops parsing.
6. **The source is text you edit; every keystroke reparses.**
7. **Grammar mistakes are reported by line, in plain words, and the playground keeps working**: an undefined rule, an unclosed literal or class, a duplicate rule, left recursion (with the path), a repeat of something that can match nothing. A rule nobody uses is a warning, not an error.

## Seeing how the text was understood

8. **A syntax tree**, with controls for how much you see: a depth slider and a toggle that folds single-child chains.
9. **Click a tree node to see the source it covers**: highlighted in the source, with its character range, its line and column range and its text. Clicking the colored source selects the innermost node there. Check: click `Sum` and the whole sum is marked; click a number and only it.
10. **The source is colored by the grammar.** Each character takes the color of the innermost rule that matched it, with a legend of rule names. Check: in the calculator numbers and names are colored differently.
11. **Parse errors say where and what**: line, column, the offending line with the place marked in the source itself, what was found, and what was expected there.
12. **Silent rules.** Rules whose names start with `_` match text but leave no node, so whitespace does not fill the tree.
13. **Parse statistics** for learning how PEG works: steps against the budget, memo hits, and per rule the calls, hits and matches.

## Running it

14. **Evaluation.** Every language that means something (calculator, Lisp, JSON, logic, Brainfuck) shows what its program does, and evaluation errors are told apart from parse errors (division by zero, an unbound name).
15. **A compiled form.** The calculator also shows the stack-machine code its tree compiles to (a translation step, not just an interpreter).
16. **A language with no evaluator, or a grammar edited so the evaluator no longer fits, still parses** and says why there is no result, never a blank or a crash.

## Edge cases and limits

17. **Empty source, whitespace-only source and an empty grammar** each give a clear message.
18. **Awkward text**: CRLF line ends, tabs, characters beyond the Basic Multilingual Plane (an emoji), and a very long line do not break the page or the error position.
19. **Runaway work stops with a message.** A grammar that backtracks without end, an infinite Brainfuck loop, a Lisp function that never returns, and deeply nested input are each stopped by a stated budget and say so.
20. **Switching language or example clears stale state**: selection, errors and results belong to the text now shown.

## Reaching out

21. **Export** the current grammar and source as a file (a declared action).
22. **A model can read the screen**: `text(state)` summarizes the language, the grammar status, the parse and the result.
23. **The page checks clean**: `wb check` has no errors, every view passes the kit's render check, and a headless play of every starter and example reaches its stated outcome.

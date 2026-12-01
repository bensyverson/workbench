## 1. Difficulty

2 of 5. The parser is plain JavaScript and the kit took it as written; the work was the PEG itself and its error positions.

## 2. What I built

A package `calc` and `workbench.js`. The page shows two text boxes, Source and Grammar, and a Tree tab and a Result tab. The grammar box holds a PEG, one rule a line; editing a rule changes what the source box parses. A parse error is shown with its line and column; a grammar that is not a grammar is shown as that.

## 3. Where Bench stopped me

I tried the parser as a Bench lambda first. A string cannot be indexed (`s[0]` is L009), `s.length` is L002, a list cannot grow (`const out = []` then `out.push(x)` in a Bench slot is L012), a `while` has no bound (S101) and a helper that calls itself is L007. So a parser that reads text and builds a tree cannot be a Bench lambda: it needs all of them.

## 4. What I did instead

Trusted runtime JavaScript: `calc/peg.js` (the grammar's text to rules, and a packrat interpreter), `calc/evaluate.js` (the tree to a number) and the runtime that calls them. The result is state: the source, the grammar, the error line and column, the tree as a list of nodes, and the value. The Tree and Result tabs are panels that read that state and decide nothing.

The CPU tier: I did not build the parser in it. I tried the part of it that matters, a CPU-tier slot (`tier: "cpu"`) whose lambda reads a list of character codes with `while` loops and grows a list with `push`, called from the runtime's `init` as `ctx.kernels.<slot>(<codes>)`. It built, ran and gave the right list. What I met: a read `codes[i]` may be empty so it needs `?? 0` (L003 otherwise), a `while` test cannot hold a `??` (L012: keep a flag and test that), a list a slot is handed is read-only, and a string is not in the tier, so the runtime must turn the source into codes first. A PEG interpreter there would also need the grammar as numbers, and the lambda would be written in the Program's text, not in a module of the package. That is more than this task, and I left it.

## 5. The text Controls

Both are `text` Controls (`value`, `lines`, `max`) wired from `page.out`. The box a person types into is the generated form. The Control's `value` has to be written twice: in the UI, and in the runtime's first state (I share one module, `defaults.js`).

## 6. Where the docs misled me

Nothing that cost time. The Program is only a name: the texts the run uses are not in it.

## 7. What I guessed

That a rule named with a leading underscore leaves no node in the tree (my choice; the task fixes only the notation). That the start rule is the first one.

## 8. APIs I fought

The part's name may not equal the workbench's (B002).

## 9. Kit gaps

GAP-source-view: a panel has no text input node, so the source box is the generated form in its own tab and the place of a parse error cannot be marked in the text. A render view with a bound `<textarea>` could; I did not build it.

## 10. Docs I could not reach

None.

## 11. Checker runs

Not run by a leg: this is the harness's reference.

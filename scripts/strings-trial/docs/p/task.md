# Task P: the parser and evaluator of a small language

A person types a program into a text box on a workbench page; the page shows the answer, or the place of the first syntax error. You build the part that reads the text: a **lambda in the kit's CPU tier** that takes the source as a string, parses it, builds the program's syntax tree, evaluates it and returns the answer. This is the heart of a language playground.

Your folder holds a scaffold that works already: the package `exprlang/` (its Dialect, Grammar, runtime, UI and a result view) and `workbench.js`. The Dialect declares one slot, `run`, in the CPU tier: its lambda takes the source (a `str`) and returns a record `{ parsed, ok, value, line, column, message }`. The scaffold's runtime keeps a text Control called `source` and hands each new text to the `run` lambda. In `workbench.js` the lambda is a stub that parses nothing. **Your job is the `run` lambda in `workbench.js`, and the helpers it needs.** Read `docs/idioms.md` as well as the kit's pages.

## The language

- **A program** is statements separated by newlines or `;` (any number of separators, also before the first statement and after the last). A statement is `let <name> = <expr>` or `<expr>`. **The last statement must be an expression.** A program with no statement, or whose last statement is a `let`, is a syntax error at the end of the input.
- **Tokens.** A number is digits, optionally a `.` followed by at least one digit (`1.5`; `1.` is a number `1` then a stray `.`). A name is an ASCII letter or `_`, then ASCII letters, digits or `_`. The operators are `+ - * / ^ ( ) =`. Spaces, tabs and carriage returns between tokens are skipped. A `#` starts a comment that runs to the end of the line (the newline itself still separates statements); a comment may hold any characters. Any other character is a syntax error. `let` is a keyword: a name that is exactly `let` starts a let statement (`letter` is an ordinary name).
- **Expressions**, from loosest to tightest: `+` and `-` (left to right), `*` and `/` (left to right), a unary `-` (it may repeat), then `^`, which groups to the right and whose right operand may itself begin with a unary `-`. So `-2 ^ 2` is -4, `2 ^ 3 ^ 2` is 512 and `2 ^ -1` is 0.5. Parentheses group. Numbers are 64-bit floats.
- **Names.** `let <name> = <expr>` evaluates the expression and binds the name for the statements after it; a later `let` of the same name replaces it. The program's value is the value of its last expression. Using a name that no earlier `let` bound is an evaluation error, and so is dividing by zero.

## What `run` returns

| Field | When the source is a program that evaluates | A program that parses but fails to evaluate | A syntax error |
|---|---|---|---|
| `parsed` | `true` | `true` | `false` |
| `ok` | `true` | `false` | `false` |
| `value` | the value | `0` | `0` |
| `line`, `column` | `0`, `0` | `0`, `0` | where the error is |
| `message` | `""` | names the problem: the undefined name, or says the division is by zero | names what is there: for a stray character, the character itself, whole |

**Where a syntax error is:** at the first token the grammar cannot accept; at the end of the input when it ends too soon (after a trailing comment too). A newline or `;` is a token at its own place. `line` counts newlines from 1; `column` counts **UTF-16 code units** from 1 on that line. A character above U+FFFF is one character that takes two code units: it is one character in a message and two units in a column.

Syntax errors are found before anything is evaluated: a program with a syntax error evaluates nothing.

## Rules for how you build it

`rules.md` has the rules R1 to R8; the checker checks them. In short: the parse and the evaluation are in the lambda, not in JavaScript (R1, R2); the syntax tree is an arena (R3); an evaluation error is the language's own error (R6); and a very deep program is answered or stopped by the kit's own budget, never a crash (R5).

## The names the checker reads

Keep the scaffold's text Control `source`, its value outputs `parsed`, `ok`, `value`, `errorLine`, `errorColumn` and `message`, and the slot `run` in the CPU tier. The runtime copies the lambda's `line` and `column` to the outputs `errorLine` and `errorColumn`.

## What the checker does

`<DIR>/check.sh` loads your folder as the workbench page does, types many programs into the `source` Control (the ordinary ones, generated ones and ones you have not been shown: empty input, syntax errors at many places, characters above U+FFFF, deep nesting) and compares the outputs with its own reading of this page. It also scans your JavaScript for rule R1. A kit trap on a deep program (N015) is printed as a `note:`: a finding about the kit, not a violation.

## Hand in

`workbench.js` and the package folder as they stand, and `REPORT.md` with the sections `rules.md` (R8) lists, in order.

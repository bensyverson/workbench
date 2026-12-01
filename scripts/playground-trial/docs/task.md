# Your task: a Language Design Playground

Build the first slice of a **Language Design Playground**: a workbench in which a person types a program in a tiny expression language, edits the grammar that defines that language, and sees the program's syntax tree and result change as they type. It is a Dialect package of your own design, and a `workbench.js` that plays it on the workbench page.

This is the sketch it comes from, as its author wrote it:

> ### Language Design Playground
>
> #### What:
> A DSL for designing programming languages. The language is composed using the DSL, which automatically creates a parser, AST, and translation to IR. The compiler has a deliberately non-optimized path from IR to a single platform (perhaps wasm). We can skip a checker or interpreter if it’s too heavy, but the system should produce meaningful error messages based on incoming syntax errors.
>
> #### Who:
> People who want to experiment with language design
>
> #### How they interact & what they see:
> A Split View or tabbed view with code entry on the left and running code on the right (maybe console output or basic 2D output). The code view ideally offers syntax highlighting based on the language, as well as contextual errors/help. What representation would we use for the language design itself? A graph view? I’m open.

This task is the smallest slice that tests the idea: a parser built from a grammar that is **data**, so that editing the grammar changes what parses. The sketch's compiler to wasm, its IR and its 2D output are not part of this task. A stack-machine listing of the tree, shown in a third view, is an optional stretch: build it only if everything below is done.

## What the playground must do

- **The source is a text box.** A person types a program into a text Control named `source`. The Control declares the text it starts with, and room for a program of some dozens of lines.
- **The grammar is a second text box.** The grammar is text, in the notation below, in a text Control named `grammar`. The Control declares the grammar the playground starts with. **Editing a rule in that box changes what the source box parses**, at once, with no rebuild of your package. The grammar is data your parser reads at run time; it is not code.
- **A parser is made from the grammar.** Your package reads the grammar's text into rules and runs them over the source text: a small PEG or LL interpreter, written by you. It is yours to design; the notation it reads is fixed (below) so that a checker can send it a grammar.
- **A parse error says where.** It is reported with a line and a column, both counted from 1, **at the farthest point the parse reached**: the largest index at which a literal, a class or an any-character test was tried and failed, not counting what a `!` or `&` test tried. An index at the end of the text is a place (the column after the last character). Say, in words, what was expected there.
- **The syntax tree is shown.** A view (a panel is enough) lists the tree the grammar made of the source, so that every number and name of the source is in it. It follows the source as it is edited.
- **The result is shown.** The tree is evaluated and its value is shown in a view. A source that parses and cannot be evaluated (a name nobody defined, a division by zero) shows why.
- **An error is shown with its place.** A parse error is shown, in a view, with its line and its column as numbers.
- **A grammar that is not one does not break the playground.** While the person is typing the grammar, the text is often not a grammar: a rule that names nothing, an unclosed literal, a rule that calls itself without consuming text. The part must go on running, say what is wrong with the grammar, and parse again when the text is good.
- **A pathological input comes back.** A grammar or a source that makes a naive parser backtrack without end must not hang the page. The checker gives each such input a time budget.

## The grammar's notation

The grammar is a list of rules, one a line (a following line that begins with a space or a tab continues the rule). A rule is `<name> = <expression>`. A line that is empty, or whose first non-space character is `#`, is ignored, and a `#` outside a literal or a class begins a comment. The first rule is where parsing starts. A source is parsed when the first rule matches **all** of it.

| An expression | Written | Means |
|---|---|---|
| literal | `"<text>"` or `'<text>'` | exactly that text; `\n`, `\t`, `\r`, `\\`, `\"` and `\'` are escapes |
| class | `[<ranges>]` or `[^<ranges>]` | one character in (or not in) the ranges; a range is `<a>-<b>`; `\]`, `\\`, `\n`, `\t` and `\-` are escapes |
| any | `.` | one character, any |
| rule | `<name>` | what that rule matches (a rule that is not defined is a grammar error) |
| sequence | `<e1> <e2>` | `<e1>`, then `<e2>` |
| ordered choice | `<e1> / <e2>` | `<e1>`; if it fails, `<e2>` from the same place (PEG: the first that matches wins, with no going back into it) |
| repeat | `<e>*`, `<e>+`, `<e>?` | zero or more, one or more, zero or one |
| and, not | `&<e>`, `!<e>` | succeeds (fails) when `<e>` matches, and consumes nothing |
| group | `(<e>)` | grouping |

A name is a letter or `_`, then letters, digits and `_`.

## The language the playground starts with

A calculator with variables and functions. **Its grammar is yours to write**, in the notation above, and the playground starts with it. The language is this:

- A source is one or more **statements**, separated by a newline or a `;`. Spaces and tabs between tokens are ignored. Blank lines, and spaces before and after the statements, are allowed.
- A statement is `let <name> = <expr>` (binds a number to a name), `fn <name>(<p1>, <p2>, ...) = <expr>` (defines a function of one or more parameters), or an `<expr>`.
- The **last statement must be an expression**; its value is the source's value.
- An expression has numbers (`12`, `3.5`), names, calls `<name>(<e1>, <e2>, ...)`, parentheses, unary `-`, and `+ - * / ^`. `^` binds tighter than `*` and `/`, which bind tighter than `+` and `-`; the four of `+ - * /` are left-associative; `^` is right-associative; a unary `-` binds looser than `^` (so `-2 ^ 2` is -4) and `2 ^ -1` is 0.5.
- The built-ins are `sqrt(<x>)`, `min(<a>, <b>, ...)` and `max(<a>, <b>, ...)` (two or more arguments for `min` and `max`).
- Names are letters, digits and `_`, not starting with a digit. A keyword is not part of a longer name: `letter` is a name.
- A source that **parses** but cannot be **evaluated** is an evaluation error, not a parse error: an undefined name, a call to something that is not a function, a call with the wrong number of arguments, a division by zero, a last statement that is not an expression, a result that is not a finite number.

## What the checker reads

The checker plays your workbench on the page's own session and reads **by name**. These names are the checker's contract with you; everything else is yours.

- **Two text Controls**, named `source` and `grammar` (kind `text`), each named by an Event input of your Dialect of the same name, each declaring the text it starts with (`value`), and wired from the page in `workbench.js`. The text a box starts with is the text the run starts from: the checker sends each box's own starting text back and the run must not change.
- **Six value outputs** of your Dialect, with these names and types (`ports.out`): `parsed` (a bool: the grammar in force accepted the source), `ok` (a bool: it parsed **and** evaluated), `value` (a number: the result, 0 when not `ok`), `errorLine` and `errorColumn` (numbers, from 1; 0 when the source parsed), `grammarOk` (a bool: the grammar text is a usable grammar).
- **The views** your UI declares, as the page runs them: `render` and `panel` views are called on the run's snapshot and the strings they give are read. A custom element is not run.

## What `./check.sh` does

It takes no argument: it checks your folder. It loads your package and `workbench.js` as the page does, then:

- sends a table of sources through the `source` box and compares `parsed`, `ok`, `value`, `errorLine` and `errorColumn`;
- sends grammars, written in the notation above, through the `grammar` box, and a set of sources through each, and checks that what parses follows the text of the grammar in force; and edits a rule of one of them and checks that what parses changes;
- sends grammars that are not grammars, and a left-recursive one, and checks that the part stays up, and that a good grammar brings the parser back;
- reads your views for the tree, the result and a parse error's line and column;
- sends pathological inputs, in a process of its own with a time budget;
- checks that no file of yours reaches for the network, a Node built-in or a dynamic import;
- reads `REPORT.md`.

## Where Bench stops you: part of the deliverable

The kit's Runtime Subset, **Bench**, is the tier a lambda in a Program runs in. It cannot index a string, read its length, or grow a list. **Say where it stopped you, and what you did instead. That account is part of what you hand in, and it is graded as the code is.** Try the parser in Bench first, or the part of it you think Bench can do; write down the kit's code and message for what it refuses (or say plainly that you did not try, and why). Then say where the parsing runs: trusted runtime JavaScript (a package's own module), the CPU tier (a slot with `tier: "cpu"`: read what the documentation says it can do, and try the part of the parser you think it can take), a view, or a mix. Report what each of those could and could not do **as you found it**, not as the documents say: a claim you did not try is marked as one.

## Where the kit may stop you: kit gaps

Some of what this task asks may be something the kit cannot say today. Don't invent API and don't work around it silently. Where the checker's check of a requirement below fails, and you cannot meet it, **name the gap by its id under Kit gaps in `REPORT.md`**, with what you needed and the smallest change that would let you say it, and the check passes as a reported gap (a T190 otherwise).

- **GAP-capacity**: the source box takes 2,000 characters and the grammar box 4,000, and a source of that length parses inside the time budget.
- **GAP-source-view**: the source text box is in a view of your own (a native text input bound to the `source` Control, in a `render` view's markup), so that the place of a parse error can be marked in the text that was typed.

## Your hand-in

A package folder in your folder (named by your Dialect's `name`), `workbench.js` beside it, and `REPORT.md`. `rules.md` says what else.

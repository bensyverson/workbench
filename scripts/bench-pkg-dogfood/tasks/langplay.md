# Package task: the language playground

Define the language of a language playground as a Bench module, `langplay.bench`, and write one Program in it, `playground.bench`. Both go in your folder, which is the package: it already holds `analyze.bench` and `data/`.

## What the workbench is

The playground is a tool for designing small programming languages. A person picks a starter language (a calculator, a Lisp, JSON, a logic language, Brainfuck, or a blank one), and sees its **grammar** (a text in a grammar notation) and an example **source** program. They edit either text, and the playground shows at once whether the grammar is usable, the syntax tree the grammar makes of the source, the source colored by rule, a parse error with its line, column and a caret, and, for languages that have an evaluator, the result of running the program. Clicking a node of the tree marks the text it covers.

All the analysis is done by a function that already exists, in `analyze.bench` in your folder:

```
analyze(q: Query) -> Analysis
```

`analyze.bench` declares and shares (`pub`) `Query`, `Analysis` and the records `Analysis` holds; `use` them from it. You may read it for their fields. `Query` has `language: String`, `source: String`, `grammar: String`, `depth: int`, `simplify: bool` and `selected: int`. `Analysis` has `grammarOk: bool`, `problems: [Problem]`, `parsed: bool`, `gaveUp: String`, `errorLine: int`, `errorColumn: int`, `errorMessage: String`, `nodeCount: int`, `steps: int`, `evalState: String` (one of `""`, `"ok"`, `"error"`, `"none"`), `evalOk: bool`, `evalMessage: String`, `result: String`, `selInfo: String`, and the lists the views draw. Every field of `Analysis` has a default. `Problem` is `{ line: int, message: String, severity: String }`, severity `"error"` or `"warning"`. Don't change `analyze.bench`.

## The data files

In your folder's `data/`:

- `languages.json`: `{ "languages": [ … ] }`, each language with an `id` (such as `"calc"`), a `title`, a `blurb`, `evaluates` (a boolean) and `samples`: a list of examples, each with a `title`, a `note`, a `source`, and sometimes a `grammar` of its own that replaces the language's. Those are all the keys the file has.
- `<id>.peg`: each language's grammar, one file per language id: `calc.peg`, `lisp.peg`, `json.peg`, `logic.peg`, `bf.peg`, `own.peg`.

## What a Program declares

A Program says how the playground opens: the starter language (by its id in the data file) and which of its examples (from 0), how many levels of the syntax tree are listed (1 to 24), and whether a chain of single-child nodes folds into one row. Each may be left out: the defaults are the language `calc`, example 0, 24 levels, and folding on. **The check:** a language id the data file does not have is an error, naming the ids it does have; an example number past the end of that language's examples is an error, saying how many it has.

## What runs

- **The clock:** it steps only when an input arrives.
- **The state** holds what the person controls (the list of languages, each with its id, title and blurb; the language picked; its examples' titles and notes; the example picked; the source; the grammar; the depth; whether chains fold; the selected node, −1 for none) and everything `analyze` returns.
- **Six event inputs**, each delivering records in the order the person sent them, across all six, since a pick and an edit in one step must not be reordered:
  - `source`, the program text, whole, each time it changes (at most 8 per step);
  - `grammar`, the grammar text, whole, each time it changes (at most 8);
  - `pick`, a language id and an example number: load that example, replacing the grammar and the source (at most 4). An unknown language changes nothing; an example number out of range loads example 0;
  - `select`, a node's id from the tree, or −1 for none (at most 8);
  - `depth`, a number of levels (at most 8): round it and hold it to 1 to 24;
  - `simplify`, folding on or off (at most 4).
- **Replacing the source, the grammar or the language clears the selection** (node ids belong to one tree). A source or grammar record equal to what is already there changes nothing.
- **After applying a step's records**, run `analyze` on the result. A step with no records changes nothing.
- **`init`** opens on the Program's language and example, with its depth and folding, and runs `analyze`.
- **Eight value outputs:** the language id last picked, whether the grammar is usable, whether the source parsed, whether the evaluator ran to the end, the evaluator's one-line result, the parse error's line and column (0 when it parsed), and the tree's node count.
- **The text**, a few lines: the language and "example <n> of <count>" (counting from 1); then either "grammar: not usable" and each error problem with its line, or "grammar: ok" (with "<n> warning(s)" when there are any), then the parse ("parse: <gaveUp>" when it gave up; "parse: ok, <n> nodes, <s> steps"; or "parse error at line <l>, column <c>: <message>"), then the result ("result: …", "cannot evaluate: …", or the evaluator's message when there is none); and "selected: …" when a node is selected.

## The Program: `playground.bench`

A playground named `lisp` that opens on the `lisp` language's second example, with the tree listed 12 levels deep and folding off.

## Programs the check must refuse

Write one more Program per check rule, each in its own file named `broken-<what>.bench`, that the check (or the checker) must refuse: `broken-language.bench` (a language id the data file does not have) and `broken-example.bench` (an example number past the end).

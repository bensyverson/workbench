# Page task: a language playground's parse tree as a file

Write `peg.bench`: the actions of a small-language playground (the PEG playground). A person types a source text, the playground parses it into a tree of nested nodes, and the person presses a button to take the tree away as a file. This is not a game and not a drawing: it is text, a recursive tree, and work that can take longer than a blink for a big source.

The package `langplay` is in your folder under `packages/` (and `view`, the kit's view package, is built in). `use` them by name; don't change them; read their code. Your file is the only file you write (plus `scratch-<anything>.bench` files). It holds the `ui` block of the fixture's builder, and in it **actions only**: no view or panel is asked for.

## What the package gives you

- **The Program `Play`**: a grammar text and a source text.
- **The state `State`**: the source as the person left it; whether it parsed; the place the parse failed at and a message; the syntax tree (the root node, or none for an empty source); the grammar's rules with their call counts; and the number of the tree node the person chose (-1 when none).
- **The tree `Tree`** is recursive: a node holds the rule that matched, the characters it covers (from `s` up to but not including `e` of the source), its number in the tree (the root is 0, the rest follow in reading order) and the nodes inside it, to any depth.
- **Two inputs a person plays, `edit` and `select`**, which `step` keeps in the state. An action cannot read the inputs: it reads the state.

## What to write

1. **The whole parse tree as a text file, made in slices.** One button gives a text file with one line per node, in reading order, each line indented by its depth, giving the node's number, its rule and the characters it covers, and the piece of the source it covers. A source of a few thousand nodes must not stall the page: the work goes in slices of a few dozen nodes, with progress shown and a Cancel the person can press. Keep what you have done between slices in the work record the draft describes; the tree is recursive, and a slice must be able to stop in the middle of it and go on later. An empty source has no tree: say so beside the button and give no file.
2. **The chosen node's subtree as a text file, in one call.** One button gives the same kind of file for the node the person chose (the state's chosen node) and everything inside it. When none is chosen, no file: say so in words beside the button.

The check script looks for at least two `action` entries, one that takes a work record and returns steps, and one that gives text in one call.

## What you hand back

`peg.bench` and your report. Read `rules.md`; the actions do not parse yet, so the check script cannot run them, and your report is the data.

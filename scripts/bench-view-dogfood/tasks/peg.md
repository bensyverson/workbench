# View task: a language playground's syntax tree, source box and rules

Write `peg.bench`: the views of a small-language playground (the PEG playground). A person types a source text, sees how it was understood as a tree of nested nodes, clicks a node to mark what it covers, and sees where the text failed to parse. This is not a game and not a drawing: it is text, nested lists, a text box and a table.

The package `langplay` is in your folder under `packages/` (and `view`, the kit's view package, beside it). `use` them by name; don't change them; read their code. Your file is the only file you write (plus `scratch-<anything>.bench` files).

## What the package gives you

- **The Program `Play`**: a grammar text and a source text.
- **The state `State`**: the source as the person left it; whether it parsed; the place the parse failed at (a character count from 0, or -1) and a message; the syntax tree (the root node, or none for an empty source); the grammar's rules with their call counts; and the tree node the person chose (-1 when none).
- **The tree `Tree`** is recursive: a node holds the rule that matched, the characters it covers (from `s` up to but not including `e` of the source), its number in the tree, and the nodes inside it, to any depth. The root is number 0 and the others follow in reading order.
- **Two inputs a person plays: `edit`**, taking an `Edit` record holding the whole source text, and **`select`**, taking a `Select` record (a node's number). The package's `step` keeps the latest of each: a typed source is parsed again, a chosen node is the state's chosen node.
- **A frame `text`** counts characters of the source, from 0. You may leave it unused.

The check script runs each of your views on a source that parses, on a deeper one (groups inside groups), on one that fails partway, on an empty one, and on the first with a node chosen.

## What to show

1. **The syntax tree.** The root's node and every node inside it, nested as lists inside lists, each showing its rule and the characters it covers. A deeper source shows a deeper tree: the view does not know how deep a tree is. Each node is clickable, and a click chooses that node. The chosen node is marked. An empty source has no tree: say so in words.
2. **The source box.** A box a person types the source into, bound to the `edit` input, showing the source as it stands now.
3. **The error's place.** Below the box, the source again, whether it parsed or not, with the character the parse failed at marked (set apart from the text around it) and the message under it. A source that parsed is shown with no mark and no message.
4. **The rules list.** Each rule of the grammar and how many times a parse called it. A table is boxes and text the kit lays out itself: draw it as the panel VIEWS.md describes if you judge that fits, and say in your report why or why not.
5. **A total view.** An empty source, a failure at the first character and a failure past the end of the text: nothing the package can hold makes a view trap.

## What you hand back

`peg.bench` and your report. The check script runs your file and each view on the fixture's states, and tallies the nodes and gestures. Read `rules.md`.

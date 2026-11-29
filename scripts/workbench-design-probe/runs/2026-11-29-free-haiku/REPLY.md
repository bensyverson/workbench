Difficulty: **3 of 5**.

The hardest part is the page knob. A knob is declared once at the top of the file, may stand for several program knobs, and must be placed exactly once in the layout tree. Each piece is simple, but the checks for them happen in different places. A writer often forgets the placement, and a shared knob with mismatched ranges can only be caught with package manifests the writer never sees. I handled this with two messages that name the declaration line and the missing placement (E302), and with a range error (E206) that prints both ranges, so the message alone says what to fix. The rest of the language is a small line-based format with a `row`/`column`/`one-of` tree.

Files are in `/private/tmp/claude-501/-Users-ben-git-workbench/d0561ea4-11f6-49f5-aa91-e523a1f6088c/scratchpad/probe-free-haiku/`:
- `DESIGN.md`: the reference, with the rules and messages, and the assumed packages.
- `examples/1.usual.stage` through `examples/6.rack.stage`.
- `REPORT.md`: the seven sections.

Nothing has been run or checked by a parser, since the brief has no checker to test against. The package texts in the examples are placeholders in made-up notations, and the package ranges and defaults are invented.

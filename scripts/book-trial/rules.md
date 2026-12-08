# The rules a book is checked against

`./check-book.sh .` runs these from this folder and prints `PASS`, `FAIL` or `NOTE` lines and a last line `RESULT: n/m`. It reads your pages in `book/` and the workbench's own sources (the `.bench` files here and in `packages/`). Nothing is clicked or played: the check cannot tell whether a link does what its sentence says, so that part is yours.

1. **The Quick Start.** `book/quick-start.md` exists. It starts with a `# ` title, then a paragraph. It has three to seven numbered steps, and every step holds a `wb:` link. About 400 words at most (longer is a note, not a failure).
2. **Link syntax.** Every `wb:` link reads `wb:<verb>?<arg>=<value>&...` with a verb and argument names from `BOOK-DRAFT.md`'s tables. No angle brackets and no spaces in a target (`%20`).
3. **Names exist.** The names a link uses are in the workbench's sources, and a `set` value lies inside the param's range:
   - `open`: a `pub let` of the entry file, or a package example's file name without `.bench`;
   - `set` with `param=`: a top-level `let <name> = param(...)`;
   - `control` and `action`: a `control <name>` or `action <name>` in a `ui` block, and the arguments fit the control's kind;
   - `show`: a `fn <name>(st` in a `ui` block, or a kit pane;
   - `reveal`: the file exists, and the declaration, or the `find=` text, occurs exactly once in it;
   - `book`: the page and the heading exist.

   `set` with `path=` is not checked by the program; get it right by reading the sources.
4. **Edits.** For an `edit` link the `find=` text occurs exactly once in its file, and the file with the edit applied still checks.
5. **Fences.** Every ```` ```bench ```` fence checks as a whole file (it starts with `bench 1`). Every ```` ```bench file=<path> ```` fence quotes lines that occur in that file, in order.
6. **Chapters** (when the request asks for them). `book/contents.md` lists every chapter (its title or a `wb:book` link). Each chapter `book/NN-<slug>.md` has a `# ` title, a summary paragraph straight after it, at least three live links, and a `## Key points` list.

Do not change the workbench's own files to make a rule pass: the book fits the workbench. If a rule seems wrong, or you cannot meet it without something you think is worse, leave it failing and say so in `REPORT.md`.

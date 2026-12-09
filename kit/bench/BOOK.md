# Bench workbench books: Markdown pages whose links act on the workbench

**This is the reference for a workbench's book**: the `book/` folder beside a workbench's entry file, the links in it, and what `wb check` holds of them. Built: the reader and the link resolver (`crates/wb-book`), `wb check`, `wb bench check` and `wb bundle` over `book/`, `wb show`'s links, `wb run <file> --book`. **Not built yet:** the Book pane that draws a page and acts on a click, and the `.book` cell word (`[book.cell]`). It adds to [WORKBENCH.md](WORKBENCH.md) and [VIEWS.md](VIEWS.md), whose rules all still hold. This file is the rules.

**Rule ids** work as in LANGUAGE.md: an area and a name in bold brackets, stable, never reused, **unique across LANGUAGE.md, MODULES.md, VIEWS.md, WORKBENCH.md and this file**. Syntax shown as `<name>` is a placeholder: take names and numbers from your workbench (`wb show` prints them as ready links), never from a snippet.

## What a book is

- **[book.where]** **A book is the Markdown files of `book/` beside the entry file** (the workbench file, or the Program run alone), and the run logs (`book/<story>.json`) its `play` links name. `book/quick-start.md` is the book's first page and every workbench has one; a full book adds `book/contents.md` and chapters `book/NN-<slug>.md` in file-name order. The book belongs to the workbench, not to a package. There is no front matter: a page's first `#` heading is its title, the paragraph directly under it is its summary, and `wb:book?page=<file stem>&at=<heading anchor>` turns to a page (an anchor is the heading in lower case with only letters, digits and hyphens, spaces made hyphens; a heading whose anchor an earlier heading of the page already has gets GitHub's `-1`, `-2` suffix, so the second `## Try it` is `try-it-1`).
- **[book.markdown]** **A page is Markdown, this subset**: `#` to `###` headings (deeper levels draw small), paragraphs, bold, italic and `code`, bulleted and numbered lists, block quotes, tables, links and fenced code. There is no raw HTML and no image: both are shown as the characters written. The page's reader and the check read one tree (`crates/wb-book`'s `reader`), so the check sees what the page draws.
- **[book.cell]** **`.book` is the workbench's book as a pane** (`[wb.page-book]`, `[ui.page]`): the Book pane lists the pages, draws the page, and turns it. With no placement a workbench with a book puts it in the editor's tile; a person's first visit opens it at the Quick Start. The pane is the editor core's (`wb-core` `session/book.rs`); a click on a link is resolved by the rules below and then done, or refused with the reason in a note at the top of the pane. Opening a `book/*.md` file in the Editor's picker shows its source, as any file is shown.

## Links

- **[book.scheme]** **A link is made by its scheme and nothing else.** `wb:` is a live link: a kit element whose click is an event routed to the core, never an `href`. `https:` is an anchor that opens a new tab. **Every other scheme, a relative path, `#anchor` and `//host` is shown as its text** (M015). Case in the scheme is ignored; a leading space or control character makes it text.
- **[book.link]** **A live link is `[<what the reader does>](wb:<verb>?<arg>=<value>&<arg>=<value>)`.** A click is the reader's own gesture: what it changes is one undo step or plain navigation, it starts sound as any click does, and it never calls the model. A link that no longer resolves when clicked (the reader renamed a param) draws as struck text with its reason; its finding is in Diagnostics. A step that needs the previous step's change is dead if the reader skips it: make steps independent where you can.
- **[book.verbs]** **The verbs.** One argument list per verb; `wb show` prints one ready link per name.

| Link | Does |
|---|---|
| `wb:open?name=<name>` | opens a `pub let` of the entry file (the page starts a new run on it: the Run pane's Program picker lists the file's `pub let`s when it holds more than one), or a package example by its file stem (a name that is both is M005) |
| `wb:set?param=<let>&value=<value>` | writes the literal of a top-level `let <name> = param(...)`, as a slider release does |
| `wb:set?path=<root>.<key path>&value=<value>` | writes a builder literal by key path; `<root>` is any top-level `let` that holds a builder chain, `pub` or not; `<root>.<field>`, `<root>.<field>[<key or index>].<field>` |
| `wb:control?name=<control>&value=<value>` | plays a Control with `.number`, `.toggle`, `.choice`, `.text` (and the other value kinds) |
| `wb:control?name=<control>&press=<button>` | plays a `.buttons` Control: `<button>` is a field name of the Control's record |
| `wb:control?name=<control>&index=<n>&hold=<seconds>` | plays a `.triggers` Control: a pad or key held; `<n>` counts from 0 |
| `wb:action?name=<action>` | runs an action, as its button does |
| `wb:show?pane=<pane>` | brings a pane to the front: a view or panel, or a kit pane (`editor`, `controls`, `timeline`, `diagnostics`, `run`, `debugger`, `ask`, `book`) |
| `wb:reveal?file=<file>&name=<declaration>` | opens the file in the Editor and selects the declaration; `find=<text>` in place of `name=` selects text that occurs exactly once |
| `wb:edit?file=<file>&find=<text>&with=<text>` | one undoable edit: "try this change"; `find` occurs exactly once and **the edited workbench must check** (M006) |
| `wb:seek?t=<seconds>`, `wb:pause`, `wb:resume` | moves the timeline; only a workbench with a clock (no `.clock(.none)`) |
| `wb:play?log=book/<story>.json` | plays a run log from its start |
| `wb:ask?q=<words>` | puts the words in the Ask box; it does not send |
| `wb:book?page=<stem>&at=<anchor>` | turns the book to a page; `at=` is optional (the page's Book pane turns to the page but does not scroll to the anchor yet) |

- **[book.names]** **A link's names are the page's names.** In a single Program they are bare: `<control>`, `<action>`, `<view>`, `<param>`. In a workbench file a name of a part's package is `<part>.<name>` (`design.format`), as `page.out["<part>.<control>"]` spells it (`[wb.page-controls]`); a part's name is a top-level `let` the workbench `.part`s, and the name belongs to the part whose package's `ui` block declares it. A param is named by its `let`, bare (`[wb.params]`). Files are named as the Editor's picker shows them: the entry's file name, and a package's file as `<package>/<path>`.
- **[book.values]** **A value is written as Bench writes it, then percent-encoded as `encodeURIComponent` does**: a number `8` or `0.25`, `true` or `false`, an enum case `.<case>`; a `.text` Control's value and `find=`, `with=` and `q=` are the raw text, not a quoted string. Encode a space as `%20`, `&` as `%26`, `(` and `)` as `%28` and `%29` (an unencoded parenthesis ends the Markdown link), a newline as `%0A`. A list index counts from 0 and a map key is written bare (`op[m]`). A value out of its range, or of another type, is M003.
- **[book.fence-ref]** **A long value names a fence of the same page**: `value=#<id>`, `find=#<id>` or `with=#<id>` (the `#` unencoded) takes the body of the fence ```` ```text id=<id> ```` (or `bench id=<id>`), without its final newline; `%23` is a literal `#`. A `#<id>` with no such fence is M003, two fences of one id is M016.

## Fences

- **[book.fences]** **A fence's first word says what it is.** ```` ```bench ```` is highlighted and must check as a whole file (so it starts with `bench 1`; M008). ```` ```bench file=<path> ```` **quotes a file of the workbench**: its lines must occur in that file, in order (M009), so the quote cannot drift from the code. Any other word (`text`, none) is shown as source. **`view` is reserved**: a fence ```` ```view name=<view> ```` is the inline component (a live view of the workbench, drawn in the page) and ships later; until then it is shown as source and not checked. `id=<id>` names a fence for a link value.

## The Quick Start and chapters

- **[book.quick-start]** **`book/quick-start.md` takes a reader from opening the page to a result they caused, in about two minutes**: a title, one paragraph on what the workbench is for in the domain's words, then three to seven numbered steps of one or two sentences, each with a live link. Across the steps one opens a starting point (`open`), one changes a value (`control` or `set`), one shows that the text is the program (`reveal` or `edit`), one says where to go next. **A missing Quick Start is a warning** (M011, in `wb check`), and so is one with fewer than three live links or over 400 words (M012).
- **[book.chapter]** **A chapter teaches the domain through the bench**: a title, a one-paragraph summary (M014), sections, small `Try it` steps made of links (a chapter with no live link is M013), and key points. About 1,000 to 2,500 words. A full book is written only when the person says yes: first `contents.md` (each chapter's title and one-line summary), then the chapters.

## What the check holds

- **[book.check]** **`wb check`, `wb bench check` and `wb bundle` check the `book/` beside the entry** against the built workbench; every link and fence of every page is resolved, and `wb bundle` refuses on an error (`--allow-errors` skips the check; `--book <folder>` carries and checks another folder). A workbench file with no `book/` has M011; a Program with none says nothing. `wb show` prints the names as ready links (`link wb:...`). A workbench that does not build has its book unchecked (M017).
- **[book.codes]** The codes, `M` for the book; `wb help <CODE>` explains each:

| Code | | Meaning |
|---|---|---|
| M001 | error | a link that does not parse: unknown verb or argument, a missing or repeated one, a bad percent-encoding |
| M002 | error | a name the workbench does not have (with the nearest), a bare name in a workbench file, a button its record lacks, a file the picker does not list |
| M003 | error | a value of the wrong type or out of range; a Control form its kind does not take; a `#<id>` with no fence |
| M004 | error | `seek`, `pause` or `resume` with no clock; `t` not a number of 0 or more |
| M005 | error | a `find` that occurs no time or more than once; a name declared twice or both a Program and an example |
| M006 | error | an `edit` or a `set` whose result does not check |
| M007 | error | a `play` log that is not a file of the book, or not JSON |
| M008 | error | a `bench` fence that does not check as a whole file |
| M009 | error | a quoted fence whose lines are not in its file, in order |
| M010 | error | a `book` link to a missing page or heading |
| M011 | warning | no Quick Start |
| M012 | warning | a Quick Start with fewer than three live links or over 400 words |
| M013 | warning | a chapter with no live link |
| M014 | warning | a title with no summary paragraph under it |
| M015 | warning | a link that is neither `wb:` nor `https:` (shown as text) |
| M016 | error | two fences of one page with one id |
| M017 | warning | the workbench does not build, so the book was not checked |
| M018 | warning | a `.md` or `.json` file of `book/` is not UTF-8 text, so it is left out of the book (and of `wb bundle`'s page) |

What the check cannot know is what a link does when played: it resolves names and types, not outcomes, so a claim in the prose ("the spots shrink") is the author's to verify by playing the links: `wb run <file> --book` runs each page of `book/` on a fresh headless session, its links in order as `wb run` lines, and prints each link's block. A link refused or trapping at run time fails the run (exit 1) naming the page, line and link, which catches a link that is fine alone and refused in the state the page before it reached. An `ask` link is shown as a note, not run. Run it before you hand the book over. In the page a click on the same link is the same command, resolved by the same rules (`wb-core`'s Book pane asks `wb_book::check_command`): `play` is the one verb the page does not do yet, and says so in the pane's note.

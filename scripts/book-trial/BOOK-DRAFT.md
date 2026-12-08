# The book: a Quick Start and chapters, linked live into the bench (draft)

A workbench carries a book: Markdown pages that teach its **domain** (optics, sound, a grammar, an epidemic), not the kit. Every page holds live links: a click opens a Program, sets a value, plays a Control or shows a pane, and the reader sees the result at once. Every workbench has a Quick Start; a full book is written only when the person says yes.

## Where it lives

```
<project>/
  <entry>.bench
  packages/...
  book/
    quick-start.md      required; the book's first page
    contents.md         a full book's contents: each chapter's title and summary
    01-<slug>.md        a full book's chapters, in file-name order
    02-<slug>.md
    <story>.json        optional run logs a play link replays
```

The book belongs to the workbench (the entry file), not to a package. No front matter: a page's first `# ` heading is its title and its first paragraph is its summary.

## What it is written in

Markdown: `#` to `###` headings, paragraphs, bold and italic, `code`, numbered and bulleted lists, block quotes, links and fenced code. No raw HTML, no images, no tables, no maths.

- A `wb:` link is live (below). An `https:` link opens a new tab. Any other link is shown as plain text.
- A ```` ```bench ```` fence is highlighted and must check as a whole file, so it starts with `bench 1`.
- A ```` ```bench file=<path> ```` fence quotes a file of the workbench: its lines must occur in that file, in order, so the quote cannot drift.

## Live links

A live link is a Markdown link whose target is `wb:<verb>?<arg>=<value>&<arg>=<value>`. Inside a value, percent-encode a space as `%20`, `&` as `%26`, `(` as `%28` and `)` as `%29` (an unencoded parenthesis ends the Markdown link). A value is written as Bench writes it: `8`, `0.25`, `true`, `.calc` for an enum case.

```
[<what the reader does>](wb:<verb>?<arg>=<value>)
```

A click is the reader's own gesture: what it changes is one undo step or plain navigation. A link never calls the model.

**The core six** (enough for a Quick Start):

| Link | Does |
|---|---|
| `wb:open?name=<name>` | opens a `pub let` of the entry file, or a package example by its file stem |
| `wb:set?param=<let>&value=<literal>` | writes a top-level param's literal in the text, as a slider release does |
| `wb:set?path=<program>.<key path>&value=<literal>` | writes a builder literal by key path (`<program>.<field>`, `<program>.<map>[<key>].<field>`, `<program>.<list>[<index>]`), as a Control with `to:` or a grip writes it |
| `wb:control?name=<control>&value=<value>` | plays a Control as a person would: `value=` for a `.number`, `.toggle`, `.choice` or `.text`; `press=<button>` for one of `.buttons`; `index=<n>&hold=<seconds>` for one of `.triggers` (a held pad or key) |
| `wb:show?pane=<pane>` | brings a pane to the front: a view or panel of the workbench, or a kit pane (`editor`, `controls`, `timeline`, `diagnostics`, `ask`, `book`) |
| `wb:reveal?file=<file>&name=<declaration>` | opens the file in the Editor and selects the declaration; `find=<text>` in place of `name=` selects text that occurs exactly once |
| `wb:book?page=<file stem>&at=<heading slug>` | turns to another page of the book; `at=` is optional |

**The rest**, for chapters:

| Link | Does |
|---|---|
| `wb:edit?file=<file>&find=<text>&with=<text>` | one undoable edit to the text: "try this change"; the edited text must still check |
| `wb:action?name=<action>` | runs an action, as its Run-pane button does |
| `wb:seek?t=<seconds>`, `wb:pause`, `wb:resume` | moves the timeline (a workbench with a clock) |
| `wb:play?log=book/<story>.json` | plays a run log from its start: a scripted story |
| `wb:ask?q=<words>` | puts the words in the Ask box; it does not send |

`set` always writes the text: the change shows in the Editor, survives a reload and undoes like any edit. In a workbench file, a part's names are scoped `<part>.<name>`.

Every name comes from the workbench's own sources: its `pub let`s, `param`s, builder fields, `control` and `action` declarations, the `fn` views in its `ui` blocks, its files and declarations. Read them there.

## The Quick Start (`book/quick-start.md`)

From opening the page to a changed result the reader caused, in about two minutes.

```
# <title>

<one paragraph: what this workbench is for, in the domain's words>

1. <what to do, with a live link>. <what to see>.
2. ...
```

- Three to seven numbered steps, each one or two sentences with at least one live link.
- Across the steps: one opens a starting point (`open`); one changes a value (`control` or `set`); one shows that the text is the program (`reveal` or `edit`); one says where to go next (another Program, the Ask box, the book's chapters).
- Nothing about the kit itself (the dock, the timeline) beyond what a step needs.
- At most about 400 words.

## A full book

Only when the person says yes. First write `book/contents.md` (each chapter's title and a one-line summary) for the person to confirm; then the chapters.

Each chapter:

```
# <title>

<summary: one paragraph>

## <section>

<prose that teaches the domain>

### Try it

1. <a small, timed step with a live link>. <what to see>.

## Key points

- <a point>
```

- Teach the domain through the bench; the reader should come away knowing the subject, not the page.
- About 1,000 to 2,500 words; 5 to 15 chapters for a whole book.
- Every chapter holds live links; each `Try it` step has one.

## What the check holds

The check reads every page and resolves every link against the checked workbench.

**Errors:** an unknown verb or argument; a name that does not exist; a value of the wrong type or out of its range; a `seek` in a workbench with no clock; a `find` text missing or found more than once; an `edit` whose result does not check; a log that does not play; a `bench` fence that does not check; a quoted fence whose lines are not in its file; a `book` link to a missing page or heading.

**Warnings:** no Quick Start; a Quick Start with fewer than three live links or over its length; a chapter with no live link; a page with no summary paragraph; a link that is neither `wb:` nor `https:`.

# The book: a Quick Start, and a full book when the person wants one

A workbench's book is Markdown pages in `book/` beside the entry file, whose links act on the page: a click sets a value, plays a Control or opens the code. The page shows it in a Book pane, which opens at the Quick Start on a person's first visit. Every workbench gets a Quick Start. A full book is for the person to choose.

    First:  the page works (`wb bench check --deny-warnings` is `ok`), then offer the book
    Learn:  `reference/BOOK.md`: every link verb, the fences and the M codes
    Help:   `wb help M003` explains a code; `wb run <file> --book` plays every link

## Offer a full book, then write what they choose

Ask once, after the page works and before you hand it back, in one sentence: a full book is a contents page and chapters that teach the domain through the workbench, and you will write a short Quick Start either way. Skip the offer only when the person has already answered. A reply of no, or no one to ask (a non-interactive run), is **no**: write the Quick Start, say in your hand-back that a full book is available, and write none.

- **No (or no answer): `book/quick-start.md` alone.**
- **Yes: the Quick Start first (it is the book's first page), then `book/contents.md` (each chapter's title and one-line summary), then the chapters** `book/<NN>-<slug>.md`, in file-name order.

## The Quick Start

A title, one paragraph saying what the workbench is for in the domain's words, then three to seven numbered steps of one or two sentences, each with one live link. Under 400 words. Across the steps: one opens a starting point, one changes a value so the result moves, one shows that the text is the program, one says where to go next. A page that starts empty, or lives on one file the person brings, has no preset value to move: its moving step adds the first one instead — the entry a person types, the file they drop in — and that input is its starting point.

```bench-shape
# <Title>

<What this is for, in the domain's words.>

1. [<do this>](wb:open?name=<Program name>) <what the person sees>.
2. [<change this>](wb:set?param=<param let>&value=<number>) <what moves, and why>.
3. [<see the text>](wb:reveal?file=<file>&name=<pub let>) <the picture is drawn from these lines>.
4. Go further. [<next step>](wb:book?page=<page file stem>)
```

Take every name from the workbench, not from memory: `wb run <file> < /dev/null` begins with `names`, and `wb show <workbench>.bench` prints one ready link per name (`link wb:...`; a workbench file only). A link is a `names` row: its verb, then its arguments joined by `&`. A value is written as Bench writes it, percent-encoded (`%20` a space, `%26` `&`, `%28` `%29` parentheses). Link verbs for a Quick Start: `open`, `set` (a `param=` or a builder's `path=`), `control`, `show`, `reveal`, `book`; the rest (`edit`, `play`, `seek`, `ask`, `action`) are in the reference. Make each step stand alone: a person may skip one.

## A chapter

A title, a one-paragraph summary directly under it, sections, small "Try it" steps of links, and key points. 1,000 to 2,500 words. A chapter teaches an idea of the domain by changing the bench; a link with no result the reader can see is a wasted click. A fence ```` ```bench file=<file> ```` quotes lines of a workbench file and must match them in order, so a quote cannot drift.

## Check it

`wb check <workbench>.bench` (or `wb bench check <program>.bench`) resolves every link of `book/` against the built workbench: a wrong name, a value out of range or an `edit` whose result does not check is an error (M001 to M010), and `wb bundle` refuses the page. A missing Quick Start, one with under three live links or over 400 words, a chapter with no link, a title with no summary and a link that is not `wb:` or `https:` are warnings (M011 to M015): fix them. `wb run <file> --book < /dev/null` then plays each page's links in order on a fresh session and fails on a link refused in the state the page before it left; `--book` does not end the run, which goes on reading commands from stdin, so redirect it when only the book is to play. The check cannot tell whether the prose is true ("the bars shrink"): read the printed `edit` and `view` rows and make the sentence say what they show.

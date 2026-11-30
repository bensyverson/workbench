## Difficulty

**2**: the wires, edge, stack and page tree each follow directly from a page, but I had to guess how `layout`'s `role` names a face, and nothing can be run.

## What I wrote and why

| Line | Why this way |
|---|---|
| `.face(body)`, `.face(heading)` | Hands each face Program to `layout`, which declares the `metrics.<face>` members. Holding runs and wires nothing. |
| `.text({ role: "heading", … })`, `.text({ role: "body", … })` | Names a face as text because `refs/layout.md` shows a quoted string (see below). |
| `.part(body).part(heading).part(book).part(figure).part(caption)` | The faces are held by `book` and are also parts, because their outputs are wired and their views shown. |
| `.wire(body.out.measures, book.in.metrics.body)` | The face's value output to the member for that face. The record fields match, so there is no `rename` or `set`. The member handle is taken from `book` after `.face(body)` has declared it. |
| `.wire(heading.out.measures, book.in.metrics.heading)` | The same for the heading face. `.wireEach` is for `to` families, and `metrics` is an input family. |
| `.edge(caption.frame.card, figure.frame.plot, { scale: 1, anchor: ["center", "max"] })` | Puts the card's bottom center on the plot's bottom center. `scale: 1` because both are in pixels and a picture of text wants 1. An anchor avoids computing an offset from 320, 200, 240 and 32. |
| `.clock("none")` | Nothing animates, and all four packages step only on demand. |
| `{ share: 2, cell: book.view.pages }` | The layout's own pages, in the widest place. |
| `{ share: 1, cell: { dir: "column", … } }` | Specimens and figure beside the pages. |
| `{ tabs: [body.view.specimen, heading.view.specimen] }` | One specimen at a time. I named the views rather than the parts so that what is placed is explicit. |
| `{ stack: [figure.view.figure, …] }` | The figure is first, so it is at the bottom and its frame is the box. |
| `{ view: caption.view.caption, hits: "none" }` | The default, `"marked"`, would let the link (an `a` with an `href`) take presses. `"none"` is the only value that gives up the whole box. |
| `.source("https://example.com/pages-per-day")` | The caption's own link. The task gives no address, so this is a placeholder to replace. |

The page tree is a literal at `.show`, so its shares can be edited from the page. The words, bar numbers, page size, family names and weights are also my placeholders.

## Where the pages made me guess

- **`role`.** `refs/layout.md`: `.text({ role: "<a face's name in this file>", words: "<words>" })`. `API.md`: "Wherever else a Program already held is named (inside a shape, or in another slot), write `ref("<ns>")`: at the call it takes the Program itself … never its name as text (B004, with the fix)". If `layout` declares `role` with `ref()`, my two lines are refused and should read `role: heading` and `role: body`. If it declares it as a string, the text is right. R4 leans toward the first, and the package's reference toward the second. I followed the reference. This was my biggest guess.
- **"A face's name".** I took it to mean the Program's opening name (`face("body")`), not the `const` or the `.family(…)`. I made the opening name and the `const` the same.
- **Held and also a part.** `draft-api.md`: "Every other Program the code opens must be handed to `.part` (or to a Program that holds it)". The "or" could read as one or the other. I did both for the faces, taking it that B002 ("handed to `.part` twice") does not count `.face`.
- **`.clock("none")` and the first measurements.** "the run steps only when an input arrives". The workbench has no inputs from a person. I assumed that each face's `measures` reaches `book` at the start, and again after a rebuild. No page I read says so for a value output under this clock. If it does not, the pages are never set.
- **The link.** The task says the caption "links to the figure's source" and also that it takes no pointer press, "its link included". I took this to mean the link is drawn and real but cannot be clicked. `draft-api.md` says `"none"` takes "no hit", and says nothing about the keyboard, so I cannot say whether a person can still follow it by Tab and Enter.
- **Hover.** "`"none"` | the view takes no hit": I assumed this covers hover too, so the figure's tooltips work under the caption.
- **Anchor array.** `anchor: [<x anchor>, <y anchor>]` is described under `.frame` for `kit/compose`. I used it in `.edge`, since `draft-api.md` says edges and anchors mean what `API.md` says.
- **`($) =>`.** "A workbench has no params." I kept the snippet's `($)` and never read it.

## What I wrote as text

- `role: "heading"` and `role: "body"`: these name face Programs that I hold as consts (see above).
- Not references to anything in the workbench, so plain data: the Program names, `"row"` and `"column"`, `"none"` (clock and `hits`), the anchor words, the words, the family names and the web address.

## What I wanted to write and could not

- **Tab labels.** Both specimen tabs come from a view labelled "Specimen". I found no way in the tree to label them "Body" and "Heading", and the pages do not say whether the page adds the part's name.
- **A link that is reachable but does not cover the figure.** `hits` is per view, with no way to say "the link takes presses, the rest does not" other than `"marked"`, which this task rules out. A caption placed below the figure would keep both, but the task wants it drawn over.
- **A face's role by handle**, if `role` really is text.

## Who is in control

Things that happen although no line of my file states them:

- `layout` sets lines from whatever arrives on `metrics.*`. When this happens, and what its pages show before then, is up to the package.
- The faces compute `measures` themselves. A changed cut or family reaches the pages only through the two wires.
- Dragging a bar changes it, because `chart` declares Grips. By the kit's Grip rule, I expect the release to rewrite the number in `.bars([…])` in this file.
- Hovering a bar shows its number: that is `chart`'s view.
- The first tab is presumably the one shown at the start.
- Each view's size, scrolling and `fit` come from its package and the host. The edge uses the packages' extents.
- The card box scales with the plot, but its text does not (`API.md`: "a conversion never scales glyphs"). In a small cell the words may overflow it, and my file cannot set their size.
- The caption still hides whatever part of the bars lies behind its words. It takes no presses, but it can cover them from sight.

Things its author could not change by editing one line:

- **A face's name.** It appears in `face("…")`, in `role: "…"` and in the handle `book.in.metrics.<name>`, plus the `const` if kept matching.
- **The caption's look, the specimen's tab label and the pages' drawing.** These belong to the packages.

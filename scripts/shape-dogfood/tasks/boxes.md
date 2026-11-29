# The task: a language for a page of boxes

Build, on paper, a small language with the kit for laying out one printed page. You write the Dialect, the Grammar and three Programs; nothing is run.

What a person says with it:

- **Styles.** A page has named styles. A style gives a margin and a leading, both numbers above zero.
- **Flows.** A page has named flows of text (the body, the footnotes, a sidebar). A flow is only a name here.
- **Boxes.** A page is made of boxes. A box has a share of its parent's room (a number above zero). It either holds one flow, or it holds other boxes, laid out across or down. A box may name a style. Boxes go inside boxes to any depth a person needs.

The three Programs:

1. A title page: one box holding the body flow.
2. A body page: two columns of the body flow, and inside the second column a sidebar box under the text.
3. A page with a header across the top, footnotes across the bottom, and between them a body that is nested at least four boxes deep, with two styles in use.

Mistakes the language should refuse, each with a message that says what to write: a style or a flow no Program declares; a flow held by two boxes; a flow held by no box; a box that holds both a flow and other boxes; a share of zero.

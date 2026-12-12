# Page layout: type in a box

A Bench workbench that sets text. You type, pick a face, and the page breaks the words into lines and pages from the face's published letter widths. Spec: [COMPLETE.md](../gallery/page-layout/COMPLETE.md).

```sh
wb bundle examples/page-layout/page-layout.bench --title "Page layout" --out page-layout.html
```

`page-layout.bench` is the workbench file: three faces (Times-, Helvetica- and Courier-like widths), the box and type settings, the text, and one wire carrying the typeface's metrics table into the setter.

| Package | Holds |
|---|---|
| `packages/typeface/` | `Typeface` and `Cut`: faces as runs of equal advance widths; width, tracking, line spacing, word space; one character's width; the specimen grid. Its one output is `metrics` |
| `packages/setter/` | `setter.bench`: the `Setter` builder, its Controls, the proof and the drag sheet. `layout.bench`: words, lines and pages from a metrics table (first fit, balanced, justify, the no-lone-line rule, hyphenated cuts of a long word), with no view and no state |

Neither package imports the other; the two `Metrics` records are the same shape and the wire checks them structurally. Tests: `crates/wb-core/tests/it/page_layout.rs`, whose numbers are the retired JS setter's (`git show f17fc1ef:examples/gallery/page-layout/setter/layout.js`).

## Traps

- **A drawn word is wider or narrower than the layout says** → the view has no `textLength`; each cut's `family` must name a font whose widths are the table's, or the words drift. (confirmed 2026-12-12)
- **A drag writes `.measure(130.000038655599)`** → a Grip writes the value the pointer gives, with no step; the Control's `step` does not apply to it. (confirmed 2026-12-12)

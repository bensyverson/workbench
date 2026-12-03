# What a person would expect

Checked with `./wb.sh check` and `./wb.sh run` from the task folder. Nothing was looked at in a browser, so anything about pixels, dragging or typing feel is built and declared but unseen.

- [x] Type in a box and watch the lines and pages reflow as I type. (`--input page.out.book.write`; the textarea itself is unseen)
- [x] Change the measure and the page height by dragging on a page, or with sliders. (Grips and `wb-param` sliders pass the check; a changed param reaching the layout was shown with a temporary param wire into `size`; the drag is unseen)
- [x] Switch between faces with visibly different widths, and see the text reflow. (typewriter at width 1.3: 17 lines and 1 page become 31 and 2)
- [x] Adjust the face: width, tracking, line spacing, word space.
- [x] Change one character's width and see every line that uses it move. (the table changes; the layout reads the table)
- [x] Change type size, margin, alignment (left, justified, centered, right), indent, paragraph gap.
- [x] Compare first-fit with balanced line breaking. (at a measure of 90 pt, justified, the loosest space goes from 9.0 to 7.0 times; they often agree on short texts; one setting at a time, not side by side)
- [x] No lone first or last line of a paragraph on a page (can be switched off). (test `no-lone-line`)
- [x] A word longer than the measure breaks instead of spilling out. (test `long-word-breaks`)
- [x] See every page drawn as SVG, with counts of pages and lines. (the first 40 pages are drawn)
- [x] Drawn words occupy exactly the widths the font published. (`textLength` on each word; unseen. The letter shapes are the browser's own font)
- [x] Neither package imports the other; only data crosses.
- [x] Mistakes in a face or layout Program are refused with a clear message. (refusals F001, F003, R001, R004)
- [ ] Hyphenation by syllable: not built. Only words longer than the measure are cut.
- [ ] Dragging on the page that shows real type: the draggable sheet shows words as gray bars (see the report).

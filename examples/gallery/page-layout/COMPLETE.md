# What a person would expect

The workbench is `examples/page-layout/` (`page-layout.bench`, packages `typeface` and `setter`). Checked with `wb check`, `wb run page-layout.bench --diagnostics --layouts --size 1400x900`, the tests in `crates/wb-core/tests/it/page_layout.rs` (a script of Controls, presses and Grip drags on the page's own core; the expected counts are the retired JS setter's for the same text, widths and settings) and one screenshot of the bundled page at 1400x900 through `sleepy` (headless WebKit, 2026-12-12). **Seen in the screenshot:** the Pages tab (one justified Times-metric sheet, facts line, no overlapping words), the text box, the Controls and Specimen tabs, the Book pane. **Not seen:** the Drag the page tab in the page (its markup was drawn in WebKit on its own), a drag by a real pointer, typing in the box and the second page onward. Those are built and run headless, and unseen.

- [x] Type in a box and watch the lines and pages reflow as I type. (`control name=book.write`; the textarea in the page was seen but not typed in)
- [x] Change the measure and the page height by dragging on a page, or with sliders. (Controls and `drag grip=book.measure` write `.measure(...)` in the Program; the drag was run headless, not by a pointer)
- [x] Switch between faces with visibly different widths, and see the text reflow. (typewriter: 17 lines on 1 page become 24 on 2)
- [x] Adjust the face: width, tracking, line spacing, word space.
- [x] Change one character's width and see every line that uses it move. (`e` 600 wider: 20 lines, loosest space x4.88, the sketch's own numbers)
- [x] Change type size, margin, alignment (left, justified, centered, right), indent, paragraph gap.
- [x] Compare first-fit with balanced line breaking. (at 90 pt, loosest space x10.96 balanced, x14.28 first fit, as the sketch; one setting at a time, not side by side)
- [x] No lone first or last line of a paragraph on a page (can be switched off). (a 100 pt page holds 7, 6, 4 lines with the rule and 7, 7, 3 without)
- [x] A word longer than the measure breaks instead of spilling out. (at 60 pt one word is cut with a hyphen)
- [x] See every page drawn as SVG, with counts of pages and lines. (the first 40 pages are drawn; page 1 seen, later pages not)
- [ ] Drawn words occupy exactly the widths the font published. Not built: the view's attributes have no `textLength`, so each word is drawn at its place in the face's CSS font-family and is as wide as the browser's font makes it (seen: Times New Roman against the Times table, no overlap; a face the machine lacks would drift). See the report's gap.
- [x] Neither package imports the other; only data crosses. (one wire, `font.out.metrics` to `book.in.metrics`; each package keeps its own `Metrics` record, which the wire checks structurally)
- [x] Mistakes in a face are refused with a clear message. (typeface `check`: a title used twice, a `start` naming no face; the setter has no mistake its ranges do not already refuse)
- [ ] Hyphenation by syllable: not built. Only words longer than the measure are cut.
- [ ] Dragging on the page that shows real type: the draggable sheet shows words as gray bars; the Pages tab shows type but has no handles.

# Page layout

A text setter. You type in a box, pick a face, and the page breaks your words into lines and pages from the face's published letter widths. Change the box, the type or one letter's width, and every line that depends on it moves.

1. [Open the setter](wb:open?name=typesetting). Pages shows your text as sheets, with a count of pages and lines; Drag the page shows the first sheet as gray bars with two orange dots.
2. [Set it ragged](wb:control?name=book.align&value=.left) instead of justified, then [justify it again](wb:control?name=book.align&value=.justify). The loosest space in the facts line is how far a justified line stretched.
3. [Narrow the measure](wb:control?name=book.measure&value=110). Lines shorten, words that cannot fit are cut with a hyphen, and the text runs onto more pages. You can also drag the right dot on Drag the page.
4. [Compare the breaking](wb:control?name=book.breaks&value=.firstfit) with the balanced one: first fit fills each line greedily; balanced spreads the leftover room over the whole paragraph.
5. [Widen the letters](wb:control?name=font.widen&value=1.4) of the face, or click a face in the Specimen to switch to a wider one. Then click a character there and change its width with "Width of the selected character".
6. [Show the Program](wb:reveal?file=page-layout.bench&name=typesetting): every number you moved is a line you can type there.

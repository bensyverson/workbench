# sheet

One printed sheet: a page of boxes, with text set in faces. `import { sheet } from "sheet"`. Its Dialect's name is `sheet`.

A Program: `sheet("<name>").width(<mm>).faces(<face Program>)….page({ <box> })`.

- `width`: the sheet's width in millimeters, the measure the text is broken to.
- `faces`: one or more Programs of the `face` language. A text names its face by the face Program's name.
- `page`: one box. A box is `{ margin?, face?, size?, weight?, text?, across?, down? }`: `margin` in millimeters (zero or more) around the box; a text box has `text` with `face`, `size` (points) and `weight`; a group box has `across` or `down`, a list of boxes. A box holds text or boxes, not both.

| Input | Seam | |
|---|---|---|
| `measures.<face>` (one per face the sheet holds) | `{ unitsPerEm: f64, ascent: f64, descent: f64, xHeight: f64 }` | the face's measurements, required: a face with no wire to it is refused |

It has no outputs. Its state holds the lines of each text, in the order the boxes are read.

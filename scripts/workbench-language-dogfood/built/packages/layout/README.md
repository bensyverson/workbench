# layout

Sets pages of text in typefaces written in another language. `import { layout } from "layout"`.

A Program: `layout("<name>").face(<a face's Program>).page({ width: <millimeters>, height: <millimeters> }).text({ role: "<a face's name in this file>", words: "<words>" })`, with one `.face` per typeface it sets in. It holds its faces and runs none of them: the measurements it sets lines by arrive on its inputs.

| Port | Seam | |
|---|---|---|
| inputs `metrics.<face>` | `{ unitsPerEm: f64, ascent: f64, descent: f64, xHeight: f64 }` | one per face the Program declares, required: the measurements of that face, which the lines are set by |

| Frame | |
|---|---|
| `sheet` | 2 dims, with an extent: millimeters on one page, from its top left corner |

| View | |
|---|---|
| `pages` ("Pages") | drawn in the frame `sheet`: the pages it has set |

No Controls.

Its clock steps only on demand: when something arrives.

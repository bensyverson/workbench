# face

A typeface. `import { face } from "face"`. Its Dialect's name is `face`.

A Program: `face("<name>").family("<family>").cut({ weight: <100 to 900>, slant: <true | false> })`, with one `.cut` for each weight the face has.

| Port | Seam | |
|---|---|---|
| output `measures` | `{ unitsPerEm: f64, ascent: f64, descent: f64, xHeight: f64 }` | the face's measurements, computed while it runs |

It has no inputs and no frames.

| View | |
|---|---|
| `specimen` ("Specimen") | shows its letters; drawn in no frame |

No Controls.

Its clock steps only on demand: when something arrives.

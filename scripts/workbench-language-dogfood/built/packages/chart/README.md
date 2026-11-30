# chart

A bar figure. `import { chart } from "chart"`.

A Program: `chart("<name>").bars([<a number from 0 to 100>, …])`, 1 to 32 of them.

No ports.

| Frame | |
|---|---|
| `plot` | 2 dims, with an extent: pixels from the figure's top left corner, 320 by 200 |

| View | |
|---|---|
| `figure` ("Figure") | drawn in the frame `plot`: the bars. Resting the pointer on a bar shows its number, and each bar can be dragged by its top to change it (each bar is a Grip) |

No Controls.

Its clock steps only on demand: when something arrives.

# GPU task: a patchwork texture

Write `texture.bench`: a small per-pixel language, one file, in which a Program holds the settings of a picture as params and a view draws the picture on the GPU. The picture is a texture a person might lay behind a page: it is not a game and has no state to speak of. You write the whole package (a builder, a state, the `language` block, a `ui` block with a frame and a view); there is no fixture. Your file is the only file you write (plus `scratch-<anything>.bench` files). `view` is built in and `shade` is in your folder under `packages/`; read its code.

## The picture

A patchwork. The plane is cut into square cells. Each cell has its own color, chosen from the cell's two whole-number coordinates (which column and row it is) and a seed, so that the same cell always has the same color and neighbors differ; the colors are soft, none close to black or to white. Along the edges of the cells, a thin darker seam; where two seams cross, a little darker still. Over the whole picture, a gentle brightening toward the middle of the frame, as if lit from the front.

Then, last, once the rest draws: a slow drift of brightness over the picture, from the `shade` package's smooth noise, by an amount a param sets.

## What the person turns

Four params, each a slider the person moves while the picture shows, with a range you choose and explain: the cell size, the seam's width, how far the colors differ from one another, and the seed (a whole number).

## How it is built

The Program **holds the picture's function itself**, as a field of its builder (a function from a point to a color, the draft's `gpu` word on its type), and the view draws it with a `surface`; the params reach it as numbers the surface hands to the GPU. A person must be able to drag a slider without the picture being compiled again. The check script draws the picture on a small grid with the interpreter and says what the shader takes as uniforms.

## What you hand back

`texture.bench` and your report. Draw the patchwork first and run the check; add the drift last. Read `rules.md`.

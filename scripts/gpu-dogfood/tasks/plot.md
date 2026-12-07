# GPU task: a plot of a function of two variables, as bands

Write `plot.bench`: a small plotting language, one file, in which a Program holds a function of two variables and the settings of its plot, and a view draws the plot on the GPU as color bands, with sliders. This is not a game. It is a mathematician's tool: a plot of a thing whose shape the person wants to read.

You write the whole package (a builder, a state, the `language` block, a `ui` block with a frame and a view); there is no fixture. Your file is the only file you write (plus `scratch-<anything>.bench` files). `view` is built in and `shade` is in your folder under `packages/`; read its code.

## The plot

The function is the sum of two waves: one runs along the x axis and one along the y axis, each with its own frequency, and the second is shifted a quarter turn. The plot shows the value of the function at each point of a square of the plane, **in bands**: the range of values is cut into steps of an equal width, each step a flat color, with the colors running along a ramp from cool to warm and starting again when the ramp ends. A thin dark line marks each step's edge. Where the function is exactly at a step's edge the line is on it; the band a value is in must be the same on the interpreter and on the GPU.

The axes are drawn through the origin, with a tick at each whole number and its label; the labels and the axes are the view's own elements, drawn over the plot, not shader work. The square runs from -4 to 4 on both axes, y up.

## What the person turns

Sliders, as native range inputs the view draws and binds to params: each wave's frequency, the band's width, and the shift of the second wave. Moving one redraws the plot and never compiles the shader again. A param's range is yours to choose and explain.

## How it is built

The shader is a lambda written in the view (or a function the Program holds, as you prefer; say which and why), and the view draws it with a `surface` over the square. The check script draws the plot on a small grid with the interpreter and says what the shader takes as uniforms.

## What you hand back

`plot.bench` and your report. Read `rules.md`.

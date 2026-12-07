# GPU task: a lens designer's test chart, seen through the lens

Write `lens.bench`: the per-pixel view of a lens design workbench (Lens Bench). A person has a lens design open and wants to see what it does to a picture: a test chart as the lens would show it, computed for each pixel. This is not a game. It is a design tool's picture, in millimeters, of a thing the design's numbers determine.

The package `lensbench` is in your folder under `packages/` (`view` is built in; `shade` is beside it). `use` them by name; don't change them; read their code. Your file is the only file you write (plus `scratch-<anything>.bench` files). It holds the `ui` block of the fixture's builder, with a framed view that draws a `surface`; no handles, table or other view is asked for.

## What the package gives you

- **The Program `Lens`**: an f-number param and a list of surfaces, front to back. Each surface has a radius (0 is flat), the thickness of the gap behind it, a semi-diameter (the clear aperture), and the index of the glass behind it. All in millimeters.
- **The state `State`**: the lens's effective focal length and back focus (value outputs), the position of each surface's vertex along the axis, and other things this view does not need.
- **A frame `image`**: millimeters across the image plane, the axis at 0, 0. You may declare a frame of your own as well if the view's own units want one.
- A few exported Programs and a function that makes a state, for your scratch files; the check script draws the view on the first Program `wb gpu` finds, which is one of the package's, since your file holds none. The fixture exports its frames: `use` the frame you draw in by name.

## What to show

1. **The chart seen through the lens.** A test chart is a flat picture in front of the lens: a square grid of thin dark lines on a pale ground, every fifth line heavier, with a few solid colored discs on it. For each pixel of the image plane, a ray goes back through the lens, **one surface after another** (the surfaces are a list the view's shader reads), bending at each by the surface's radius and the glass's index, and lands on the chart; the pixel takes the chart's color there. Keep the physics to what you can state in a sentence (a thin surface bending a ray by its power is fine); say in your report what you chose and why. A lens that has no focal length (no surface curved) shows the chart plainly, not blank.
2. **What can be turned.** The f-number is a param of the Program, and the person's slider for it is the one control: it softens the picture (a pixel takes the average of a few nearby rays by an amount that grows with the f-number). The chart's distance from the lens and its size are constants of your file, which you choose and say so. The design itself changes in the Program's text, as it does for every view of the package, so a picture that follows the design is the point.
3. **Where it sits.** The picture fills the image frame, with the axis in its middle; the frame's y runs up. Label it with the effective focal length and back focus, as text drawn outside the surface.

The check script looks for a `surface` in a `pub ui` block and for the f-number's `.value` read. Several of the things above may be refused by the checker today and some of them are known not to be built: the rules say which. Write what the drafts say you should write and report what the checker said.

## What you hand back

`lens.bench` and your report. Read `rules.md`.

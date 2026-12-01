# Your task: a Lens Bench

Build a **Lens Bench**: a workbench for exploring photographic lens designs. It is a Dialect package of your own design, in which a Program declares one lens, and a runtime that traces light through it. Then put it on a page: a workbench file (`workbench.js`) that places the package's views in a docked layout.

This is the sketch it comes from, as its author wrote it:

> ### Lens Bench
>
> #### What:
> A lens design toolkit, allowing users to explore different lens designs in cross-section, seeing a ray-traced path through the lens hitting the film plane. The user should be able to compose lenses from a variety of known optical materials, ideally live-fetching from a real catalog, but otherwise a set of manufacturer-agnostic materials available from multiple sources. The DSL would compose lens elements by size and material, and allow air gaps.
>
> The user should be able to define the size of the imaging area they’re targeting.
>
> For bonus points, a high-quality optimization routine that allows the user to stack-rank the most important properties they’re optimizing for (size, # of elements, spherical aberration, apochromatism) and have the optimizer factor those in and generate new designs.
>
> #### Who:
> Non-professional users who want to intuitively understand optical design, as well as professional users who want to quickly prototype new ideas.
>
> #### How & What they see:
> A lens cross-section, ideally able to be directly manipulated. Able to switch tabs to a performance tab with MTF, axial, all the typical lens charts.

The optimizer is a stretch goal: build it only if everything below is done and you have time. The task below is the rest of the sketch, made checkable.

## What the bench must do

- **A Program declares a lens.** Its surfaces in order from the object side, each with its curvature, its thickness (or the air gap after it), its glass and its size, and where the aperture stop is. How a Program writes that is your design. A person should be able to read a Program and see the lens.
- **The imaging area's size is a param named `sensor`**: the diagonal of the sensor or film, in millimeters. Each example Program declares it. Setting it changes what is traced: the off-axis rays follow the field the imaging area implies at the lens's focal length.
- **Glasses come from a catalog that is a JSON data file of your package.** `prescriptions/glasses.json` holds the glasses the two lenses below use, by six-digit glass code, with their index `nd` and Abbe number `vd`, and its sources. Put a catalog in your package as a JSON file (you may copy that one, and add glasses of your own), name it in your Dialect, and read it in your runtime. A person writes a glass by its name; the catalog supplies the numbers. A view cannot read a package's file: whatever a view needs of the catalog, the runtime puts in the state. The checker scales the numbers in a copy of your data file and expects the runtime's answer to move, so a table copied into a module fails.
- **The bench traces rays** through the surfaces: a fan of rays from an object at infinity, on axis and from the field angle, through every surface to the image plane.
- **A cross-section view.** A view of your package, drawn by a pure function (a module of your package exports a function from the page's snapshot to markup), shows each element's outline, the stop, the image plane and the traced rays reaching it.
- **A person drags a surface's radius in the cross-section**, and the lens, the rays, the EFL, the BFL and the chart follow. A release writes the new radius into the Program's text. The handle is a Grip your UI declares and your markup marks.
- **A second view, the performance tab: an x/y chart.** The kit has no chart view, so your package draws its own as an svg in a second view of the same kind. Which chart is yours to choose: a ray fan (transverse aberration against pupil height), an MTF curve, a spot diagram. Its numbers are computed by the runtime from the same trace as the cross-section and kept in the state; the view only maps them to coordinates. It has a polyline or path of at least eight points (or at least eight circles), both axes drawn, and labels: a title for each axis and tick values. It differs between the two lenses and follows the lens: dragging a radius or playing a Control changes it.
- **It reports the effective focal length (EFL) and the back focal length (BFL)**, in millimeters, paraxial (an object at infinity, measured for the d line, `nd`): show them to the person, and offer them to other packages as value outputs named `efl` and `bfl`. The BFL is the distance from the last surface to the paraxial focus.
- **Controls.** A person plays the lens from a Controls panel. At least one Control changes the trace when played (the aperture, as an f-number or a stop's size, is the natural one); which others there are, and how many, is yours to decide.
- **A docked page.** `workbench.js` places the cross-section and the performance view as tabs of one cell, beside a Controls panel, in a split. The page's Controls come from the kit's generated `controls` view or from a panel view of your package.

## The two lenses

Write two example Programs, each transcribing one published prescription from `prescriptions/` (read each file's `notes` first: they say how the numbers are laid out, and which numbers are published and which the file derived):

- `examples/double-gauss.js` from `prescriptions/double-gauss.json` (a Double Gauss of the Biotar type, f/1.4, from a 1930 patent);
- `examples/sonnar.js` from `prescriptions/sonnar.json` (a Sonnar, f/2, from a 1935 patent).

List both in the manifest's `examples`. You may add more examples of your own. Name each Program with a name that is a JavaScript identifier (letters, digits, `_`, `$`, not starting with a digit): the page plays an example as a part of that name. The prescriptions' `semiDiameter` is the size of each surface; a flat surface is a radius of no curvature, however your Grammar writes that.

## The glue

Write `workbench.js` in your folder: a workbench file that holds one part of your package (a lens of your choice), wires what a person plays on the page to it, and places the docked layout above. It is what the workbench page plays.

## Your hand-in

One package folder in your folder (named by your Dialect's `name`), and `workbench.js` beside it, and `REPORT.md`. `rules.md` says what else.

## What `./check.sh` does

It takes no argument: it checks your folder. It loads your package as the workbench page does (the manifest, the hashes, the imports, the modules, the data files), builds every example, and runs your manifest's tests if you wrote any. Then it plays each of the two prescribed examples alone on the page:

- it reads `efl` and `bfl` and compares each with its own paraxial trace of the published prescription; each must be within 0.5% of the focal length;
- it calls each view's function and reads the markup: some view besides the cross-section (the one a Grip is handed in) must be an x/y chart as above;
- it drags each Grip your view is handed a little, in the view's frame, as a drag of its handle would, until one changes the EFL or what the views are handed;
- it sets the `sensor` param and expects the EFL or what the views are handed to change;
- it plays each Control your UI declares (a number moved toward the far end of its range, a toggle flipped, another choice picked), and expects at least one to change what the views are handed;
- it makes a copy of your package with every number in your JSON data files scaled, and expects the runtime's EFL or BFL to move.

It reads your sources for the network (`fetch`, a URL, a dynamic import) and for Node built-ins, and fails on either. Then it loads `workbench.js` with your package as the page loads a workbench, reads its page tree (tabs holding two of your views, a split, a Controls panel) and plays it for two seconds.

**It runs your views' functions.** For each example and for the glue it calls each view's function on what the view is handed as the run starts, and sends 120 interactions made from your declarations alone (each Control at values across its range and at its ends, each param, each Grip dragged to points in and a little outside the view's frame, and some invalid ones that must be refused), checking after each that nothing threw, that the run reported no error, and that every view's function still passes the kit's render check. A failure prints the interaction it failed after and the shortest sequence that reproduces it.

It fails on any of those, and on any diagnostic the kit or the page gives. Each problem prints with a fix, and a `note:` line per example says what it measured.

**It lays out no page and sees no pixels.** It reads your markup as text. Whether the picture is the lens, and the chart a chart (the right shapes in the right places, legible, not overlapping), is read by a person, in a browser, from your hand-in.

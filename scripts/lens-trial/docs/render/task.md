# Your task: a Lens Bench

Build a **Lens Bench**: a workbench for exploring photographic lens designs in cross-section. It is a Dialect package of your own design, in which a Program declares one lens, and a runtime that traces light through it. Then compose it with a glue and play it on the workbench page.

This is the sketch it comes from, as its author wrote it:

> A lens design toolkit, allowing users to explore different lens designs in cross-section, seeing a ray-traced path through the lens hitting the film plane. The user should be able to compose lenses from a variety of known optical materials, ideally live-fetching from a real catalog, but otherwise a set of manufacturer-agnostic materials available from multiple sources. The DSL would compose lens elements by size and material, and allow air gaps.
>
> The user should be able to define the size of the imaging area they're targeting.
>
> **Who:** Non-professional users who want to intuitively understand optical design, as well as professional users who want to quickly prototype new ideas.
>
> **What they see:** A lens cross-section, ideally able to be directly manipulated.

The sketch also asks for an optimizer and a tab of performance charts. Those are not part of this task; build them only if everything below is done and you have time.

## What the bench must do

- **A Program declares a lens**: its surfaces or elements in order from the object side, each with its curvature, its thickness or the air gap after it, its glass and its size, and where the aperture stop is. How a Program writes that is your design. A person should be able to read a Program and see the lens.
- **Glasses come from a table**, named the way the table names them. `prescriptions/glasses.json` holds the glasses the two lenses below use, by six-digit glass code, with their index `nd` and Abbe number `vd`, and its sources. A person writes a glass by its name; your package supplies the numbers.
- **The bench traces rays** through the surfaces: a fan of rays from an object at infinity, on axis and from the field angle, through every surface to the image plane.
- **Its picture is the cross-section**: each element's outline, the stop, the image plane, and the traced rays reaching the image plane. **The picture is a view your package declares, drawn by a pure function**: a module of your package exports a function that takes what the page hands the view and returns markup as a string, and the kit's own element puts it on the page. It is not a stage, not a Draw output, and not a custom element of your own (rules.md, R7). How a package declares such a view, what the function is handed, how the markup says what a person can drag, click and type into, and what the kit does with it are in the kit's documentation: `docs/kit/API.md` has a section on views, and `docs/kit/view/README.md` is the page on this kind.
- **It reports the effective focal length (EFL) and the back focal length (BFL)**, in millimeters, paraxial (an object at infinity, measured for the d line, `nd`): show them to the person, and offer them to other packages as value outputs named `efl` and `bfl`. The BFL is the distance from the last surface to the paraxial focus.
- **A person drags a surface's radius in the view**, and the lens, the rays, the EFL and the BFL follow. A release writes the new radius into the Program's text. The handle a person drags is a Grip your UI declares and your view's markup marks.
- **A person sets the field angle and the aperture** (the f-number, or the stop's size) from the page, and the traced rays follow. **At least one of the two is also set from inside a view of yours**, by a native input (a slider, a number field) in that view's markup, bound to the Control: the page's generated controls alone are not enough here.

## The two lenses

Write two example Programs, each transcribing one published prescription from `prescriptions/` (read each file's `notes` first: they say how the numbers are laid out, and which numbers are published and which the file derived):

- `examples/double-gauss.js` from `prescriptions/double-gauss.json` (a Double Gauss of the Biotar type, f/1.4, from a 1930 patent);
- `examples/sonnar.js` from `prescriptions/sonnar.json` (a Sonnar, f/2, from a 1935 patent).

List both in the manifest's `examples`. You may add more examples of your own.

## The glue

Write `workbench.js` in your folder: a glue that composes one part of your package (a lens of your choice), wires what a person plays on the page to it, and puts its view on the page. It is what the workbench page plays.

## Your hand-in

One package folder in your folder (named by your Dialect's `name`), and `workbench.js` beside it, and `REPORT.md`. `rules.md` says what else.

## What `./check.sh` does

It takes no argument: it checks your folder. It loads your package as the workbench page does (the manifest, the hashes, the imports, the modules, the data files), builds every example, and runs your manifest's tests if you wrote any. Then it plays each of the two prescribed examples alone on the page, as the page plays a package's example:

- it reads `efl` and `bfl` and compares each with its own paraxial trace of the published prescription; each must be within 0.5% of the focal length;
- it checks the picture is a declared view drawn by a function: your UI declares no stage, your Dialect offers no Draw output, every view names the module that exports its function, and the page places a view of the lens;
- it checks that a native input in some view's markup is bound;
- it drags each Grip your view is handed a little, in the view's frame, as a drag of its handle would, until one changes the EFL or what the view is handed;
- it plays each Control your UI declares (a number moved toward the far end of its range, a toggle flipped, another choice picked), and expects at least two of them to change what the view is handed.

Then it loads `workbench.js` with your package as the page loads a workbench, plays it for two seconds, and checks it places a view of your package.

**It runs your views' functions.** For each example and for the glue:

- it calls each view's function on what the view is handed as the run starts, and fails when the function throws, returns something that is not a string, returns markup that is not well formed, leaves an enabled Grip with no handle, names in the markup something your package does not declare, binds an input that lets through a value its Control refuses, or returns different text for the same input twice;
- it then sends 120 interactions made from your declarations alone (each Control at values across its range and at its ends, text with `<`, `&` and quotes in it, each param, each Grip dragged to points in and a little outside the view's frame, and some invalid ones that must be refused), and after each one checks that nothing threw, that the run reported no error, and that every view's function still passes the checks above. The sequence is the same on every run. A failure prints the interaction it failed after and the shortest sequence that reproduces it.

It fails on any of those, and on any diagnostic the kit or the page gives (a value your view asks for that the kit cannot compute is one). Each problem prints with a fix, and a `note:` line per example says what it measured.

**It lays out no page and sees no pixels.** It reads your markup as text: that it is sound, and that a person can reach what it names. Whether the picture is the lens (the right shapes in the right places, legible, not overlapping) is read by a person, in a browser, from your hand-in. Read your own markup with that in mind.

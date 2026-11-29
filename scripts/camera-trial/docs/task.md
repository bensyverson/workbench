# Your task: a Virtual Camera

Build a small **Virtual Camera**: a workbench that photographs a scene through a lens somebody else designed. You are given a finished Lens package. You write a second package, a language for a scene and a camera, and a glue that joins the two: the lens leaves the Lens package as data on a wire, your camera traces the scene's light through it, and the picture that lands on the film is yours to show. Both packages' views sit on one page, and when a person changes the lens, the photograph changes.

This is the sketch it comes from, as its author wrote it:

> this DSL defines a scene using the Path Tracer's DSL, and a lens via the Lens Bench DSL, and introduces a Camera DSL which allows spectral scenes to be captured *through a lens* designed in the Lens Bench, passing spectral light through the lens and collecting it on the film plane.
>
> **Who:** Users who want to evaluate "real-world" performance of lenses and simulate their optical characteristics prior to production.
>
> **How they interact & what they see:** They should be able to move objects as in the Path Tracer, as well as swapping lenses, optionally entering the lens design module to iterate.

This task is that sketch, reduced. There is no path tracer: the scene is a few lights and flat shapes. Each of them shines at one wavelength, and glass bends each wavelength a little differently, which is the spectral part of the sketch that is kept. Everything is computed on the CPU, in your package's runtime, and the film is a coarse grid of numbers. What is not reduced is the point of it: **a new application made by gluing two languages together.**

## What you are given: `lensbench/`

A complete Lens package, in your folder as `lensbench/`. It is frozen: you compose with it as it is, and change no file in it (rules.md, R3). Read its files to learn it; its Dialect's `ports` say what it offers, each with a note. In short:

- A Program in its language declares one lens, surface by surface (`lensbench/examples/` has two).
- Its view is the lens in cross-section. A person drags a surface there to change its radius, and sets the f-number.
- It offers value outputs. The one you need is **`lens`**: the lens as data, one record per surface, in millimeters. Each record carries the glass behind the surface as two numbers: `index`, its refractive index at 587.6 nm, and `abbe`, its Abbe number, which says how the index changes with wavelength. The port's seam and its note are in `lensbench/lensbench.dialect.js`.

## What you build

**A package of your own design** (its name is yours), in which a Program declares a scene and a camera:

- **The scene**: point lights and simple flat shapes, each at a place in front of the lens, each with the wavelength of its light in nanometers. At least: a point light, and an evenly lit disc facing the lens. How a Program writes them is your design; a person should be able to read a Program and see the scene.
- **The camera**: the film's width and height in millimeters, how many cells across and down it is cut into, and how far behind the lens's last surface it sits.
- **Not the lens.** Your Program declares no lens and your package holds no lens's numbers. Your package declares an input, and the glue wires the Lens package's `lens` output into it.

**The camera traces the scene through the lens**, in your runtime: rays from each source, refracted at every surface the wire delivers (in three dimensions: the film is a rectangle, not a line), stopped where a surface's `semi` says its opening ends, landing on the film. Each cell of the film adds up the light that lands in it.

## Wavelengths

**Each source is traced at its own wavelength.** A glass's index is not one number: it is higher for blue light than for red, so a lens brings each color to a slightly different focus. The wire gives you two numbers for the glass behind each surface, and one formula turns them into the index at any wavelength. Use this formula and no other, so that your trace and the checker's agree.

Write λ for the source's wavelength in nanometers, nd for the surface's `index` and vd for its `abbe`. Three wavelengths are fixed: λd = 587.6 nm, λF = 486.1 nm and λC = 656.3 nm. Then the index at λ is

> n(λ) = A + B / λ²
>
> where B = (nd − 1) / (vd × (1 / λF² − 1 / λC²)) and A = nd − B / λd².

In words: B is the glass's index less one, divided by its Abbe number times the difference between one over λF squared and one over λC squared; A is nd less B over λd squared; and the index at λ is A plus B over λ squared. At λ = 587.6 nm it gives back nd.

**An `abbe` of 0 means the index does not change with wavelength**: use `index` as it is, at every wavelength. Air is sent that way (`index` 1, `abbe` 0). Do not put 0 into the formula.

A number to check your reading against: for nd = 1.64238 and vd = 48, B is 7005.34 and A is 1.62209, so the index at 486.1 nm is 1.65174 and at 656.3 nm it is 1.63835.

**The film** is what your package offers the world:

- a **value output named `film`**: a list of numbers, one per cell, `cols × rows` of them, row by row. A cell's number is all the light it caught, all wavelengths together: one number per cell, whatever the colors of the sources. Value `row × cols + col` is the cell in column `col` (counted from the left, 0 first) of row `row` (counted from the bottom, 0 first), seen looking along the lens's axis from the scene toward the film. A number is the light the cell caught, on any linear scale you like (0 is dark; no value below 0). `checks.json`'s `notes` say exactly which way x and y run and where each distance is measured from.
- a **view of the film**, declared in your package's UI: the photograph, drawn so a person can see where the light fell and what color it was. A cell lit by a blue source looks blue and one lit by a red source looks red. How a wavelength becomes a color on a screen, and how your package holds what the view needs for that, are your design: the checker does not read color, and a person does.

Keep the film small. A coarse grid is the point of the reduction: the checks below use 48 by 32 cells.

## The glue, and the page

Write **`workbench.js`** in your folder: a glue that composes one lens (a Program in the Lens package's language, written in the glue) with one camera of yours and a scene worth looking at, wires the lens to the camera, and puts **both packages' views on one page**: the Lens package's view of the lens, and your view of the film. A person who drags a radius in the lens's view sees the photograph change.

How a package declares a view, how a view gets its data, and how a glue places views on a page are in the kit's documentation (start at `docs/kit/START.md`; `docs/kit/API.md` names the rest). Use what it says and nothing else.

## The checks

`checks.json` describes five small scenes: three through the lens it names under `lens`, and a pair under `chromatic` with a lens and a film of its own. For each, write one glue file under `checks/`, named as `checks.json` names it. Each composes exactly:

- one lens: for the three, the lens `checks.json`'s `lens` names, with the f-number it gives; for the pair, the lens `chromatic` gives surface by surface, written in the Lens package's language;
- one camera of yours with the film that goes with it (`film`, or `chromatic`'s own: its size, its grid, its distance behind the lens);
- a scene holding only that check's `source`, at its wavelength;
- the wire from the lens part's `lens` output into your camera part.

A check glue needs no view.

## Your hand-in

In your folder: `lensbench/` as you were given it; your package folder; `workbench.js`; `checks/` with the three glues; and `REPORT.md`. `rules.md` says what else.

## What `./check.sh` does

It takes no argument: it checks your folder.

- It compares `lensbench/` with the one you were given, file by file, and looks for copies of its files in your package.
- It loads your package as the workbench page does (the manifest, the hashes, the imports, the modules), builds its examples and runs its manifest's tests, if you wrote any.
- It loads and plays each check glue for one second, reads your camera part's `film`, and compares it with its own trace of that scene through the lens on the wire, at the source's wavelength: where the light's center is (within 0.5 mm), and how far it is spread about that center (its RMS radius, within 20% or 0.4 mm, whichever is more).
- The pair under `chromatic` is one point of light, once blue and once red, through a lens that does not correct for color. The two films must differ, each as its own wavelength's trace says: a camera that gives both the same film fails.
- While one check plays, it changes a radius in the lens part, as a person dragging that surface would, and compares your film with its trace of the changed lens.
- It loads and plays `workbench.js` for two seconds, and checks that a lens reaches a camera on a wire and that the film has light on it.

It fails on any of those, and on any diagnostic the kit or the page gives. Each problem prints with a fix, and a `note:` line per glue says what it measured. **It cannot see a page**: the two views, and what happens when a person drags a radius, are read by a person from your hand-in.

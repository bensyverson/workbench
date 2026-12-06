# Workbench task: the survey

Write a workbench file, `survey.bench`, that puts three packages together: a site with samples lying on the ground, a rover that drives over it, and a tally of what was found. All three are in your folder under `packages/` (`site`, `rover` and `tally`); `use` them by name and don't change them. You may read them. Your file is the only file you write (plus `scratch-<anything>.bench` files).

## What the workbench is

A rover is driven over a field. Wherever it stands, a probe of the site stands too, and every sample within the probe's reach is taken. Each sample taken goes to a tally, which counts it and adds up its points. The three packages know nothing of each other; the workbench file is the only place they meet.

## The three packages

**`site`** builds a piece of ground: a reach (a param), a size, a list of samples (each with a position and a worth) and any number of **probes, each declared by a name**. Its language has:

- one **value input per declared probe**, `probe`: where that probe stands, a record of `x` and `y`. Every probe must be fed;
- one **event output**, `taken`: a record of `at` (a record of `x` and `y`) and `worth`, one per sample taken;
- one **value output**, `left`: how many samples are not yet taken.

**`rover`** builds a rover: a speed (a param), the field's size and where it starts. Its language has:

- one **event input**, `drive`: the four drive buttons;
- one **value output**, `at`: where the rover stands, a record of `x` and `y`.

**`tally`** builds a tally with a title. Its language has:

- one **event input**, `mark`: a record of `at` (a record of `x` and `y`) and `points`;
- one **value input**, `left`: a number, which has a default, so nothing has to be wired to it.

## The frames the numbers are in

The packages' ports are tagged with these frames. A package declares its frames (a package's own, or a unit it imports from the kit's `units`); you reach one through its part, `<part>.frame.<frame>`:

| Package | Frame | What it is |
|---|---|---|
| `site` | `m` | 2-D, meters on the ground: x east, y south of the north-west corner. Every `Pos` and `reach` of `site` is in it |
| `rover` | `d` | 2-D, meters on the rover's field, the same axes as `m`. The rover's `at` is a point in it |
| `tally` | `c` | 2-D, cells of the tally's plate: x right, y down from its top left corner. No port uses it |

A workbench file reaches a frame through its part. The rover's field and the ground are the same size and lie one on the other, point for point. The tally's plate is placed on the ground two meters in from the ground's north-west corner on each axis.

## What the workbench does

- **Parts:** the site, named `ground`: reach 6 (a slider from 2 to 20), 160 by 100 meters, five samples (positions and worths of your choice), and one probe called `scout`. The rover, named `scout` too (a part and a probe may share a spelling): speed 30 (5 to 80), a 160 by 100 field, starting at (20, 50). The tally, named `log`, titled `Survey`.
- **The rover's position reaches the site's probe:** the rover's `at` feeds the site's probe `scout`.
- **Each sample taken reaches the tally** as a record. The site calls a sample's value `worth` and the tally calls it `points`. The tally also takes the sample's `at`.
- **How many samples are left** reaches the tally's `left`.
- **The frames are related:** the rover's frame lies on the site's frame, and the tally's plate sits on the ground as the frames table above says.
- **The drive buttons** have nothing to feed them: a person's keys reach them in a later stage. Leave `drive` unwired and say in the report what you expect the kit to do about that.
- **The page:** a row of three shares for the site, one for the page's controls, one for the tally.

## What you hand back

`survey.bench`, a workbench named `survey`, and your report.

**The kit checks your workbench file like any Bench file**: `check.sh` runs the checker on it and fails on any finding, with its tip (a misspelled port, field or frame comes back with the nearest name). It does not judge the composition yet (whether two wires fit, a loop has a delay, an edge connects two frames, an overflow policy fits), so your report is still the data. Read `rules.md`.

# Workbench task: the designed camera

Write a workbench file, `camera.bench`, that puts two packages together: a lens design, and a scene that is photographed through it. Both packages are in your folder under `packages/` (`lensbench` and `scene`); `use` them by name and don't change them. You may read them. Your file is the only file you write (plus `scratch-<anything>.bench` files).

## What the workbench is

A person designs a lens on one side of the page; the scene on the other side is photographed through that lens. Change the lens's f-number, its sensor or where it focuses, and the picture's blur and framing follow. A tap on the scene's picture asks the lens to focus on what was tapped, and the lens moves its focus there.

The two packages know nothing of each other. The workbench file is the only place they meet.

## The two packages

**`lensbench`** builds a lens. It has three params (`sensor`, `fnumber`, `objdist`) and a list of surfaces, each with a radius, a thickness and a glass index. Its language has:

- one **value output**, `camera`: the lens as a camera, a record of `focal`, `aperture`, `focus` and `sensor`;
- one **event input**, `focusAt`: a record with one field, `to`.

**`scene`** builds a scene: an eye height and a list of shapes, each with a position and a size. Its language has:

- one **value input**, `lens`: a record of `focal`, `aperture`, `focus` and `sensor`, which has a default, so nothing has to be wired to it;
- one **event input**, `tap`: where on the picture a person tapped;
- one **event output**, `focusRequest`: a record with one field, `distance`.

## The frames the numbers are in

Frame tags do not parse yet, so the packages' ports are written without them. Their intended frames, which you reason from:

| Package | Port field | Frame | Unit |
|---|---|---|---|
| `lensbench` | `camera.focal`, `camera.sensor` | `mm` | millimeters |
| `lensbench` | `camera.focus`, `focusAt.to` | `ahead` | millimeters in front of the first vertex |
| `scene` | `lens.focal`, `lens.sensor` | `mm` | millimeters |
| `scene` | `lens.focus`, `focusRequest.distance` | `depth` | **meters** in front of the camera |

Each package's language declares the frames it names (`mm` and `ahead` for `lensbench`; `mm` and `depth` for `scene`), though a declaration cannot be written in a package yet. A workbench file reaches a frame through its part. The two `mm` frames are the same size; one millimeter of `ahead` is a thousandth of a meter of `depth`.

## What the workbench does

- **Parts:** the lens, named `design`: three surfaces, `sensor` 43.27 (a slider from 5 to 120), `fnumber` 2 (0.7 to 22), `objdist` 1500 (150 to 1000000). The scene, named `stage`: eye height 0.5 and three shapes; give them whatever positions you like in meters, in front of the camera (depth 0.95, 1.5 and 2.4 will do).
- **The lens reaches the scene:** the lens's `camera` feeds the scene's `lens`.
- **The scene reaches back:** the scene's `focusRequest` feeds the lens's `focusAt`. The two packages name the distance differently.
- **The frames are related:** say how the lens's frames sit in the scene's, so a number crossing a wire could be converted. Each frame goes to its counterpart: millimeters to millimeters, and the lens's `ahead` to the scene's `depth`.
- **The clock:** nothing here animates; the run steps only when a slider moves or an event arrives.
- **The page:** a row. On the left, ten shares: the lens's cell. On the right, four shares: a column of the scene's cell (three shares) over the page's controls (one share).

## What you hand back

`camera.bench`, a workbench named `camera`, and your report.

**The kit does not check a workbench file yet.** `check.sh` tells you only whether your file parses and whether your other files check. Read `rules.md`: your report is the data.

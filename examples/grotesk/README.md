# Grotesk: a typeface from nineteen numbers

A Bench workbench that draws a sans-serif. `grotesk.bench` is the Program: the face's numbers, the text to set, the kerning pairs and two glyphs of its own. Spec: [COMPLETE.md](../gallery/grotesk/COMPLETE.md).

```sh
wb bundle examples/grotesk/grotesk.bench --title Grotesk --out grotesk.html
```

## The package (`packages/grotesk/`)

| Module | Holds |
|---|---|
| `geometry.bench` | Contours (smooth points marked), reversal and mirroring, ink traps, bounds, path data |
| `curves.bench` | Quarters between extremes, pieces of them, where a curve reaches a height or crosses a line or another curve |
| `parts.bench` | `Dims` (every face-level number) and the parts glyphs are drawn from: loops, the arch of n, the bowl of b, hooks, open rounds, slabs |
| `diagonals.bench`, `rounds.bench` | The straight-stroke letters, each one outline met at its corners; the S |
| `lower.bench`, `upper.bench`, `others.bench` | One recipe per character |
| `build.bench` | A drawing made into a glyph (ink traps cut, then slanted, then spaced); text set in lines |
| `curvature.bench` | Curvature along any contour, the comb's teeth, and the joins and seams where it jumps |
| `closeup.bench`, `closeupview.bench` | The Close up: what it holds (`.look(…)` in the Program), and its drawing |
| `grotesk.bench` | The builder, the whole face, the hooks and the checks |
| `export.bench` | The `.glyphs` file and the SVG specimen |
| `ui.bench` | The text view and its handles, the specimen, the panels, Controls and actions |

Every round part puts its points on the extremes, with level or upright handles, and every join or terminal is a piece cut from such a curve, so it keeps the curve's tangent. `grotesk.rs` walks every glyph of eighteen faces to hold that, and that no point is a kink.

`examples/` holds the ten faces the Run pane opens; `refusals/` one Program per mistake. `crates/wb-core/tests/it/grotesk.rs` and `grotesk_curvature.rs` hold the checks.

## Traps

- **The comb shows no jump where one is visible** → glyphs are overlapping contours; `seams` marks only a curve end meeting another contour's end, going straight on. An end lying mid-edge is not marked. (confirmed 2026-12-11)
- **A recipe that holds its own number for something face-level** → read it from `Dims`; one number must move every glyph that depends on it. (confirmed 2026-12-11)
- **A terminal or join cut lands outside its curve's range, and the outline folds at heavy weights** → `tAt` clamps silently; bound each cut to the heights its curve covers, judged at stem 200 and contrast 0.7. (confirmed 2026-12-11)
- **A loose `.bench` beside the package modules is refused (`export` outside a package)** → copy the modules with `export` made `pub` to draw sheets from a scratch file, as `wb bench run <sheet> <fn> --out` needs. (confirmed 2026-12-11)

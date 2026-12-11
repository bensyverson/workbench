# Grotesk: a typeface from fifteen numbers

A Bench workbench that draws a sans-serif. `grotesk.bench` is the Program: the face's numbers, the text to set, the kerning pairs and two glyphs of its own. Spec: [COMPLETE.md](../gallery/grotesk/COMPLETE.md).

```sh
wb bundle examples/grotesk/grotesk.bench --title Grotesk --out grotesk.html
```

## The package (`packages/grotesk/`)

| Module | Holds |
|---|---|
| `geometry.bench` | Contours, arcs, bounds, path data |
| `parts.bench` | `Dims` (every face-level number) and the parts glyphs are drawn from |
| `lower.bench`, `upper.bench`, `others.bench` | One recipe per character |
| `build.bench` | A drawing made into a glyph; text set in lines |
| `curvature.bench` | Curvature along any contour, the comb's teeth, and the joins and seams where it jumps |
| `closeup.bench`, `closeupview.bench` | The Close up: what it holds (`.look(…)` in the Program), and its drawing |
| `grotesk.bench` | The builder, the whole face, the hooks and the checks |
| `export.bench` | The `.glyphs` file and the SVG specimen |
| `ui.bench` | The text view and its handles, the specimen, the panels, Controls and actions |

`examples/` holds the ten faces the Run pane opens; `refusals/` one Program per mistake. `crates/wb-core/tests/it/grotesk.rs` and `grotesk_curvature.rs` hold the checks.

## Traps

- **The comb shows no jump where one is visible** → glyphs are overlapping contours; `seams` marks only a curve end meeting another contour's end, going straight on. An end lying mid-edge is not marked. (confirmed 2026-12-11)
- **A recipe that holds its own number for something face-level** → read it from `Dims`; one number must move every glyph that depends on it. (confirmed 2026-12-11)

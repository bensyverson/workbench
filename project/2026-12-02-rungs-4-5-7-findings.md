# Pressure ladder rungs 4, 5 and 7: what the blind builds found

*2026-12-02, session 36. [The ladder](2026-12-01-post-slice-pressure-ladder.md). One blind Sonnet build per rung, plus Haiku on rung 7; each had the kit's author documents and `wb`, no kit source. The Sonnet builds are kept in [examples/gallery](../examples/gallery/README.md); reproduce each with `node scripts/wb/wb.js check examples/gallery/<name>/workbench.js` (0 errors). The Haiku build was not kept. Nothing was seen in a browser.*

| Rung | Leg | Result | Difficulty |
|---|---|---|---|
| 4 page layout | Sonnet | done; the draggable sheet shows words as gray bars, real type on a second view | 2 |
| 5 virtual camera | Sonnet | done; a 64 by 48 image with depth blur, tap to focus | 2 |
| 7 sequencer studio | Sonnet | mostly done; two physics parts into an input family, silent | 2 |
| 7 sequencer studio | Haiku | done with two gaps (no Grips on balls, no click to drop) | 4 |

**Isolation held for rungs 4 and 5:** a font table and a lens crossed between packages as plain data. No leg asked for an import between packages. Rung 4 did type font widths by hand, since a view cannot use a font file.

**The family pattern was found unaided** by both rung 7 legs (documented earlier the same day).

## Gaps, by how many legs hit them

| Gap | Legs | Smallest change |
|---|---|---|
| A click sends no position, so "click to place" needs a drag or a grid of hit cells | 5, 7 Sonnet, 7 Haiku | `wb-point` on a `wb-control` click |
| A record Control is `page.out.<part>.<control>` to `--input` and `page.out.<control>` in `.wire` | 4, 5, 7 Sonnet | accept both in `--input` |
| `inputs`, `objects` and `globals` are required for a Dialect with no lambdas (D029) | 4, 5, 7 Sonnet (params) | require them only with slots, or say so |
| No headless picture of a `render` view | 5, 7 Sonnet | `wb preview` for render views (also Lens Bench's gap 7) |
| Tests and `--input` cannot set a param; `--input` cannot drive a Grip | 4, 7 Sonnet | `<part>.param.<name>`, a grip form |
| A Control's value cannot follow state or the Program | 4, 5 | `value: (s) => …` (also Lens Bench's gap 4) |
| A view cannot list a param's options; no raster, no log slider, no frame-scaled text, no audio | one each | see the legs' rows above |

**The worst one was silent** (rungs 4 and 7): a runtime that reads `record.params.<name>.value` passes `check` and its tests while its sliders do nothing. API.md now says to read `ctx.params`. A warning from `check` when a runtime reads the record's param value is not built.

## Not tested

Composing packages one did not write: each leg wrote both sides. **Next:** hand these packages to fresh blind agents with a use their authors did not plan (a third physics part, the camera fed from Lens Bench, a glue part between them).

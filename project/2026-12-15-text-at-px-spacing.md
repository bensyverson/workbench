# A lifted text's `at` is frame units and its size is pixels: the rule and the check (2026-12-15, leaf eGrJIG)

Found by s-pic (leaf nCiOLT): the picture caption sat 5 frame units under the picture with a 12 px font, so below scale 1.9 its ascenders ran into the image. The frame shrinks with the pane, the text does not, so two texts placed in frame units come together at small panes.

## Options

1. **Document a px-margin rule.** Cheap, but nothing catches the next author.
2. **A px anchor and offset below a box.** Already there: `at` is the anchor, `dx` and `dy` are pixels on a lifted element (`[land.at]`). A caption at the picture's bottom edge with `dy: 14` is 14 px under it at any scale. What was missing was the rule and a check.
3. **Scale the font with the frame.** Rejected: a chart label or a table cell shrinks to nothing in a small pane, and `fontSize` is pixels in the spec and in every example.
4. **A px margin on the extent** (the fit leaves a gutter of N px around the drawing, so text past the edge has room). The real answer to "room under the picture", but the fit lives in six places (`wb-core` headless, `live_bench_layer`, `events.rs`, `land.rs`, `web/dom.js`, the picture hosts) and a stack's layer boxes are placed in the bottom layer's drawn rectangle. Parked as a follow-up leaf, not done here.
5. **A check that says it.** The core cannot know the pane, but it can judge the floor: fit the frame in a 240 px pane and ask whether two lifted texts cross.

## Decision: 2 plus 5

Rule `[land.overlap]` in `bench/VIEWS.md`: space texts in pixels from one anchor (`at` once, `dx`/`dy` after). The render check (`crates/wb-ui/src/land.rs`) reads every pair of lifted `.text` in a view at the smallest pane (240 px across, uniform or stretched as the frame is declared; font size or SVG's 16 px; width by the monospace bound, 0.6 em a glyph; `anchor` start, middle or end) and says **W019**, a warning, for each pair that crosses. A warning, not an error: 240 px is a floor and an existing example may knowingly draw smaller than it reads.

## Second readers

- **A data table** drawn in a frame of 30 rows, one unit a row: 8 px a row at 240 px under 12 px text, so W019; the same rows from one `at` with `dy: 16 * i` are clear (`land.rs` test `a_second_reader_a_table_of_cells_in_frame_rows_is_judged_the_same_way`).
- **A plot** 1000 units wide by 10 tall, stretched: labels 10 units apart are 2.4 px apart across, so W019; judged per axis (`an_overlap_is_said_once_per_pair…`).
- The picture caption (the founding case) is the first test.

## What it found

`wb check` over every example at this commit says W019 on: lens-bench and designed-camera (`crossSection`, `fans`, `spots`), sequencer-studio (`room`, `keys`), virtual-camera (`top`). These are genuine at 240 px (their frames are drawn for panes of about 400 px and up) and are left as warnings for the owners of those examples; the check's reference size is the knob to revisit if it proves noisy (`SMALLEST_PANE_PX`).

## Not done

The px margin on the extent (option 4), which would let a caption sit under the picture with its room reserved in pixels rather than in frame units.

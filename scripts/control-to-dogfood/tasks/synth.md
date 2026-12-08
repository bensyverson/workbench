# Control task: a synthesizer patch's settings form

Write `synth.bench`: the settings of a small synthesizer. A person fills in a form (a name box, sliders, a pick, a two-way position pad), and the form edits the patch the way a person would by typing in its text. This is not a game and not a drawing.

The package `tonepatch` is in your folder under `packages/` (and `view`, the kit's view package, is built in). `use` it by name; don't change it; read its code. Your file is the only file you write (plus `scratch-<anything>.bench` files).

## What the package gives you

- **The builder `Patch`**: a name, a list of operators (each with a frequency ratio and a level, numbers with ranges), a wave from a small set, a position on a stage (pan and brightness, two numbers), and a whole number of voices.
- **The state `State`**: how many operators the patch has, and the sum of their levels.
- It has no Program of its own. Yours is the patch below.

## What to write

1. **The patch.** One Program value of the package's builder, named `patch`, with exactly these values: the name `bell`; two operators, the first with ratio 1 and level 0.8, the second with ratio 3.5 and level 0.4; a sine wave; the stage at pan 0 and brightness 0.5; 4 voices.
2. **Five Controls, each a place a person edits.** A person plays a Control on the form the page draws, and the page writes the new value into the patch's text, at that Control's place, as the value's own kind of literal. Give each the title shown (its first doc line):
   - **Name**: the patch's name, text.
   - **Ratio**: the second operator's ratio.
   - **Wave**: the wave, a pick among the package's members. Each option shows text a function of yours makes from the member: `Sine (pure)`, `Saw (bright)` and `Square (hollow)`. The value written stays the member.
   - **Stage**: the stage position, played as one two-number position.
   - **Voices**: the number of voices.
3. **A view** (any name) that shows how many operators the patch has, and a button labeled `Brightness by operator count`. Clicking the button plays the **Stage** Control with pan 0 and a brightness of one tenth of the number of operators the state holds: two operators play 0.2, five play 0.5. It is computed from the state, never a constant. The operator count is a whole number and the brightness is not: say that in the types.

## What you hand back

`synth.bench` and your report. The check script plays every Control and runs your view on two states; read `rules.md`.

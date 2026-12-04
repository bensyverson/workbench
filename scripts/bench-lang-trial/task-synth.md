# The second task: port the FM synth's envelope, graph and pitch helpers to Bench

Translate these JavaScript modules into the draft of Bench you were given, as one file. The rules are the same as in `task.md` (keep the behavior, use only what your draft gives you, change the shape only where you must, mark every `GUESS`, `DIFFERS` and `REWRITE` line, full types on every top-level declaration).

## The source

Read these in full:

- `examples/gallery/fm-synth/fm/env.js`: the whole module (`makeEnv`, `release`, `stepEnv`, `shape` and the helper `coef`).
- `examples/gallery/fm-synth/fm/graph.js`: the whole module (`order`).
- `examples/gallery/fm-synth/fm/pitch.js`: the whole module (`noteHz`, `noteName`, `opHz`, the two constants).
- `examples/gallery/fm-synth/fm/patch.js`: only `orderedOps`.

The synth plays notes through operators (oscillators). Each operator has an envelope that shapes its loudness over time, and operators modulate each other along a graph.

## The types you need

- An **envelope spec** has `attack`, `decay`, `sustain` and `release` (64-bit floats; times in seconds, `sustain` a level from 0 to 1).
- An **envelope** (`makeEnv`'s result) has `level` (a float), `stage` (one of `attack`, `decay`, `release`), its `spec`, and the three coefficients `a`, `d` and `r` (floats). `release` and `stepEnv` change the envelope they are given; a caller steps one envelope many thousands of times per second of sound.
- A **note** number is a float (MIDI numbering; it may have a fraction).
- An **operator** has `name` (a string), `ratio`, `detune` and `fixed` (floats; `fixed` is 0 when the operator follows the note's pitch), `heard` (a boolean) and `env` (an envelope spec).
- A **cable** (`mods` in a patch) has `from` and `to` (operator names) and `amount` (a float).
- A **patch** has `ops` (a list of operators) and `mods` (a list of cables), and other fields this code does not read; declare only `ops` and `mods`.
- `order` takes a list of names and a list of edges, each edge a pair of names `[from, to]`.

## What to hand back

Write `synth.bench` in the output folder your brief names. Your report covers both tasks (the brief says how).

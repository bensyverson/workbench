# Sequencer studio, in Bench

Two rooms of shapes bounce, a piano roll writes down where they strike, and a synth plays what the roll writes. The sequencer studio gallery example ([`examples/gallery/sequencer-studio/`](../gallery/sequencer-studio/COMPLETE.md), written for the retired JS kit, which had no sound) as a workbench the Rust page plays.

```sh
wb bundle examples/sequencer-studio/sequencer-studio.bench --title "Sequencer studio" --out sequencer-studio.html
```

Click or press a key once in the page so the browser lets sound start. Drag across a room to launch a shape (choose its kind and note in the room's left panel first; its right panel resets the room), click a shape to remove it, drag a peg's white handle to move it (the number is written into `sequencer-studio.bench`), press Space to kick every shape, F to freeze the roll, click a track's name on the roll to mute it.

| Path | Is |
|---|---|
| `sequencer-studio.bench` | the workbench file: two `Bounce` parts (Bells, Drums), a `Roll`, a `Synth`, the wires between them, the sliders and the page |
| `packages/bounce/` | a room: `types` (names, records, the frame), `physics` (flight, walls, pegs, pairs, kick), `room` (the picture: the arena and the two side panels that pick the next shape and reset), `bounce` (builder, hooks, `ui`) |
| `packages/roll/` | the piano roll: `types`, `draw` (keyboard, rows, marks, lane titles), `roll` (builder, scale snap, freeze, wipe, mute, `ui`) |
| `packages/synth/` | the synth: `voice` (a decaying voice for each note, its wave the shape that struck), `synth` (audio clock, meter) |
| `book/quick-start.md` | the Quick Start |

The wires: each room's `note` events go to its own lane of the roll (`piano.in.hit.<lane>`, a port per declared name); the roll's accepted notes (snapped to the scale, folded into its range, not muted, not frozen) go to the synth as `played`, so what the roll shows is what is heard. `tests`: `cargo test -p wb-cli --test it sequencer_studio`.

## Limits

- **A hand-made shape lives in the run's state only.** A shape launched by a drag, and a declared shape clicked away, are not in the Program's text: an edit that rebuilds the run keeps them (the rooms tick), a reload loses them. This is the case the backlog's "an edit that adds or removes a call" (2026-11-29) names; this example does not un-park it, since a launched shape is play and not work the person wants to keep. The roll's notes are likewise the run's, by design.
- Squares and triangles collide as circles of their size; the walls are exact for squares only.
- The rooms' side panels are drawn in the view, not the Controls form: `shape`, `pitch` and `reset` are `record` Controls, since the form would list each room's twice with the same title. A shared Control (`kicks`) cannot be played by `wb run`'s `control` verb (it is listed in `names` and refused, M002); the test presses Space.

## Traps

- **A `.frame` part in a run with an audio part never steps** (the roll stays at 0, with no error) → the roll is `.tick(seconds: 1 / 60)`; a `.tick` part steps beside audio. (confirmed 2026-12-12)
- **A preview that builds a `Param<f64>` field is refused (A036)** → these packages have no `preview` entry; the views are checked by `wb run --layouts` and shots. (confirmed 2026-12-12)

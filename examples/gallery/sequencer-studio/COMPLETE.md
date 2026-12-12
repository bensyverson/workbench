# Sequencer studio: what a person would expect

The Bench workbench is `examples/sequencer-studio/`; `crates/wb-cli/tests/it/sequencer_studio.rs` holds an item each.
"Played" means checked headless with `wb run`. "Seen" means looked at in a browser (`wb bundle` and `sleepy`, 1400x900,
2026-12-12). "Heard" means listened to through a device: nothing was, so no box rests on it.

- [x] Shapes bounce in two separate rooms, and collisions are counted and flash. (played and seen; a shape glows brighter and gets a thicker outline for a moment, not isolated in a picture)
- [x] Collisions appear as notes on a scrolling piano roll with a keyboard at the left. (played and seen)
- [x] The rooms differ: Bells (circle, triangle, high notes) and Drums (squares, low notes), each with its own track color; notes keep the shape's mark. (played and seen)
- [x] The music keeps going: at bounce 1 both rooms still sound after 600 s. (played: 2,524 and 2,606 collisions, still sounding 20 s on; the test holds 40 s, to stay fast)
- [x] Add a shape by dragging in a room, after choosing its kind and note. (played: the kind and note chosen on the room's left panel, then a headless drag; no mouse drag was made)
- [x] Remove a shape by clicking it; Reset shapes brings back the declared set; Kick (Space) stirs both rooms. (the click seen to remove a shape; reset on the right panel, and kick, played)
- [x] Move a peg by its handle, written into the file. (played: the headless drag of its handle rewrites `.peg(left, x: 37.0, …)`; not dragged with a mouse)
- [x] Change gravity and bounce while it plays. (played; the sliders seen)
- [x] On the roll: snap to a scale, freeze (F), wipe, mute a track, change the seconds shown. (all played; F seen to freeze the roll and say "frozen")
- [x] The roll shows counts and the latest note per track. (played and seen: "Bells: 27 G5")
- [~] Sound. The roll's accepted notes play through a synth, one voice each: a sine for a circle, a triangle wave for a triangle, a soft square for a square, a bell partial on the Bells and a dropping pitch on the Drums. The core's samples were read (a six-second run: peak -7 dB, strongest pitch C5; muting both lanes makes it silent; unmuting brings it back). Not heard through a device.

Known limits: squares and triangles collide as circles of their size (walls are exact for squares only). A shape a person
launched, or a declared one clicked away, lives in the run's state only (backlog 2026-11-29, "an edit that adds or removes a
call"); the studio does not un-park it. The framed panes take a 2:1 box in a pane of another shape, so the rooms are small
squares in a wide box and a short roll pane scrolls (the same in the FM synth).

# Sequencer studio: what a person would expect

"Played" means checked headless with `wb run` or a package test. "Built" means the check accepts it,
but it was not seen or clicked in a browser.

- [x] Shapes bounce in two separate rooms, and collisions are counted and flash. (played; flash built)
- [x] Collisions appear as notes on a scrolling piano roll with a keyboard at the left. (notes played; picture built)
- [x] The rooms differ: Bells (circle, triangle, high notes) and Drums (squares, low notes), each with its own track color; notes keep the shape's mark. (built)
- [x] The music keeps going: at bounce 1 both rooms still sound after 600 s. (played)
- [x] Add a shape by dragging in a room, after choosing its kind and note. (launch played; choosing built)
- [x] Remove a shape by clicking it; Reset shapes brings back the declared set; Kick (Space) stirs both rooms. (remove and reset tested; kick built)
- [~] Move a peg by its handle, written into the file. (Grip declared; no headless way to drag it)
- [x] Change gravity and bounce while it plays. (a param change reaching the step was probed with a param wire; sliders built)
- [x] On the roll: snap to a scale, freeze (F), wipe, mute a track, change the seconds shown. (snap and mute tested; freeze played; wipe and slider built)
- [x] The roll shows counts and the latest note per track. (played)
- [ ] Sound. There is none; the roll says "no audio".

Known limits: squares and triangles collide as circles of their size (walls are exact for squares only).
Nothing was looked at in a browser.

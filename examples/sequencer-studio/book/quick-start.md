# Sequencer studio

Two rooms of shapes bounce, and every time one strikes a wall, a peg or another shape it plays a note. A piano roll writes the notes down as they happen, and a small synth plays them. The Bells room is high and bright, the Drums room low and short.

1. [Start the Studio](wb:open?name=studio). Click or press a key once so the browser lets sound start, then watch the roll fill: gold for Bells, blue for Drums, each mark in the shape of what struck.
2. [Pull the Bells down harder](wb:set?param=bellsGravity&value=200). The shapes fall faster and the notes come quicker. Slide Bounce below 1 and the music dies away, because a shape that loses speed stops sounding.
3. [Make the notes a minor scale](wb:control?name=piano.scale&value=.minor). Arriving notes are snapped to it, so the same bouncing plays different music.
4. [Look at the Bells room](wb:show?pane=bells.room). Press Space, or the Kick button in the controls, to stir both rooms. Pick the next shape and its note in a room's left panel, drag across the room to launch one, and click a shape to remove it; the right panel resets the room.
5. [Hold the roll still](wb:control?name=piano.freeze&value=true) to look at it (F does the same), then click a track's name on the roll to mute it.
6. [See the Program](wb:reveal?file=sequencer-studio.bench&name=studio). The rooms, pegs and tracks are these lines; drag a peg's white handle and its position is rewritten there.

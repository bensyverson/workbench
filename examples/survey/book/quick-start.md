# Quick Start

The survey is three small packages shown as one picture: a ground with samples lying on it, a rover you drive, and a tally in the corner that counts what the rover has found. None of them knows about the others; the wires between them are written in the text.

1. [Open the survey](wb:open?name=survey). Hold an arrow key, or W, A, S and D, to drive the rover over a yellow mark and take its sample.
2. [Tap the Right button once](wb:control?name=scout.drive&press=right). The rover moves a little and leaves its distance under it.
3. [Widen the reach to 20 m](wb:set?param=reach&value=20). A sample counts once the rover passes within reach, so a wider reach takes it from farther off.
4. [Drive faster](wb:set?param=speed&value=60). The speed is in meters a second.
5. [Make the last sample worth more](wb:edit?file=survey.bench&find=worth:%2013&with=worth:%2021). The number over its mark changes; one Undo puts it back.
6. Go further. [See the whole survey as text](wb:reveal?file=survey.bench&name=ground): each `.sample` line is one mark on the ground.

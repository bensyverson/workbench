# The little scene I want first

Every size is in millimeters and every time in seconds. The scene lasts 2 seconds, and then it starts over, so it loops.

It has two parts, both built with the CAD tool:

**drilled block**: an aluminum cube 20 mm on a side with a hole 8 mm across drilled straight through the middle, face to face. Stand it with the middle of the cube at the origin and the hole pointing along the z axis.

**ball**: a steel ball 20 mm across.

## What moves

- The drilled block slides 30 mm along its hole's axis, toward +z, over the 2 seconds. It eases in and out: it starts slowly and ends slowly, and its position follows smoothstep. With p = t / 2, it has moved 30 (3 p^2 - 2 p^3) mm at time t.
- The ball goes once around the block, on a circle of radius 25 mm, in the same 2 seconds, at an even pace. The circle is centered on the hole's axis and level with where the block starts (z = 0). The ball starts at x = 25, y = 0, and goes counterclockwise as seen from +z. The middle of the ball is on the circle.
- At the 2 second mark the scene is at the end of its pass; the next moment it starts over from the beginning.

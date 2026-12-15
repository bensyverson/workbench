# Quick Start

Design a lens, then photograph a scene through it. The lens on the left is a classic double Gauss, traced surface by surface; the picture on the right shows what that very lens sees, with its own focal length, f-number and focus distance.

1. [Open the camera](wb:open?name=designedCamera). The lens is focused on the ball, 1.5 m away.
2. [Close the iris to f/8](wb:set?param=fnumber&value=8). The rays thin out in the cross-section and more of the picture is sharp.
3. [Swap in an APS-C sensor](wb:control?name=design.format&value=.apsC). The same lens sees a narrower view.
4. [Focus at 2.4 m](wb:set?param=objdist&value=2400). The lens refocuses, and the cone sharpens. Tapping the picture, or a shape's focus button, does the same.
5. [Bend the front surface more steeply](wb:edit?file=designed-camera.bench&find=radius:%2083.6,&with=radius:%2070.0,). The lens, and so the picture, changes. One Undo puts it back.
6. Go further. [See the lens as text](wb:reveal?file=designed-camera.bench&name=design) and change any surface.

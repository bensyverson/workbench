# Quick Start

Lens Bench is a camera lens you can take apart. The lens is written surface by surface, the way a patent table lists it: each glass surface's curvature, the gap to the next one and the glass behind it. The bench traces light through those surfaces and tells you what kind of lens you have made: how long it is in focal length, how much light it gathers, how wide it sees and how sharp its image is. You start with a classic 100 mm portrait lens from 1930 and change it.

1. [Open the Lens Bench workbench](wb:open?name=lensBench). The cross-section shows a double Gauss lens, six glass elements around a central iris, with rays from three points of the scene converging on the sensor at the right.
2. [Close the iris to f/8](wb:set?param=fnumber&value=8). The iris closes and the bundles of rays thin out. Look at the [spots](wb:show?pane=design.spots): a smaller opening blurs less, so the dots tighten.
3. [Swap the full-frame sensor for an APS-C one](wb:control?name=design.format&value=.apsC). The lens is the same, but the smaller sensor takes only the middle of its image, so the field of view narrows.
4. [See the lens as text](wb:reveal?file=lens-bench.bench&name=design). Each `.surface(...)` line is one glass surface, front to back: `radius` is its curvature in mm, `t` the distance to the next surface, `glass` what lies behind it. The picture is drawn from these lines and nothing else.
5. [Bend the front surface more steeply](wb:edit?file=lens-bench.bench&find=radius:%2083.6,&with=radius:%2070.0,). A tighter curve bends light harder, so the lens comes to focus sooner and the readouts change. One Undo puts the patent's 83.6 mm back.
6. Go further. [Open the plain single lens](wb:open?name=singlet) to see the simplest lens there is, or [ask why the spots are not perfect](wb:ask?q=Why%20are%20the%20spots%20in%20the%20double%20Gauss%20not%20perfect%20points%3F) and read the answer beside the numbers.

# orbit

Circles that turn. A marker on a circle plays one thing on one instrument each time it passes the top. `import { orbit } from "orbit"`.

A Program: `orbit("<name>").instrument(<part>).orbit("<ring>", { radius: <n>, period: <beats> }).marker("<ring>", <angle>, <part>.in.<input>, { <field>: <value> })`.

- `.instrument(<part>)`: an instrument Program, of any language with an Event input. One or more, required.
- `.orbit(name, { radius, period })`: a circle. `period` is above 0, in beats. A beat is 0.5 s (a choice of this package, in `orbit.runtime.js`). `radius` is data only; it does not change the sound.
- `.marker(ring, angle, <part>.in.<input>, values)`: `angle` in degrees, from 0 up to 360, clockwise from the top. It plays on an Event input of an instrument it names; `values` is one record in that input's seam. Every orbit needs a marker.

| Port | Seam | |
|---|---|---|
| output family `plays` | one Event output per instrument input a marker names, `plays.<part>.<input>` | what a marker plays; wire it with `.wireEach(<orbit>.out.plays)` |

The runtime ticks every 1/8 s and pushes at most 8 records per instrument input per step. A marker plays at the first step at or after it passes the top, so timing is quantised to 1/8 s.

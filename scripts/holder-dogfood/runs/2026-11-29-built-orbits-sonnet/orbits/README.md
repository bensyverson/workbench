# orbits

Circles that turn and play other Programs. `import { orbits } from "orbits"`.

```js
const lead = tone("lead").wave("sine");
const loop = orbits("loop")
  .instrument(lead)                                  // one call per instrument
  .orbit("slow", { radius: 2, beats: 4 })
  .marker("slow", { at: 90, play: lead.in.note, values: { pitch: 60 } });
```

| Call | |
|---|---|
| `.instrument(<program>)` | a Program of another language that takes events; at least one |
| `.orbit("<name>", { radius, beats })` | a circle: radius above 0, one turn every `beats` beats (0.25 or more). Every orbit needs a marker |
| `.marker("<orbit>", { at, play, values })` | `at`: degrees (0 to under 360) the circle turns from the start before the marker first passes the top, so `at: 90` on 4 beats plays at beat 1, then 5, 9, … `play`: an Event input of an instrument, `<program>.in.<input>`. `values`: that input's record; leave out fields it has defaults for |

A beat is 0.5 s. The runtime steps eight times a second, so a pass between steps plays at the next step. One input takes at most 8 records a step from the markers.

In a composing file, make each instrument and the orbits parts, and wire what the markers play:

```js
compose("<name>").part(lead).part(loop).wireEach(loop.out.play)
```

| Port | |
|---|---|
| output `play.<program>.<input>` | one for each instrument input a marker names |

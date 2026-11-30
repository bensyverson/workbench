# tone

A one-voice synth. `import { tone } from "tone"`.

A Program: `tone("<name>").wave("<sine | saw>")`.

| Port | Seam | |
|---|---|---|
| input `note` | `Event<{ pitch: f64, velocity: f64 = 1 }>` | a note to sound |
| input `bend` | `f64`, default 0 | how far the pitch is bent |
| output `audio` | `f64` | the signal now |

Its runtime takes up to 8 notes a step, eight steps a second.

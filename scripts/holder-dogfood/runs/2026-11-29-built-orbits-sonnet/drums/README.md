# drums

A drum machine. `import { drums } from "drums"`.

A Program: `drums("<name>").pad("<kick | snare | hat>", { decay: <seconds> })`.

| Port | Seam | |
|---|---|---|
| input `hit` | `Event<{ drum: 'kick' \| 'snare' \| 'hat' }>` | a drum to strike |
| output `audio` | `f64` | the signal now |

Its runtime takes up to 8 hits a step, eight steps a second.

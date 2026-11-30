# transport

The beat of a bar and its playhead. `import { transport } from "transport"`.

A Program: `transport("<name>").bar({ beats: <n>, at: <the beat the playhead starts on> })`.

| Port | Seam | |
|---|---|---|
| input `tempo` | `Event<{ value: f64 }>` | a new tempo, in beats per minute; at most 16 records a step |
| output `beat` | `f64` | the beat the playhead is on |

| Frame | |
|---|---|
| `bar` | 2 dims, with an extent: x in beats from the bar's first beat, y from 0 at the top to 1 at the bottom |

| View | |
|---|---|
| `playhead` ("Playhead") | drawn in the frame `bar`: one vertical line where the beat is. A person drags the line to move the beat (the line is a Grip). The rest of the view is empty and clear |

| Control | |
|---|---|
| `tempo` | number, "Tempo", min 40, max 240; it plays the input `tempo` |

Its clock ticks: it steps on its own, sixteen times a second.

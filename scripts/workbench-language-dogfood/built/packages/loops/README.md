# loops

A step sequencer that plays instruments written in other languages. `import { loops } from "loops"`.

A Program: `loops("<name>").plays(<an instrument's Program>).ring("<ring>", { beats: <n> }).mark("<ring>", <an Event input of an instrument it plays>, { <the values to send> }, { at: <the beat in the ring, a whole number from 0> })`, with one `.plays` per instrument. It holds the instruments it plays and runs none of them. Its outputs follow its Program: one for each different input its marks name.

| Port | Seam | |
|---|---|---|
| outputs `sends.<instrument>.<input>` | Event, with that input's record | what the marks play on that input; at most 8 records a step each |

| Frame | |
|---|---|
| `roll` | 2 dims, with an extent: x in beats from the first beat, y in rows, one row per mark, the first mark's row at the top. It spans x from 0 to its longest ring's beats and y from 0 to the number of marks |

| View | |
|---|---|
| `marks` ("Marks") | drawn in the frame `roll`: one row per mark. A person drags a mark along its row (each mark is a Grip) |

No Controls.

Its clock ticks: it steps on its own, four times a second, and each mark plays on its beat of each turn of its ring.

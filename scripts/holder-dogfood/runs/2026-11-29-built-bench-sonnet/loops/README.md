# loops

A step sequencer that plays instruments written in other languages. `import { loops } from "loops"`.

A Program: `loops("<name>").plays(<an instrument's Program>).ring("<ring>", { beats: <n> }).mark("<ring>", <an event input of an instrument it plays>, { <the values to send> })`, with one `.plays` per instrument. It holds the instruments it plays and runs none of them.

It has no fixed list of outputs. Its outputs, together called `sends`, follow its Program: one for each different input its marks name, each carrying what that input takes. A Program whose marks name nothing has none.

Its runtime plays four beats a second, each mark on the first beat of each turn of its ring, up to 8 records a step per output.

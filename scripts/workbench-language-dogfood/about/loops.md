A step sequencer that plays instruments written in other languages. `import { loops } from "loops"`.

A Program: `loops("<name>").plays(<an instrument's Program>).ring("<ring>", { beats: <n> }).mark("<ring>", <an Event input of an instrument it plays>, { <the values to send> })`, with one `.plays` per instrument. It holds the instruments it plays and runs none of them. Its outputs follow its Program: one for each different input its marks name.

Its `roll` frame spans x from 0 to its longest ring's beats and y from 0 to the number of marks. Its `marks` view draws one row per mark; a person drags a mark along its row (each mark is a Grip).

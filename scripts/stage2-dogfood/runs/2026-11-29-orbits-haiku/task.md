# The task: a language of orbits that play notes on someone else's instrument

Build, on paper, a small language with the kit. A Program in it draws circles that turn, and each time a marker on a circle passes the top it sends a note to an instrument. The instrument is a Program of another language. You write the Dialect, the Grammar and three Programs; nothing is run.

What a person says with it:

- **Instruments.** A Program holds one or more instruments, each a Program of another language (the one below, or any other built with the kit that has an event input).
- **Orbits.** A named circle with a radius and a period in beats.
- **Markers.** A marker sits on an orbit at an angle and, when it passes the top, sends a record to one event input of one instrument. The record's fields are the ones that input takes.

The other language, as its own pages describe it (you do not write it):

- `tone`, imported as `import { tone } from "tone"`: `tone("<name>").wave("<sine | saw>").level(<0 to 1>)`. Input `note`, an event of `{ pitch, velocity }`. Input `bend`, a value (a number). Output `audio`, a value. Knob `level`. Views `keys` and `scope`.

The three Programs:

1. One instrument, one orbit, one marker.
2. One instrument, two orbits of different periods, three markers.
3. Two instruments (a sine and a saw), three orbits, and markers that play both.

Mistakes the language should refuse, each with a message that says what to write: a marker on an orbit no Program declares; a marker that plays an instrument the Program does not hold; an input the instrument does not have; an input that is not an event input; a record with a field that input does not take; an orbit with no marker; a period of zero.

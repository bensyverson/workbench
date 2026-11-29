# The task: a language for one screen that plays several Programs together

Build, on paper, a small language with the kit. A Program in it holds Programs written in other people's languages, connects them, and arranges what they show on one screen. You write the Dialect, the Grammar and three Programs; nothing is run.

What a person says with it:

- **Parts.** A screen holds parts. Each part is a Program of another language (the two below, or any other built with the kit).
- **Connections.** An output of one part feeds an input of another, or a knob of another. A connection may be delayed by one step.
- **The screen.** It arranges things to look at: a part's own views, and two things the screen itself offers for any part, its text and its problems. Things sit side by side, one above another, or share one place with one shown at a time; an arrangement may hold arrangements, to any depth, and each thing in it has a share of the room (a number above zero).

The other languages, as their own pages describe them (you do not write these):

- `tone`, imported as `import { tone } from "tone"`: `tone("<name>").wave("<sine | saw>").level(<0 to 1>)`. Input `note`, an event of `{ pitch, velocity }`. Output `audio`, a value. Knob `level`. Views `keys` and `scope`.
- `steps`, imported as `import { steps } from "steps"`: `steps("<name>").row("<name>", [<0 or 1>, …]).tempo(<bpm>)`. Output `hit`, an event of `{ pitch, velocity }`. Output `position`, a value (a number). Knob `tempo`. View `grid`.

The three Programs:

1. One `tone` part alone: its keys beside its text.
2. A `steps` part playing a `tone` part, with the grid above the keys, and the two texts sharing one place beside them.
3. Two `tone` parts and one `steps` part: the steps play both, the steps' position drives one tone's level through a delayed connection, and the screen is nested at least four arrangements deep and shows every view of every part.

Mistakes the language should refuse, each with a message that says what to write: a port, knob or view its part does not have; an output connected to an output; an event output connected to a knob; a part used that the screen does not hold; a view placed twice; an arrangement holding nothing; a share of zero.

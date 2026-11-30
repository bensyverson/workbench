The beat of a bar and its playhead. `import { transport } from "transport"`.

A Program: `transport("<name>").bar({ beats: <n> })`.

Its `bar` frame spans x from 0 to its beats and y from 0 to 1. Its `playhead` view draws one vertical line where the beat is; a person drags the line to move the beat (the line is a Grip). The rest of the view is empty and clear.

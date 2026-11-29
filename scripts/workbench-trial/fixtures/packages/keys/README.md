# keys

A step sequencer. A Program of it lists its steps, in the order they play (at most sixteen):

```js
import { keys } from "keys";

keys("<name>")
  .step(<key>, <velocity>)      // <key>: a whole number of semitones, 0 to 127; <velocity>: 0 to 1
  .step(<key>, <velocity>)
```

- **Ports and frames:** see this package's reference.
- **Views:** `roll` (the steps, with the one playing marked; no frame).
- **Controls:** none.
- **Clock:** it plays four steps a second, round and round.

# voice

An FM synth voice. A Program of it is one voice:

```js
import { voice } from "voice";

voice("<name>").param("cutoff", { value: <hertz>, min: <hertz>, max: <hertz> })
```

- **Ports and frames:** see this package's reference.
- **Views:** `face` (the voice's panel, drawn in the `face` frame, 120 by 80 panel units) and `patch` (a table of its numbers; no frame).
- **Controls:** `depth` (a number, 0 to 10; shared: it plays the `depth` input of every voice it is wired to) and `cutoff` (a number, 20 to 2000; the voice's own: it sets that voice's `cutoff` param).
- **Clock:** it steps thirty times a second.

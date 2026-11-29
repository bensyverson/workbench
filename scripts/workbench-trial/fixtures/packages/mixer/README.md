# mixer

A three-channel mixer. A Program of it is one mixer, and it declares nothing:

```js
import { mixer } from "mixer";

mixer("<name>")
```

- **Ports and frames:** see this package's reference.
- **Views:** `meter` (drawn in the `cell` frame, three cells wide and one high) and `strip` (the mixer's panel; no frame).
- **Controls:** `level` (a number, 0 to 2; it plays the `level` input).
- **Clock:** it steps thirty times a second.

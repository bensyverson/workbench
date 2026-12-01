# triage: what is most wrong with the studio

A tool. It reads `diagnostics` and acts with `reveal`.

Its one view, `triage.view.worst`, shows the count of errors and of warnings, and the most serious problem: the first error listed, or with no error the first warning, with its code, source, message, fix and place. When that problem has a file and a line, pressing it (the box or its button) shows the line in the editor; otherwise nothing is pressable. With no problem it says "Nothing is wrong."

```js
import { triage } from "triage";
// in .show(…): { share: 1, cell: triage.view.worst }
```

# sheet

A printed sheet: boxes in boxes, text set in typefaces of the `face` language. `import { sheet } from "sheet"`.

```js
sheet("<name>")
  .width(<millimeters>)
  .face(<face Program>)          // once per typeface
  .box(<box>)                    // the sheet itself
```

A box is `{ margin: <mm, optional> }` plus one of:

- `text: "<words>", face: <face Program>, size: <points>, weight: <a weight that face cuts>`
- `across: [<box>, …]` (equal widths)
- `down: [<box>, …]`

In the composing file, add each face as a part and wire it: `.wire(<face>.out.measures, <sheet>.in.metrics.<face name>)`.

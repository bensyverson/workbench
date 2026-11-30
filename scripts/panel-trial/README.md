# panel-trial: enough of the layout draft for blind legs to write panels

Trial code for [the layout draft](../../project/2026-11-30-layout-preview-draft.md): the `ui` builder (`ui.js`), the solver (`layout.js`, which measures text with [the preview spike's](../preview-spike/README.md) estimator; `problems.js`, the problems and their fixes), the text preview (`report.js`) and the picture (`picture.js`). No page, and `send` is checked for its shape only, not against a package's declarations.

```sh
scripts/panel-trial/check.sh <panel file> [--state <name>] [--size <w>x<h>] [--png <file>.png]
```

Exit 0 when every state is clean, 1 on errors or problems, 2 on a wrong command. `--png` writes `<file>.png` for one state and `<file>.<state>.png` for several (characters other than letters, digits, `_` and `-` become `_`), plus `.tab<n>` or `.tabs<n>-tab<n>` for each tab after a first.

**What a blind agent gets:** [GUIDE.md](GUIDE.md), a task and `check.sh`. Not this file, not the draft (it has worked panels), not the source.

**Error codes:** `L001` layout threw, `L002` no node returned, `L003` not pure, `L004` unknown prop, `L005` bad prop value or numbers that disagree, `L006` color literal, `L007` scroll on a fit box, `L008` bad or missing send, `L009` bad child or grid row, `L010` bad arguments, `L011` no module or no `layout`, `L012` bad previews, `L013` duplicate key.

**Tests:** `*.test.js` here, run by `npm test`.

## The picture's font

`font.js` is generated: a subset (Latin, Greek, Cyrillic, punctuation, currency, arrows, math, box drawing, blocks) of X11 misc-fixed `10x20.bdf`. The font is public domain; its `COPYRIGHT` line reads "Public domain font.  Share and enjoy." It comes from Markus Kuhn's package, <https://www.cl.cam.ac.uk/~mgk25/ucs-fonts.html>. To generate it again, unpack the file into an empty folder, outside the repo:

```sh
curl -sSfLO https://www.cl.cam.ac.uk/~mgk25/download/ucs-fonts.tar.gz   # sha256 702fd1cdef9123e1871622a897727977c0933a420c50c94198f5bb22de8f0f8a
tar -xzf ucs-fonts.tar.gz 10x20.bdf                                     # sha256 3c302599929cf4c4ad6a867d11b12d53b2260e02bebb96c8c53f93797f027fa6
node scripts/panel-trial/make-font.js <folder>/10x20.bdf
```

## The recorded legs

`runs/` holds the blind legs of 2026-11-30 (each leg's panel, the tasks and the planted file), with [the findings](../../project/2026-11-30-panel-dogfood-findings.md). They are records of the language as first drafted and **no longer all run**: the solver refuses their array grid rows and their `fill` prop and color.

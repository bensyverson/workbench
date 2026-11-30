# panel-trial: enough of the layout draft for blind legs to write panels

Trial code for [the layout draft](../../project/2026-11-30-layout-preview-draft.md): the `ui` builder (`ui.js`), the solver (`solve.js`, which measures text with [the preview spike's](../preview-spike/README.md) estimator) and a text preview. No pictures, no page, and `send` is checked for its shape only, not against a package's declarations.

```sh
scripts/panel-trial/check.sh <panel file> [--state <name>] [--size <w>x<h>]
```

Exit 0 when every state is clean, 1 on errors or problems, 2 on a wrong command.

**What a blind agent gets:** [GUIDE.md](GUIDE.md), a task and `check.sh`. Not this file, not the draft (it has worked panels), not the source.

**Error codes:** `L001` layout threw, `L002` no node returned, `L003` not pure, `L004` unknown prop, `L005` bad prop value, `L006` color literal, `L007` scroll on a fit box, `L008` bad or missing send, `L009` bad child or grid row, `L010` bad arguments, `L011` no module or no `layout`, `L012` bad previews, `L013` duplicate key.

Tests: `solve.test.js`, run by `npm test`. They cover sizing only.

The blind legs of 2026-11-30 are recorded in `runs/` (each leg's panel, the tasks and the planted file), with [the findings](../../project/2026-11-30-panel-dogfood-findings.md). A record: `check.sh runs/<file>` reruns one against the trial solver.

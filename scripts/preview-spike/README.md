# preview-spike: measuring text and drawing a preview with no browser

Spike code behind [the preview spike findings](../../project/2026-11-30-preview-spike-findings.md). Disposable: nothing imports it, and it has no tests. `estimate.js`, `png.js` and `draw.js` import no Node built-ins; the rest are Node tools.

```sh
node scripts/preview-spike/measure.js all --detail   # widths, wrap, truncate, table: Node estimates against WebKit
node scripts/preview-spike/measure.js wrap           # one of the four; widths without --detail prints the common strings only
node scripts/preview-spike/picture.js panels  --font <6x13.bdf> --out <dir> [--scale 2] [--names] [--web]
node scripts/preview-spike/picture.js sizes   --font <6x13.bdf> --out <dir> [--scale 2]
node scripts/preview-spike/picture.js reading --font <6x13.bdf> --out <dir> --seed 11 --scale 1
node scripts/preview-spike/picture.js score   --font <6x13.bdf> --out <dir> --seed 11 --answers <transcription>
```

`measure.js` and `panels --web` run **`sleepy`** (headless WebKit, `/opt/homebrew/bin/sleepy`). The other verbs need only Node. `panels` writes a PNG and a text report per panel; the boxes are written by hand, there is no solver.

**The font** is not in the repo. It is X11 misc-fixed from Markus Kuhn's package (public domain, as `6x13.bdf`'s `COPYRIGHT` line says); unpack it into an empty folder:

```sh
curl -sSfLO https://www.cl.cam.ac.uk/~mgk25/download/ucs-fonts.tar.gz   # sha256 702fd1cdef9123e1871622a897727977c0933a420c50c94198f5bb22de8f0f8a
tar -xzf ucs-fonts.tar.gz 6x13.bdf                                      # sha256 d00cf1cbaed055bb91d11c80e063d5d2d3b66552a7f2ead7161ee3780f9123f0
```

**Reading test:** `reading` writes the picture and a `.answers` file; transcribe the picture without opening the answers, then `score` it.

## Traps

- **`sleepy` fails inside the Bash sandbox** → run these with the sandbox off. (confirmed 2026-11-30)
- **A worktree agent's `sleepy eval …` is refused as a shell `eval`** → `browser.js` reads results with `sleepy dom`. (confirmed 2026-11-30)
- **Setting CSS `font` resets `font-kerning` and ligatures** → set them after the shorthand, or widths and wraps are measured kerned. (confirmed 2026-11-30)
- **`sleepy shot --scale 2` exits 5 on a 1x display** → shoot at scale 1. (confirmed 2026-11-30)

# scripts/glyphs-check: a .glyphs export checked by the real consumers

`check.py <file.glyphs> [...]` checks a Glyphs file the way a font editor and a compiler would, and exits 0 when every file is clean, 1 when a file has a finding, 2 when the checker cannot run (usage, a file it cannot read, or no interpreter with the packages). For each file it finds:

- **a duplicate glyph name** (from the file's text, before anything loads it: glyphsLib raises a bare `KeyError` on one, so the text scan names it first),
- **no glyphs** — an export with zero glyphs is a failure, not a pass,
- **a zero-length segment** — a segment with no extent: two consecutive coincident on-curve nodes, or a curve whose on-curve start, two handles and end are all one point; the closing pair of a closed path included. One or two retracted handles on a segment that still has extent is legal and is not flagged — with the glyph, the contour (from 0) and the node indexes,
- **glyphsLib.GSFont** refusing to load it,
- **glyphsLib.to_ufos** refusing to convert it,
- **ufo2ft.compileTTF** refusing to compile it.

One pass reports everything wrong with a file, whether or not it loads. The checker runs on the fonts' virtualenv, taken from `$GLYPHS_PYTHON`, default `~/wb-trials/glyphs-venv/bin/python`; it re-runs itself under it and says how to make the venv when it is missing:

```sh
python3 -m venv ~/wb-trials/glyphs-venv
~/wb-trials/glyphs-venv/bin/pip install glyphsLib fontTools ufo2ft
```

`test/` covers the findings on small hand-written fixtures (a good file, a duplicate name, coincident nodes, retracted-handle curves, an all-coincident curve, an empty file) and the venv hint, skipping with a message when the interpreter is absent, so `npm test` stays green on a machine without it.

It came from a Grotesk finding: the digit eight's first contour closed on a point a rounding's width away from its start, exporting a zero-length segment. A real export is checked like any other:

```sh
~/wb-trials/glyphs-venv/bin/python scripts/glyphs-check/check.py myfont.glyphs
```

## Traps

- **The export rounds coordinates to a tenth** → two points a rounding apart export as one node; the checker sees coincident nodes, not the tiny gap behind them. Judge the recipe, not only the file. (confirmed 2026-12-11)

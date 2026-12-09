# scripts/gallery-index: the gallery's index page

`node scripts/gallery-index/build.js <gallery.json> <out folder> [--title <text>] [--shots <folder>]` writes `index.html` (a card per entry: picture, title, about, a link to the entry's own artifact) and copies each entry's `shots/<name>.png` beside it. The manifest is [examples/gallery/gallery.json](../../examples/gallery/gallery.json); the shots default to the `shots/` folder beside it. The page is body content only, as the artifact publisher wants, and its links open in a new tab (`allow-popups` is in the artifact sandbox's policy, see [the probe findings](../../project/2026-12-08-claude-ai-probe-findings.md)).

It refuses (exit 1, nothing written) an entry with no `artifact` URL, one that is not `https`, a repeated or odd name, or no picture. `lib.js` holds the rules and the page; `test/` covers them.

Why an index and not one page with a picker: each Rust-page bundle carries its own core (about 4.5 MB a page), the picker would need `web/` to host several workbenches, and the artifact's frame policy for nested frames is unprobed.

## Traps

- **`build.js` refuses an entry with no artifact URL** → publish that entry's page first and put the URL in `gallery.json`; the index cannot link to what does not exist yet. (confirmed 2026-12-08)

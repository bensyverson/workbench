# scripts/frame-profile: where a workbench's load and frame time go

The scripts behind [the frame profile](../../project/2026-12-04-frame-profile.md) (leaf `7soE7c`, session 45), kept as they were run so its figures can be reproduced. They are throwaway-quality and carry `// @ts-nocheck`: run them from the repository root, and edit any absolute scratch path a script names before rerunning.

- `7soE7c-drive.mjs <workbench.js> [--reps n] [--rebuilds n] [--prof dir]`: kit/wb's `open` and `play` in-process, timed per phase, with optional CPU profiles and a count of rebuilds.
- `7soE7c-drive-copy.mjs`: the same, against a kit copy whose `scripts/wb/env.js` loads modules from short `file://` URLs instead of `data:` URLs (made by hand, as the profile's Method says).
- `7soE7c-agg.mjs`, `7soE7c-groups.mjs <profile>`: group a `.cpuprofile`'s self time by kit folder and inclusive time by named function.
- `7soE7c-edit.js`, `7soE7c-inject.js`, `7soE7c-loadfacts.js`: page snippets (not modules), the page-side timers and module-request counts used with headless WebKit (`scripts/stall-probe`, deleted 2026-12-08; at the tag `js-gallery-final`).
- `7soE7c-note.txt`: the agent's working notes.

## Traps

- **A `wb` rebuild costs ~18x a page rebuild** → kit/wb loads modules from `data:` URLs, so every stack frame carries the module text; compare against the page, or the short-URL copy. (confirmed 2026-12-04)

# scripts/theme-contrast: low-contrast text on the workbench page

Counts, for every example workbench, the text `sleepy contrast` finds below a ratio on [the workbench page](../../kit/page/host/README.md), in a theme. Needs `sleepy` on the `PATH` and a server of the repository root ([scripts/serve](../serve/README.md)).

```sh
node scripts/theme-contrast/run.js --base http://127.0.0.1:<port> --theme dark --theme light --list
```

| Flag | |
|---|---|
| `--base <url>` | the server (`http://127.0.0.1:8765`) |
| `--theme <light\|dark>` | repeatable (`dark`) |
| `--min <ratio>` | `3` |
| `--only <name>,<name>` | these compositions alone |
| `--list` | print each finding |
| `--jobs <n>` | pages measured at once (`3`) |

**What is measured.** One composition per folder of views: `examples/gallery/gallery.json`'s entries (a package's later presets add no view), then each other folder of `examples/gallery` with a `workbench.js`, unless an entry already shows something inside it (a package shown alone by a preset, whose folder's workbench file is then not measured). Exit 0: every composition was measured, whatever was found; 1: one could not be, or `--only` named none. The page is 1600 by 1000; `unhide-panes.js` shows every tab pane, since hidden text is skipped. A finding is counted as host chrome (a dock strip, a layout's tab bar) or as in views (everything else).

## Traps

- **White or pale labels of a framed view are listed against `#ffffff`** → `sleepy contrast` does not see a ground painted in the frame's `<svg>` behind a `wb-at` label's own `<svg>`; judge those from a screenshot. (confirmed 2026-12-03)

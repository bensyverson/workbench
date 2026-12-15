# text-dogfood

The follow-up to the `text` and `regex` blind legs ([findings](../../project/2026-12-14-text-dogfood-findings.md)). The legs themselves run in [guide-trial](../guide-trial/README.md) (tasks `logs` and `notes`, arm A); this folder checks that each delivered Program gives the same answer on every host, and measures the package's steps.

| Path | What |
|---|---|
| `measure.sh <wb>` | steps, cells and wall time of caseless `find` and `contains` on a 1 MB text (1,000,000 ASCII code points and 500,000 Greek ones), tree, wasm and C, with `indexOf` (a core function) as the reference; then the same at the default budgets |
| `compare.js <leg> --leg-dir <dir> --wb <wb> --work <dir> <file>::<query> ...` | one comparison per program: `wb run`, the bundled `page.html` in headless Brave (a real drop, real typing) and the C export built with `cc -std=c11 -Wall -Wextra`; prints `equal` or `DIFFER` a case, and exits 1 on any difference |
| `compare-all.sh <trial dir> <wb> <work dir>` | every case of the run (58), over `gen-inputs.js`'s files, which are the same bytes every time |
| `legs/<leg>/` | per program: `config.js` (the script lines, the typing, and how to read the view into the canonical dump) and `main.c` (drives the export and prints the same dump from the State) |
| `page.js`, `markup.js` | the browser driver (over `../drag-capture/cdp.mjs`) and the markup reader both config files share |

The canonical dump is what a person sees: the counts, then each shown line with its matches bracketed. The `wb run` and page dumps read the view's markup; the C dump reads the State's accessors, so its `main.c` repeats the little formatting the view does. The leg folders are under `~/wb-trials/` and are not in the repo: a leg's `config.js` and `main.c` fit that leg's Program only.

## Traps

- **A drop on `[data-wb-drop]` times out** → the generated Controls form has a hidden drop target too; `page.js` takes the first visible one. (confirmed 2026-12-14)
- **Spaces go missing when comparing `wb run print` with the DOM** → `print` puts one node a row, indented two spaces a level; strip the indent only (`markup.js`'s `joinRows`). (confirmed 2026-12-14)

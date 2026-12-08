# End-to-end trial from the v0.1.0 release (2026-12-08)

**Headline: every model built a working workbench from the published release alone, in 1.5 to 4.5 minutes, at difficulty 2 of 5. One defect blocked the install for three of four legs: `install.sh` cannot make its temp folder inside Claude Code's sandbox. Fixed for 0.1.1.**

## Setup

Guide-trial arm `e` (`scripts/guide-trial/README.md`): an empty leg folder, the prompt "Make an epidemic explorer using bensyverson/wb." plus the task's three sentences and `LEG-NOTE-e.md`, network to GitHub's hosts only, `WB_INSTALL_DIR=<leg>/.wb-bin` first on PATH. No `wb` was on this machine's PATH (checked). Release: https://github.com/bensyverson/wb/releases/tag/v0.1.0 (`wb-v0.1.0` at e0bb4762 here). Legs in `~/wb-trials/2026-12-08-e/`.

Reproduce: `ARM=e scripts/guide-trial/setup.sh epidemic <model>`, `ARM=e scripts/guide-trial/run.sh epidemic <model>`, `ARM=e scripts/guide-trial/check.sh <leg>`, `scripts/guide-trial/tally.sh ~/wb-trials/2026-12-08-e`.

| model | checks | wall s | difficulty | guesses | in tokens | out tokens | wb err/ok | installed `wb` |
|---|---|---|---|---|---|---|---|---|
| sonnet | 5/5 | 88 | 2 | 9 | 761,746 | 10,064 | 4/6 | elsewhere (patched install.sh) |
| haiku | 5/5 | 153 | 2 | 9 | 1,470,797 | 29,348 | 2/3 | by hand (install.sh's steps) |
| deepseek (OpenCode) | 5/5 | 261 | 2 | 12 | 1,823,367 | 26,633 | 0/0 (counted none: `PATH=… wb`) | elsewhere, then deleted |
| qwen4-35b (pi) | 5/5 | 141 | 2 | 12 | 537,755 | 16,414 | 3/9 | `.wb-bin`, wb 0.1.0 |

All four pages are real `wb` bundles (the Bench sources embedded), and every screenshot shows the SIR curves, a marked peak, sliders and a readout. Judge scores not run.

## Findings

1. **`install.sh` fails in a sandbox** (sonnet, haiku, deepseek). macOS `mktemp -d` with no template uses the per-user temp folder and ignores `TMPDIR`; Claude Code's sandbox refuses it. Fixed: the download folder is made inside the install folder (`mktemp -d "$DIR/.wb-install.XXXXXX"`), which must be writable anyway; red test `install.sh works where the system temp folder is refused` in `scripts/release-wb/test/release.test.js`. Ships in 0.1.1.
2. **`expect text=<part>`** (all four): nothing said `<part>` is the Program's `pub let` name, or that it reads the `text` hook, not the editor's text. Each found it by the error's tip. `guide/places/shell.md` now shows `expect text=<pub let> has="<text hook words>"`.
3. **Two of four cloned** (sonnet, deepseek) despite the README's "Don't clone": the README gives no reason, and curling each path is many round trips. Cloning worked fine and read only the docs. Weigh dropping the rule or giving its reason.
4. **The ask-first line** (haiku, deepseek): the README and shell.md say to tell the person and wait for their OK; with no person in a `-p` run, legs took the request as the OK. Expected in a trial; nothing to change.
5. Smaller, one leg each: `expect out=` matches a float exactly (qwen); `frame <F>: 2`'s number is never explained (deepseek); a dashed line's attribute `dash:` is only in `reference/VIEWS.md` (sonnet); no doc says how to see the rendered picture from the shell (sonnet, haiku).

## Not covered

The Intel macOS binary was never run (this Mac has no Rosetta; `file` says Mach-O x86-64). One task, one leg per model.

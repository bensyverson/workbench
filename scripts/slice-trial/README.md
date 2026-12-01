# scripts/slice-trial: the in-page agent's prompt, tried blind

Probe 2 of [the thin slice](../../project/2026-12-01-thin-slice-plan.md): the one prompt the page's agent is sent for [`examples/survey`](../../examples/survey), and a check of what comes back.

## Usage

```sh
node scripts/slice-trial/build.js "<request>" --out <prompt>.md   # writes the prompt, prints its size in bytes
node scripts/slice-trial/build.js "<request>"                     # the prompt on stdout, its size on stderr
node scripts/slice-trial/check.js <returned file>                 # wb check on it, beside survey's packages
```

`build.js` exits 1 when the prompt is over 256 KiB (`sample`'s cap) and 2 for a bad invocation. `check.js` copies the file, as `workbench.js`, into a temporary folder with copies of survey's packages and passes on `wb check`'s output and [exit code](../wb/README.md); it exits 2 when the file cannot be read.

The prompt is the page's: it speaks of an `apply({ text })` tool. A blind leg has no such tool, so its dispatch says only where to put the text it would pass, and each check's output is what the tool would have returned.

## What the prompt holds

The instructions; the composer's sections of [the workbench README](../../kit/workbench/README.md) (`GUIDE_SECTIONS`), links left as their words; for each package its generated reference ([kit/package](../../kit/package/README.md)'s `packageReference`) and its Dialect, Grammar, Runtime, UI or tool source; the file in force; the diagnostics in force; the request. The UI source is there because the reference prints no views and no Controls. The runtime source is there because blind legs could not tell what a param did without it. No view module is included.

| File | Holds |
|---|---|
| `prompt.js` | `buildPrompt`, `guideFrom`, `byteLength`: strings in, string out, no import, so a page can load it |
| `build.js` | reads survey and loads it as the page does, for the references and the diagnostics in force |
| `check.js` | the temporary folder and `wb check` |

## Traps

- **`guideFrom` takes README sections by title** → a renamed `##` heading in kit/workbench/README.md fails the build by name; update `GUIDE_SECTIONS`. (confirmed 2026-12-01)

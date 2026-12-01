## Difficulty

2: `defineTool`, the `diagnostics` fact and the `reveal` action were documented well enough that the check passed on the first run; the guesses were about what the fields mean, not how to write them.

## What I wrote and why

- `triage/triage.tool.js`: `defineTool("triage", …)` reading `diagnostics`, acting `reveal`, with one panel view, `worst`.
- `triage/worst.js`: the layout and its previews.
  - The shown problem is the first entry with `severity: "error"`, else the first entry. I did not sort, so "the first one the kit lists" is the list's own order.
  - Counts come first, then one shaded, outlined card, which sets the problem apart. No other problem is listed.
  - All text wraps, there is no `maxLines`, and the column scrolls, so a long message is never cut.
  - With a file and a line, the card has `send` and also holds a button, "Show line N". I used both because a box with `send` alone may not look pressable and has no keyboard (view/README), while the button does both jobs. Without a file and line there is neither.
  - With no problem it shows "0 errors", "0 warnings" and "Nothing is wrong."
- `triage/README.md`: the package page says a tool's reference says what it reads, does and shows.
- `triage/wb-package.json`: the manifest; `files` written by `./hash.sh triage`.
- `workbench.js`, two added lines:
  - `import { triage } from "triage";`
  - `{ share: 1, cell: triage.view.worst },` as a third item of the existing row, so it has its own room. I did not put it in the controls/readouts tabs, where it could be hidden. The existing shares (3, 1) are unchanged, so the marks go from 3/4 of the width to 3/5.

## Where the pages made me guess

- "`reveal` | `{ file, line }`, both required | the editor shows that line of the workbench file". The task says "a known line of a file". I could not tell whether `reveal` works for a diagnostic whose `file` is a package's file, or only for the workbench file. I made any diagnostic with both `file` and `line` pressable, following "Give no send to what cannot be acted on (a diagnostic with no `file` or no `line`)". If `reveal` only handles the workbench file, a package-file problem would look pressable and not work.
- "a list of `{ source, code, severity, message, fix?, file?, line?, text }`". `text` is not explained. I guessed it is a printed form of the whole diagnostic and showed `code`, `source`, `message`, `fix` and `file:line` instead. If `text` holds more than those, it is not shown.
- "`source` is a label to group by". I show it beside the code. I don't know what values it takes; those in my previews (`workbench`, `lead`, `studio`) are made up.
- The pages don't say whether the list includes the kit's load and run diagnostics, or only what `wb check` prints, or in what order. I took the list as given.
- No tool message misled me. `check.sh`'s G002 and G004 before I had written anything said what was missing.

## How I know it works

- `./check.sh`: before writing this report it showed 0 errors and the same 3 warnings (S126 twice, S120), now at line 19 because of my import line; `triage` was "a tool: 1 view, its previews checked". Its only complaint then was the missing `REPORT.md`.
- `wb preview triage worst` showed "problems: none" for the states I read:
  - warnings only: the first warning, a button for line 18
  - an error listed after a warning: the error is chosen, with the right counts
  - an error with no place: no `send`, no button
  - nothing wrong: "Nothing is wrong."
  - 160x200: the content scrolls and nothing is clipped
  - `fileOnly` (a file but no line), added afterwards: previewed on its own
- I looked at one PNG (the warnings state, 240x600).

What I could not see:
- The view on the studio's real diagnostics. `wb preview workbench.js triage.view.worst` shows the previews' sample data (its "workbench.js:18" is mine, not the live line 19).
- The page in a browser: whether pressing moves the editor, how the card and button look and feel, and how wide the third column is on a real screen.
- On a short or narrow cell the button is below the fold until you scroll; the whole card is still pressable.

## What I wanted to write and could not

- A way to preview or test the tool against the workbench's actual diagnostics, with no browser.
- A statement of which files `reveal` can show, or a flag on each diagnostic saying it can be revealed.

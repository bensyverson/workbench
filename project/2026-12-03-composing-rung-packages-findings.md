# Composing the rung packages for uses their authors did not plan

*2026-12-03, session 37, leaf `pfhLiH`. Three blind builds with the kit's author documents and `wb`, no kit source; each got copies of gallery packages and a task. This was also auto-wiring's first use ([design](2026-12-03-auto-wiring-draft.md)). Nothing was seen in a browser.*

| Build | Leg | Result | Package edits | Difficulty |
|---|---|---|---|---|
| A lens designed in the bench photographs the camera's scene | Sonnet | works: changing a radius, f-number or format changes the picture | one output on `lensbench` (the camera record, two frames) | 2 |
| A face shaped in Grotesk reflows the page layout | Sonnet | works: width, stem and tracking change the line count | one output on `grotesk` (the metrics table), about 35 lines | 2 |
| Three bounce boxes into one roll, a glue rule raising the third's gravity | Haiku | works, but `check` exits 1 | none | 4 |

## What it says

- **The seams held; the missing thing was an output.** Both Sonnet builds needed only the producer to publish a record it already had. No consumer was edited. A workbench file cannot build a record from several values, so a package that publishes only scalars cannot feed a record input.
- **Auto-wiring read as intended.** The two Sonnet builds wrote no page wire at all and hit no key clash. The Haiku build shared `kick` from the key error and hid two Controls.
- **`.hide` was unusable on a package whose own view sends to the hidden input** (three W009 errors, the fix pointing back at the `.hide`): issue `aWBbvP`.

## Friction, by builds that hit it

| Gap | Builds | Smallest change |
|---|---|---|
| `wb run` cannot set a param or make an argument edit, so a design change was shown by editing copies of the file | A, B | `--input '<T>:<part>.param.<name>=<value>'`; an argument form for Grips |
| The docs do not say an edited package must be rehashed; K006's fix prints a path that fails outside the kit's repository | A, B | say it in API.md; print the script's real path |
| Feeding one part's Control into another drops the receiver's limits: a longer text stops Grotesk (N002) | B | a warning at the wire when the source Control's bounds exceed the target Control's |
| A missing `page` import gets an unrelated H005 fix | B | name the import |
| S201's headline and `to:` line disagree when `set` fills a field | A | say which fields `set` filled |
| `bounce` publishes no hit count, so a rule counts note events against a queue limit | C | a value output on the package |
| A page layout cannot draw the shaped letters, only their measurements | B | package work: a wider seam |

## Not tested

A person using either composition in a browser. Haiku on the two record compositions.

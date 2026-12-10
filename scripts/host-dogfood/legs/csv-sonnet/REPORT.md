REPORT: csv-sonnet leg (task csv). File: /Users/ben/git/workbench/scripts/host-dogfood/legs/csv-sonnet/csv.bench

1. Runs: 4 runs of check.sh; 1 errored, 3 ok.
- Run 1, errored: `csv.bench:205:6 A048 col may be none here`. I had written `if sortCol == none { return kept }` and then `let col = sortCol`. The message told me to test first or use `??`, and I had just tested. I wrote `let col = sortCol ?? 0`, a fallback that can never run.
- Run 2, ok ("all passed", `uses: host.file.pick`).
- Run 3, ok. It was the check inside a command whose own script then failed.
- Run 4, ok, after I added the GUESS and STRAIN comments.
- Something changed my file on disk between runs. The harness said it changed, and it grew from about 380 to 439 lines, so I assume a formatter inside check.sh. I wrote a `▼` escape in a string, and later the file held the literal glyph. I never learned whether `\u` is legal, because LANGUAGE.md's escape list has no `\u`. I left the glyphs in.

2. How hard: 3 of 5. The hardest part was the large-file policy. The draft gives you `window` to read a prefix and `max` to refuse a file, but nothing to page through a blob. I settled on: read the first 2 MiB, cut back to the last newline, keep at most `maxRows` rows, and say so in the view.

3. Per component:
- HOST.md: clear on `.file`, `Blob` and `window`, and `[host.by-use]` made the Program shorter than I feared. It does not say what happens to a file refused by `max`, or what `[File max 1]` does when two files arrive in one step. It says nothing on the cost of hashing a state that holds 20,000 parsed rows. The Blob-digest trick only helps if the Program keeps the Blob and re-reads it, and I did not.
- host.bench: the doc comments answered my questions. `window(b, from: i64, count: int)` has a different shape from `asBytes`, and `size` is a field here but "a property" in HOST.md. Neither caused trouble.
- RUN-VERBS.md: `pick`, `expect text=` and `expect effect=` are enough for the main path. See section 8 for the gaps.
- Kit pages: LANGUAGE.md and MODULES.md were precise. VIEWS.md's `send`, `play` and `.record` rules carried the whole UI. What misled me was `[absent.narrowing]` against `let col = sortCol` (A048, run 1). Nothing says a `let` copy of a narrowed optional stays optional.
- Checker messages: A048's tip is right in general but wrong when the test was already written. No HD code fired, so I cannot judge the HD messages.
- Rule ids:
  - host.by-use: clear.
  - host.file-control: clear.
  - host.gestures: clear on `pick`/`drop`, unsure that they work on a `.div`.
  - host.blob-read: clear.
  - host.bytes: unsure. `startsWith` and `lastIndexOf` on Bytes were not stated.
  - host.persist, host.date, host.effect: not used.
  - host.outcome-port: not used.
  - host.refuse-up-front: unsure what the page shows for a `.file` Control when the capability is missing, since a `.file` Control is part of the Program's UI.
  - decide.bytes-lists: clear.
  - control.kinds (`.record`): clear.
  - gesture.play: clear.
  - port.events (`last`): clear.

4. Guesses (8). The line numbers are mine; the Program holds each as a `// GUESS:` comment.
- GUESS: `window` must be imported bare (`use host { File, window }`) for `<blob>.window(…)` to resolve. [call.ufcs] says so, but HOST.md's `use host { <name>, … }` example never shows a function.
- GUESS: a literal `0` is the `i64` `from`, and `window` returns fewer bytes at the end of a small file. host.bench says fewer, HOST.md does not.
- GUESS: `Bytes.startsWith([0xEF,0xBB,0xBF])` and `.slice(3)` work as they do on `[u8]`. [decide.bytes-lists] covers it, but only if you read the Decided section.
- GUESS: `Bytes.lastIndexOf(10)` takes a `u8` literal. A line in the HOST.md Bytes table would settle it.
- GUESS: an `inout` parameter may be assigned whole (`st = State()`). LANGUAGE.md's `inout` section only shows field assignment.
- GUESS: a record whose fields all have defaults is made with `State()` ([lang.state]). That rule does say it.
- GUESS: `on: pick(given)` and `drop: drop(given)` go on a plain `.div`. HOST.md says "the element"; VIEWS.md has no `pick` row in its gesture table.
- GUESS: `.record` takes no parentheses. The control.kinds table shows it bare.

5. Strains (4):
- STRAIN: I wanted a filter that ignores case, `lower(cell).contains(lower(needle))`. `lower` is a host call that logs a result per distinct argument, so each keystroke would log thousands of entries. The filter is case-sensitive, because Bench has no case conversion.
- STRAIN: I wanted to pick the filter column by name from a menu. A `.choice` needs an enum, so each column gets its own button that sends an int index.
- STRAIN: `.file(max: …)` refuses a larger file at pick time and logs nothing, so a person sees nothing happen. I wanted to accept any size, read a part and say so. `max` is also an `int`, so the limit is under 2 GiB (I used 256 MiB).
- STRAIN: `let col = sortCol` after `if sortCol == none { return … }` is still `int?` (A048). I wrote a `?? 0` fallback that never runs.

6. What I reached for first:
- A file API with `FileReader` and `await file.text()`. The draft has no async, and `.file` plus `window` replaced it.
- `String.toLowerCase()` for the filter. Bench has no case conversion; the host call was the only route, and I rejected it for the logging cost.
- Sorting with `sort((a, b) => a - b)` over parsed numbers. Bench's `sorted` takes a `less` returning bool, so I wrote `numLess`.
- `▼` for the arrows. Unknown whether it is legal (see Runs).
- `if let` for the optional file and table. Narrowing worked on `st.table` and `st.problem` as field paths.
- A `CSV.parse` library call. None exists, so I wrote `splitLine` and `parseTable`, with a fast path for lines with no quote.

7. How the Program reaches the host:
- Only one thing comes from outside: the file. I found it in HOST.md's "A file a person gives the Program" section and in host.bench's `File`. `check.sh` printed `uses: host.file.pick`, which is how I knew the Program used it. The `.file` Control plays into `step`'s `given: [File max 1]`.
- A refused file (`max`, or `accept` not matching) is silently dropped (strain 3).
- What the decode, picker or blob read does on failure I cannot say:
  - `window` past the end gives fewer bytes.
  - Bytes that are not UTF-8 give `String(utf8:)` of `none`, which I turn into a message.
  - A missing `.file` capability: I could not say.
- No clock, no `persist`, no save or decode: the task did not need them.

8. The test script, `csv.wbrun`. It needs fixtures `a.csv` (header `name,qty,note` with 30 rows, qty mostly numbers, one empty, one "n/a"), `b.csv` (a different header) and `bad.csv` (a short row).
```
# csv.wbrun: pick, page, sort, filter, summary, replace, bad file
pick input=given path=a.csv
expect text=csv has="30 data rows, 3 columns"
expect text=csv has="3 left out"
control name=pageMove value=forward
expect text=csv has="Rows 26"
press label="qty"
press label="qty"
expect view=explorer has="▼"
control name=filterFor value="app"
expect text=csv has="shown after the filter"
pick input=given path=b.csv
expect view=explorer lacks="qty"
pick input=given path=bad.csv
expect text=csv has="could not be read"
expect text=csv has="Line 5 has 2 cells"
```
Where the verbs fall short:
- `pick` has no way to give a file of a chosen size, so reading only a prefix is untestable without a real large fixture.
- No verb says "the file was refused by `max`". `pick` errors, but I cannot assert the message.
- `control name=pageMove value=…` is unclear for `.record` Controls. I wrote it as if it took an enum.
- `press label=…` on a `th`'s `button` is a guess, since it works by label.
- No way to assert how many rows the page shows. I can only grep the text hook or the view.
- Exact view text assertions are brittle.

9. The alternative (ALT-HOST-BLOCK.md), judged from reading only, since the draft's check does not cover it. For this task I would rather write against by-use. My only capability is the `.file` Control, which the block form leaves with no entry, so the block would be empty and add a section to a Program that needs nothing in it. The block would have helped in one case. The strain-3 `max` refusal, and the "should I take a huge file" question generally, are a per-capability option a block could carry (`maxBytes`, or a `.refuseWith` outcome). By-use hides that file-size policy inside a Control argument and gives no way to hear it was refused. I would take from the block the idea of an outcome for a refused pick, and the instance name in refusal messages.

10. What I would change:
- Give a pick refused by `max` or `accept` an outcome, such as a `Refused` record on the input, so a Program can say "too big" instead of silence (highest priority).
- Say in HOST.md whether `<blob>.window` needs `use host { window }`. The Bytes table should list `startsWith` and `lastIndexOf` for `Bytes`.
- Document cost: hashing a state that holds rows, and the step budget for parsing 2 MiB of text. I could not tell whether my parse fits.
- A Blob-backed paging story (a line index over `window`) would let a Program avoid holding every row; the draft leaves it to the Program.
- Make `max` an `i64`.
- Consider a case-folding call that is not logged per use, or a host-side `contains` mode.
- Kit pages: say whether a `let` copy of a narrowed optional is narrowed (A048 vs [absent.narrowing]). Document `\u` escapes or refuse them.

11. Where pages leaned on files I was not to read, and contradictions:
- VIEWS.md leaned on VIEW-CODES.md for W, G and H codes, which I did not read. It also names WORKBENCH.md and project documents; I did not read those.
- HOST.md `[host.refuse-up-front]` and RUN-VERBS.md lean on `wb run --help`, which I did not run.
- Contradiction, one: HOST.md says `size` "is a property" while host.bench declares `size` as a record field. This is harmless.
- Contradiction, two: the `.file` Control in a view says "named as the Control is (HD05)", but `check.sh` did not complain when my `given` Control and `step` parameter shared a name, which is correct. I mention it only because the wording suggests a possible clash with a state field `given` I did not have.
- The checker accepted a `▼` escape that LANGUAGE.md does not list. I am unsure whether that is a gap in the docs or in the checker.

12. Counts: 441 lines in csv.bench (after the formatter), 8 GUESS lines, 4 STRAIN lines.
- Left out: no `lower`-based filter (strain 1); no quoted line breaks in fields; no `persist`.
- Notable decisions:
  - A column is numeric when more of its non-empty cells parse as numbers than do not, and non-numbers and empties are left out and counted.
  - Sorting toggles direction by clicking the same header.
  - A file is read up to 2 MiB and 20,000 rows, then the view says so.
  - A second file resets the whole state.

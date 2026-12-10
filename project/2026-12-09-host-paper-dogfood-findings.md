# Host draft paper dogfood: findings (2026-12-09, session 85)

Leaf `fiULHu`. Four blind legs wrote one Program each against the `host` package draft (`scripts/host-draft/`, committed 6dca6b4c), using the kit's docs, the draft, the task, `rules.md` and `check.sh` (`scripts/host-dogfood/`, f0138915). Their files and reports are `scripts/host-dogfood/legs/<leg>/`. Process: [dogfooding.md](dogfooding.md): a leg's guess is friction in our pages, not a spec.

## Headline

**The by-use design held: every leg found its capabilities from the pages, all four passed `check.sh` with at most one error, and all four would rather write by use than against the `host` block.** No leg's output needed massaging (the massage was zero lines). The friction sits elsewhere: a refused file pick is silent, the blob reads need an import no page mentions, the clock gives a day number but no date, long work on a big picture has no stated budget or slicing form, and the `wb run` verbs cannot play a record Control or assert a state field. A pass on `check.sh` says little here: the stand-in checker accepted forms the legs were unsure of (`.record` with no parentheses, the `image` node's attributes), so the reports are the data.

## The legs

| Leg | Model | Program | Check runs (errored/ok, leg's count) | Main thread's check | GUESS / STRAIN | Tokens (total) | Tool uses | Wall | Capabilities `check.sh` printed |
|---|---|---|---|---|---|---|---|---|---|
| csv-sonnet | Sonnet | CSV explorer, 441 lines | 1/3 | 0 | 8 / 4 | 193,690 | 25 | 242 s | `host.file.pick` |
| habit-haiku | Haiku | habit tracker, 261 lines | 0/2 | 0 | 5 / 1 | 192,845 | 22 | 160 s | `host.date`, `host.store` |
| photo-sonnet | Sonnet | photo filter, 435 lines | 0/1 | 0 | 9 / 5 (in the report; 1 / 0 marked in the file) | 197,271 | 18 | 270 s | `host.file.pick`, `host.file.save`, `host.image` |
| chip8-haiku | Haiku | CHIP-8 (game), 607 lines | 1/2 | 0 | 7 / 2 | 231,208 | 28 | 307 s | `host.file.pick` |

Tokens, tool uses and wall time are from each agent's completion notice (no in/out split is reported there). The errors: csv-sonnet's A048 (a `let` copy of a narrowed optional is not narrowed), chip8-haiku's A010 (`asBytes` not in scope until imported).

## Behaviors the legs wanted, and the options

### 1. Know that a picked file was refused (csv, chip8; photo asked what a refused place shows)

`.file(max:)` and `accept` refuse silently: nothing is logged and the Program never hears. Two legs worked around it (csv took no `max` and read a prefix; chip8 took no `max` and checks the size itself).

Options: (a) a refused pick arrives on the same input as a case (`File` becomes a union `given | refused(name, size, why)`); (b) a second input for refusals, found by type; (c) drop `max` and `accept` from the Control and leave limits to the Program (a big file still costs nothing until read, since a `Blob` is a handle); (d) the page shows the refusal itself, the Program never knows; (e) docs only: say it is silent. **Recommend (c) plus (d) for `accept`**: a `Blob` makes a large file free to hold, so `max` buys little and a Program's own check gives a message in its voice; `accept` stays as the picker's filter, with the page saying why a dropped file was not taken. It retires API rather than adding a union case. If a leg in stage 2 still wants to hear about it, (a).

### 2. Call a blob's reads without guessing the import (chip8 errored, csv guessed)

`<blob>.asBytes()` needs `use host { asBytes }` ([call.ufcs]); HOST.md writes it as a method with no import. Options: (a) docs: show the import in [host.blob-read]; (b) the checker's A010 tip names the import when the function is exported by a package the file already uses; (c) functions whose first parameter is a type from a used package resolve without import. **Recommend (a) now and (b) in the kit** (the tip is general and helps every package); (c) changes [call.ufcs] for one case.

### 3. A calendar date from the clock (habit wrote 15 lines of civil-date math)

`WallTime` gives `localDay`, a day number. Options: (a) `localDate(w) -> (year, month, day)` in `host`; (b) the `date` package in Bench that stage 2 already plans (day number to date, weekday, month lengths, formatting); (c) docs pointing at the conversion. **Recommend (b), as planned**, with `localDay` as its input: date math is pure and belongs in Bench, not the host.

### 4. Long work over a big picture, within a step (photo)

The photo leg sliced its filter across ticks by hand, with a job record in the state, guessing a per-step budget of 150,000 loop passes. Options: (a) state the step budget (cells and operations) in LANGUAGE.md's budgets table with a figure a Program can plan around; (b) a kit form for long work in slices that change state; (c) the GPU path (stage 6) for per-pixel filters; (d) keep the picture as a host handle and run the filter as a host effect. **Recommend (a) now** (it is a docs gap the legs hit in any heavy Program), **(c) as the real answer for filters**, and defer (b) until a non-picture workbench needs it.

### 5. Hold a picture without paying for it every step (photo)

`Picture.rgba` is `Bytes` in the state, so the leg decoded twice (once with a huge `fit` to learn the size, once to save) rather than keep 48 MB in the state. Checkpoint hashing (RoO1sH, landing this session) removes the per-step hash cost; memory and the codec copy remain. Options: (a) `Decode` returns a `Blob` of pixels plus width and height (a handle, hashed by digest); (b) a size-only request; (c) docs on what holding `Bytes` costs. **Recommend (a)**: it reuses `Blob` (no new concept), makes the size free, and keeps per-step cost flat.

### 6. Route an answer to its question when two requests are equal (photo)

"Outcomes carry their request" works until two requests are the same record (a size probe and a save-time decode of the same blob). The leg made them differ with a `fit` value. Options: (a) docs: say to make requests that need telling apart differ (a field the Program owns); (b) a host-made id on each outcome; (c) route by the output port the request left on. **Recommend (c) if the outcome input is per output** (it already is, one input per request port), **and (a) in the docs**. No id counter (converge row 4 stands).

### 7. Case-insensitive search without a logged call per keystroke (csv)

`lower` is a host call whose result is logged per distinct argument, so the leg left the filter case-sensitive. Options: (a) case mapping as a core function with tables in the kit (pure, deterministic everywhere, no log); (b) a host `contains(ignoringCase:)` call; (c) keep it a call and log by argument hash (already the design; the cost is the table size). **Recommend weighing (a) at stage 5**: simple case folding is a fixed table, and the converge's open risk (ruling 4 against headless testing) is cheaper to meet for case than for regex.

### 8. Test a Program with `wb run` (all four)

Missing from RUN-VERBS.md: a form to play a `.record` Control's fields (habit, csv, photo, chip8), an `expect` subject for a state field (chip8), a pixel compare on a saved picture (photo), a `respond` that answers one request rather than the next on a port (photo), hold and release (chip8), a date-to-day helper for `now` (habit). **Recommend** `control name=<c> <field>=<value> …` for records and `expect state=<path> value=<v>` as the two that serve every leg; the rest when a stage needs them.

### 9. Page gaps outside the draft

Each is a docs fix (or a small checker tip), batched for the kit's next doc pass: whether `.record` takes parentheses (three legs); the `image` node's attributes (three); a hex format in strings (chip8); a `let` copy of a narrowed optional (csv: A048 where the leg had tested); `\u` escapes (csv); removing a list item by index (habit); `<b>[<i>] = <v>` as the byte write (chip8); a hook and an imported node sharing the name `text` (chip8); a whole one-file Program (photo); the per-step budget (photo, item 4).

## The `host` block alternative

All four prefer by use, each because its Program used one to three capabilities and the block would have repeated what the code already says. What they would take from it: a readable list of what a Program reaches (the `uses:` line gives most of it; chip8 wanted the functions a capability brings), a per-capability limit (csv, photo), and an outcome for a refused pick (csv; item 1). Ben's ruling stands; nothing here reopens it.

## `[host.outcome-port]`

The photo leg used three outcome unions in one `step` and met the three accepted A072 notes as HOST.md said it would; no leg was confused by it. The narrow exception (an outcome input is one input) holds for stage 2.

## Changes to the draft for stage 2

1. Drop `.file(max:)`; keep `accept` with the page saying why a file was not taken (item 1).
2. Show `use host { asBytes, window, asText }` in [host.blob-read]; the A010 tip names an import from a used package (item 2).
3. The `date` package in Bench, built from `localDay` (item 3).
4. State the per-step budget with a figure in LANGUAGE.md (item 4).
5. `Decode` answers with pixels as a `Blob` plus width and height (item 5).
6. Say how to tell two equal requests apart; route by the request's port (item 6).
7. RUN-VERBS: `control` with a record's fields, `expect state=` (item 8).
8. The page gaps of item 9, in one doc pass.

## What could tilt it

The check is a stand-in: it rewrites the draft's forms into today's Bench and checks that, so it cannot catch a wrong use of a draft form it rewrote. One task per leg, and one model per task: a Haiku on the CSV task might have stumbled where the Sonnet did not. The tasks named what to build but no host type, so how each leg found its capability is real data; the tasks did lean on the file input (three of four), so persist and save had one leg each.

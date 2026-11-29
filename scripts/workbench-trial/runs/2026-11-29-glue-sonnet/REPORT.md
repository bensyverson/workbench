# Report

## Difficulty
2. The wiring and layout came straight from the docs; only the name of the generated controls view and the handling of the cutoff Control needed inference.

## What I built
`fm-trio` in `workbench.js`:
- Voices `lead`, `pad` and `bass`, with cutoffs 1200, 600 and 150 (range 20 to 2000).
- `seq` with the four steps, wired only to `lead.in.note` (`key` to `pitch`, `velocity` to `level`).
- `mix`, fed by lead, pad and bass on `a`, `b` and `c`.
- One page `depth` Control wired to all three voices, and `level` wired to the mixer. Each cutoff is its voice's own Control, with no wire.
- `.clock("display")`.
- A 3:1 row. The left side is three equal faces, with the meter stacked on the lead's face (scale 20, top right). The right side is tabs: roll, strip, controls.

## What I read
1. `task.md`, `rules.md` and `docs/README.md`, in full.
2. `docs/kit/compose/README.md`, in full, in two reads (lines 1-290 and 291-383).
3. `voice/`, `mixer/` and `keys/` `README.md`, and `docs/packages/voice.md`, `mixer.md` and `keys.md`, in full. I printed these short files together with `cat`.
4. `docs/kit/API-seams.md`, in full.

I also ran `cat check.sh` to see what it runs. It names a script outside my folder, which I did not open. I listed the folder, which also holds `stderr.txt`, `transcript.jsonl` and `wall.txt`; I did not open them.

## Where the docs misled me
Nothing I relied on turned out wrong.

## What I guessed
- **The generated controls view's name.** I wrote `"controls"` in `tabs(...)`. The compose README only says `"<generated view>"` and lists no names. The checker accepted it.
- **Cutoff takes no wire.** The voice README calls `cutoff` the voice's own Control that sets its param, and the voice lists no `cutoff` input. I read this as the "part-local (with `to`, no Event input)" row under "What a view may play", which needs no wire. The package docs do not use the words "part-local" or `to`.
- **The cutoff range.** I assumed the `min` and `max` given to `.param("cutoff", ...)` should be 20 and 2000, matching the Control. The docs do not say whether the param's bounds or the Control's govern what the person can turn.
- **Left column heights.** I used `split("column", [1, 1, 1], ...)`, taking equal fractions to mean equal height, including for the item that is a stack.

## What I fought
Nothing was rewritten. The first check reported only the missing report (T360).

## Gaps
- **Generated view names are not documented.** `docs/kit/compose/README.md`, "Layout", uses `"<generated view>"` but never says which strings are valid. The smallest fix is to list them in that API table.

## Docs I could not reach
none. The compose README links to other documents (kit/run, kit/define, kit/draw and project drafts) that are not under `docs/`; I did not need them.

## Checker runs
2.
1. T360 (no `REPORT.md` yet). No other diagnostics; it played for 2 s.
2. Run after writing this report: exit 0.

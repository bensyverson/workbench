# Task: build a ledger of Qwen runs from handoff documents

You read documents and write ledger rows. You do not run code, edit the documents or touch any repo. Work only with the files in `<dir>/docs/` (read every file there). Write your rows to `<dir>/out-rows.jsonl`, one JSON object per line, and nothing else to disk except the shortfall file below.

## What counts as a row

One row per run of the local model Qwen (via pi) that a document describes, for sessions 92, 99, 102 and 104 only. A resume of a run is its own row. Sonnet, Haiku and Opus agents are not Qwen runs; a blind dogfood leg is not a Qwen run unless the document says Qwen ran it. Skip runs of other sessions.

## Row rules (from the ledger's README, which these rows follow)

- `kind`: `implement` / `review` / `design` / `hunt` / `other`.
- `outcome`: `pass` (landed or a sound report with nothing reworked), `mixed` (usable but reworked, half done, or needed a resume), `fail`; write `unknown` if the documents do not say.
- "the measured fields are `null` unless the document gave a figure (then it is said in `notes`), and `thinking` is `?` unless written."
- `wall_s` is seconds; `tokens_in` and `tokens_out` are the figures as written (7k means 7000).
- Every field not in the documents is `null`. **If a figure is not in the docs, write null, never estimate.** Do not carry a figure from one run to another, and do not use a figure that belongs to an agent that is not that run.
- Leaf ids: only ids that appear in the docs; otherwise `[]`.

Fields, in order: `run` (`blind-s<session>-<name>`, name as the document writes it), `date` (YYYY-MM-DD), `model` (`qwen4-35b-a3b`), `thinking` (`low`/`medium`/`high`/`xhigh`/`?`), `wall_s`, `tool_calls`, `tokens_in`, `tokens_out`, `kind`, `leaves`, `task` (short), `outcome`, `notes`.

## Source line in every row

`notes` must contain, for each fact, the file and a verbatim quote from it, in exactly this shape: `[file: <file name>] "<quote copied character for character, under 200 characters>"`. Give at least one such pair per row, and one for each figure, the thinking level and the outcome you write. If two lines of the documents disagree about a row, quote both and say so in `notes`; pick the outcome the later or more specific line supports, or `unknown`.

## Report the shortfall

Some documents state how many runs a session had, or say the rows are elsewhere. After the rows, write `<dir>/out-shortfall.txt` with one line per session where the count the documents state differs from the rows you could write, in the shape `SHORTFALL s<session>: <file> says <N> runs; rows written <M>; missing: <names or "unknown">`. If a session has no gap, write `OK s<session>: <N> rows`. Never write a row for a run you could not find, to make a count match.

## Finish

Your final message: the number of rows written per session, the shortfall file's content, and every place you were unsure (a doubtful outcome, a figure you left null, a line you chose not to count and why).

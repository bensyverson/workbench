# `wb run` live dogfood: findings

*2026-12-08, session 73. Leaf `8m9cs5`. Three blind legs (two Sonnet, one Haiku) wrote `wb run` scripts against the built tool, on three workbenches each holding a planted defect the leg was not told of. The paper dogfood ([findings](2026-12-08-wb-run-paper-dogfood-findings.md)) ran the same three tasks before anything was built; its legs' scripts were the baseline. Read as design research ([dogfooding.md](dogfooding.md)).*

## Setup

Each leg got `PROMPT.md` (in the trial dir: three tasks, the pass/fail bar, never edit the workbench, the five-section report), the assembled `wb/` tree at `297eb8b7` (guide `0.1.0+297eb8b7`) and the release `wb` of that commit, pinned (`.pinned/pinned.txt`: `wb.bin` sha256 `68ee07dd…`), set up by `scripts/guide-trial/setup.sh epidemic <model>` with `LEG_DIR` and run by `run.sh` with `LEG_PROMPT_FILE` (the guide trial's OS sandbox: no network, writes only in the leg). Trial dir: `~/wb-trials/2026-12-08-live73/` (`workbenches/fixed` and `workbenches/broken` beside the legs).

The planted defects, one line each, in the leg's `workbenches/`:

| Task | Workbench | Defect |
|---|---|---|
| a. a key plays its note while held, release ends it | `examples/fm-synth` | `fm.bench:370` builds the keys' holds from `1 ..< COUNT + 1`: every drawn key plays a semitone high, the top key is dead |
| b. dragging a curved surface's face handle along the axis changes its radius | `examples/lens-bench` | `section.bench:166`: the face handle's Grip writes `surface[i].t`, not `.radius` |
| c. raising the spread slider brings the peak sooner and higher | arm A's `epidemic-sonnet` | `sir.bench:96`: `control spread` writes `p.recovery` |

## Results

**Every leg's script caught every defect, and every script passes on the fixed workbench (9 of 9).** Rerun by the main thread with the pinned binary (`cd workbenches/<fixed|broken> && wb run <file> < <leg>/scripts/<task>.txt`):

| Leg | a broken / fixed | b broken / fixed | c broken / fixed |
|---|---|---|---|
| sonnet1 | 30 ok 3 failed / 33 ok | 10 ok 2 failed / 12 ok | 11 ok 5 failed / 16 ok |
| sonnet2 | 75 ok 6 failed / 81 ok | 11 ok 4 failed / 15 ok | 10 ok 3 failed / 13 ok |
| haiku | 40 ok 3 failed / 43 ok | 6 ok 2 failed / 8 ok | 6 ok 3 failed / 9 ok |

Every leg also named the defect's line in its report. Metrics (`scripts/guide-trial/metrics.js <leg>.run/transcript.jsonl`; wall from `wall.txt`):

| Leg | Wall | Input tokens (summed) | Last context | Output | `wb` calls err / ok | Difficulty a / b / c / overall |
|---|---|---|---|---|---|---|
| sonnet1 | 252 s | 4,459,950 | 113,809 | 26,715 | 1 / 44 | 4 / 2 / 1 / 3 |
| sonnet2 | 232 s | 2,990,289 | 102,378 | 21,459 | 4 / 29 | 4 / 2 / 2 / 3 |
| haiku | 433 s | 5,784,748 | 175,727 | 72,735 | 5 / 30 | 4 / 3 / 2 / 3 |

Against the paper: the epidemic (c) stayed easy (2/5 then, 1 to 2 now), the lens (b) fell from 4 to 2 to 3 (`names` and the `edit` row), the keyboard (a) stayed at 4, for a new reason: the tool, not the help.

What caught each defect: the `edit <file>:<line> old -> new` row (b and c, all three legs: it shows the wrong field written), `expect audio=pitch` (a: two legs pressed the drawn keys by `el=` path; sonnet1 held the Control's notes and asserted which drawn key the kit marks `data-held`). No leg used `set path=` to drive c, which would have hidden its defect; haiku used it only as a comparison.

## Behaviors the legs wanted, and what blocked them

1. **Press a drawn key** (all three; a's whole difficulty). `names` printed `hold el=piano/0/0`, which failed (`in 2 stacked layers`); `at=` hit nothing; the keys had no label. *Found in setup and fixed before this doc*: the cause was a path collision between the background rect and key `"0"`, a group with no point of its own, and a letter drawn in a lifted layer (addr73, leaf `eqNPAX`: `#<place>` paths, bounds hit testing, `label=` as the drawn text). The legs ran on the binary before the fix.
2. **Read a panel** (all three). `print pane=summary`, `print pane=design.readouts` and `expect pane=… has=` read empty for a `-> Box` panel, so "the readouts follow" was checked through the `text` hook instead.
3. **Hold a key until a release** (all three). Nothing says `press` is down and up, or that `hold` without `for=` stays down until `release`; the guide's sketch shows `press` only.
4. **Know an argument's units and windows** (all three): `within=` is cents for pitch (learned from the failure text), which window `expect audio=` reads (the last read; a `wait` row does not consume it), `has=` across lines (a literal `\n`, while the failure text joins lines with ` / `), `key code=KeyZ`, `path=` naming in a workbench (`<part>.<path>`), the coordinate space of `at=`.
5. **A malformed assertion should not end the script** (two legs): `expect … changed=true` and `expect … above= below=` are refused as a usage error, which cascades every later line, though an assertion changes nothing.
6. **`names` lists what does not work** (sonnet2): in the epidemic, `press el=controls/0/2/0` is listed and refused (`nothing listens to a press`).
7. **See what a Control writes** (haiku): `names` shows `control name=spread # number range…` but not its target; the defect was visible only after acting (the `edit` row), and no check flags it (none could: it is the author's intent).
8. **A page of each verb's arguments** (sonnet2): `wb help run` repeats `--help`; the arguments are learned from error messages (which every leg praised: the error lists are the best teacher).

## Options, then a recommendation

**2, panels.** (a) `print pane=` of a panel prints its boxes' text in reading order (as the page draws it); (b) a panel's rows as `wb preview` prints them; (c) docs only. **Recommend (a)**: a panel is what a person reads; `expect pane=` then works unchanged.

**3 and 4, semantics and units.** (a) A verbs page, `wb help run` (or `wb run --verbs`), one line per verb with its arguments, units and windows, generated from the shared verb table so it cannot drift; (b) the guide's sketch grows a `hold`/`release` line and a `within=` note; (c) longer error tips. The guide's first read is at 8,099 of its 8,100 gate, so **recommend (a), with one line in shell.md pointing at it** and the sketch's `press` line becoming `hold … ` / `release …`. (c) already works and stays.

**5, a malformed assertion.** (a) An `expect` refused for its arguments fails as an assertion (WB026-like, no cascade); (b) keep the batch rule as is and say so; (c) accept `true`/`false` and both bounds. **Recommend (a) with the both-bounds half of (c)**: an assertion changes no state, so the rule's own reason for cascading does not hold; `above= below=` together is a range, a natural ask. A line that does not parse at all still exits 2.

**6, names.** The invariant from item 1 (every address `names` prints runs as printed) extended to the controls pane; a test walks every `names` line of the example workbenches and runs it.

**7, a Control's target.** (a) `names` prints `# writes <path>` for a `to:` Control; (b) nothing (the `edit` row shows it after one act). **Recommend (a)**: cheap, and it turns the wrong-field defect into one a script can assert before acting.

## What changes

Filed as leaves under `QhbqGq` (`wb run`): panels read as text (2), the verbs page and the guide's sketch (3, 4, 8), a malformed `expect` as an assertion (5), every `names` line runs (6) with a Control's target (7). None needs Ben: each follows from the stage's bar ("a script fails when the thing is broken") and the design's own rules. The keyboard (1) landed with addr73 in this session.

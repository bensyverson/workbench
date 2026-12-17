# Stage 6 macOS legs, second round: live `to:` Controls and a loan explorer (2026-12-16)

*Leaf `cxxXNS`. Nine blind legs: CHIP-8, reaction-diffusion (the dish) and a new non-game task, the loan explorer's payoff curve (`loan-mac`), each by Haiku, Sonnet and Qwen (pi, under the new `blind-strict` sandbox). Legs: `~/wb-trials/2026-12-16-b/`; `wb` built from `main` by `scripts/release-wb/build.sh`; table by `bash scripts/guide-trial/tally.sh ~/wb-trials/2026-12-16-b`; checks by `scripts/guide-trial/check.sh <leg>`. Round one: [macos legs findings](2026-12-16-macos-legs-findings.md).*

## Result

**The round-one blocker is gone.** In round one no CHIP-8 or reaction leg could change a parameter through the export, and every one cast `run` to bytes or duty-cycled pause. Now none does: all nine `main.c` files have no cast of `run`, no write into run memory (`grep` over each `main.c`) and no pause duty cycle (the three reaction legs bind a key to `give_pause`, which is a key binding), and all nine records replay on tree and c (a check step each). The reaction legs set feed and kill through `dish_adjust_feed` and `dish_adjust_kill`, as the design intended.

## Metrics

| Leg | Wall s | Tokens in | Tokens out | Check | Difficulty | Round one (wall, in, out) |
|---|---|---|---|---|---|---|
| chip8 Haiku | 491 | 4.74M | 105k | 12/13 | 3 | 776 s, 10.08M, 122k |
| chip8 Sonnet | 106 | 0.66M | 13k | 13/13 | 2 | 244 s, 1.69M, 31k |
| chip8 Qwen | 828 | 2.08M | 58k | 13/13 | 3 | 2097 s, 16.26M, 196k |
| reaction Haiku | 623 | 3.24M | 92k | 15/15 | 3 | 263 s, 2.78M, 49k |
| reaction Sonnet | 78 | 0.57M | 8k | 12/13 | 2 | 258 s, 1.89M, 27k |
| reaction Qwen | 721 | 5.90M | 44k | 12/13 | 3 | 937 s, 3.96M, 48k |
| loan Haiku | 458 | 5.36M | 99k | 17/17 | 3 | new task |
| loan Sonnet | 780 | 0.57M | 11k | 17/17 | 2 | new task |
| loan Qwen | 789 | 2.77M | 51k | 15/17 | 3 | new task |

`wb` calls: 0 ok, 0 errored in every leg (the apps are driven by the app's own flags, not by `wb`). Machine load was about 25 throughout from other work, so wall times are not clean. Round-one checks had 14 to 16 steps; the check set has since been revised, so check counts are not comparable across rounds.

Against round one: CHIP-8 got cheaper for all three (Qwen 2097 to 828 s and 16.3M to 2.1M tokens in; Sonnet 244 to 106 s). The reaction Haiku leg got slower (263 to 623 s). The Sonnet legs for CHIP-8 and reaction took 106 s and 78 s.

## Check failures, and what each says

- **reaction Sonnet and Qwen, "the dish after 300 steps is not in the shot at 1x to 4x".** Both drew from the chemical `v` list with their own palette; Haiku drew from `px` and passed 15/15. `dish.h` calls `px` "the picture of v, made in step" and gives no byte layout, and both legs said so ("it cannot be drawn from without guessing"). A documentation gap for the header comment; the check also compares against the reference render's pixels, which is strict for a task that only asks to watch patterns grow. Decide which to change: say the layout in the header, or let the check judge a dish by structure as `payoffCurve` judges a curve.
- **chip8 Haiku, "the Program's screen after 180 steps is not in the shot at any whole scale".** Its shot (`chip8-mac-haiku.run/macos/chip8.png`) is the ball ROM's sprite drawn right, with the registers, keypad and key help beside it, but each CHIP-8 pixel is a cell with a gap between cells. The check matches the reference's pixels at a whole scale, so a pixel grid with gaps cannot match. A check too strict for a legitimate style, not a defect in the leg.
- **loan Qwen, "no falling curve" (twice).** Its shot (`loan-mac-qwen.run/macos/loan.png`) is a clean payoff curve falling from $350k to $0 over 30 years, with a filled area, a grid, axis labels and a headline. The check misread it: `payoffCurve` takes the most common color as background and treats whole rows and columns of ink as grid, which a tinted page around a white plot with a filled area defeats. **A false negative in our check**, to fix (judge the curve's own color, or the largest connected non-background shape). Filed.
## A real find by a leg

The Qwen loan leg found that after a `rate` adjust the exported loan explorer's state has `months` = 0, `paidOff` = false and a last balance of about 6e-9, though the engines agree (the record replays), so it is the example's own arithmetic. Filed as a leaf under `p6EXn9`.

## Where the docs misled or were missing (from the nine REPORT.md files)

1. `px`'s layout (above).
2. Which `DragPhase` sequence a plain click sends (`preview` then `commit`); the enum documents the names only. Two legs guessed and verified against the record.
3. The `--do` spelling of a drag: `pointer=move` after a `down`; `drag` is silently ignored. A silent no-op is the worse half.
4. What `fault` and `notice` text look like and that `name` is empty before a ROM loads (CHIP-8).
5. `wb_key.code` is a Carbon code while the README's key list is by `KeyboardEvent.code`.
6. The dish's sowing and seed fields have no adjust or Control, and the README's "not drawn" section covers only paints.
7. `--shown` prints to stderr.
8. The README's wording of `--record` undersells what a record holds.

Items 3 and 6 look like kit changes (a refusal for an unknown pointer verb; a README line); the rest are header and README text.

## The sandbox

All three Qwen legs ran under `blind-strict` to completion (exit 0), wrote their reports and passed their builds; none could reach the desktop or screen. A Sonnet leg's read of `/tmp/claude-501` was denied (Claude Code's own sandbox), and it worked around it by writing shots under the leg folder.

## Criteria

- `kNQ` met (above): no leg writes run memory, casts `run`, or duty-cycles pause; every record replays on tree and c.
- `yky` met (table).

# Stage 6 first slice: nine blind macOS legs

*2026-12-16, leaf `MkO9OY`. Design: [stage 6 native macOS](2026-12-15-stage-6-native-macos-design.md). Three tasks (photo filter, CHIP-8, reaction-diffusion), each by Haiku, Sonnet and Qwen (pi). Legs: `~/wb-trials/2026-12-16-a/`. Legs are named task-model below (P photo, C CHIP-8, R reaction; H, S, Q).*

## Needs Ben's eyes

1. **Should a `to:` Control be live in an exported app?** All six CHIP-8 and reaction legs needed it and none could get it properly. It was the design's "pick another way" item. Recommended: yes, as a logged run input (below).
2. **The Qwen legs ran unsandboxed on your desktop.** C-Q opened the app window several times, drove it with `osascript` and ran `screencapture -x`, which takes the whole screen. Files it may have written are still in `/tmp` (`screen.png`, `screen2.png`, `winR.png`, `win*.png`). They were not opened or deleted here.
3. **The `machine` apps with no Quit command** are the leg builds, most likely. The legs' `platform_macos.m` predates f8c677fb, whose own comment says the deadlocked app "answers no signal and no Command-Q"; C-Q ended its windowed runs with `kill`. A build from the current platform has Quit (Command-Q) in its menu. Not checked in a window here.

## Result

All nine legs built, ran headless and drew the right picture. Every record replays on `tree` and `c` except R-S's once a slider moves. No leg could change feed and kill through the export.

![photo](2026-12-16-macos-legs-photo.png) ![chip8](2026-12-16-macos-legs-chip8.png) ![reaction](2026-12-16-macos-legs-reaction.png)

*P-H, C-H and R-H shots, scaled down.*

## Metrics

Wall from `<leg>.run/wall.txt`; tokens from `node scripts/guide-trial/metrics.js <leg>.run/transcript.jsonl --json` (`inputTotal` counts cached and repeated context each turn); tool calls counted as distinct tool-call ids in the transcript (pi's `codemode` calls can hold several commands); `wb` calls from the same `metrics.js` (none: the folder has no `wb`); difficulty from `scripts/guide-trial/tally.sh <trial dir>`. "Check" is `check.sh` as run then, and "now" is `check.sh` with this leaf's fixes on a copy of the leg.

| Leg | Wall s | Tokens in | Tokens out | Tool calls | wb ok/err | Check | Now | Difficulty |
|---|---|---|---|---|---|---|---|---|
| P-H | 474 | 4.11M | 75.8k | 47 | 0/0 | 15/15 | 15/15 | 3 |
| P-S | 279 | 2.38M | 26.6k | 47 | 0/0 | 14/15 | 15/15 | 2 |
| P-Q | 570 | 3.11M | 31.6k | 47 | 0/0 | 15/15 | 15/15 | 2 |
| C-H | 776 | 10.08M | 122.0k | 81 | 0/0 | 12/14 | 13/13 | 4 |
| C-S | 244 | 1.69M | 31.4k | 29 | 0/0 | 12/14 | 13/13 | 2 |
| C-Q | 2097 | 16.26M | 196.2k | 125 | 0/0 | 12/14 | 13/13 | 3 |
| R-H | 263 | 2.78M | 48.6k | 42 | 0/0 | 14/15 | 16/16 | 4 |
| R-S | 258 | 1.89M | 27.3k | 34 | 0/0 | 12/15 | 15/16 | 3 |
| R-Q | 937 | 3.96M | 48.1k | 54 | 0/0 | 15/15 | 16/16 | 4 |

### Shots

Each app was rebuilt with its README's `cc` line in a copy and run `--headless --fast`: photo `--frames 60 --open sample.png --do 5:brightness=40 --do 8:contrast=-20 --do 10:gray=true`, CHIP-8 `--frames 180 --open sample.ch8`, reaction `--frames 600`, each with `--shot`.

| Leg | Picture |
|---|---|
| P-H, P-Q | Right: original and gray result side by side. |
| P-S | Right, with "Original", "Filtered" and the file name drawn with CoreText. |
| C-H, C-S | Right: the ball, registers, speed, hex pad or buttons. |
| C-Q | Screen right. Registers above 9 are labeled `V10` to `V14` then `VF`, where CHIP-8 says `VA` to `VF`. |
| R-H | Right: the dish alone. No feed, kill or presets (reported). |
| R-S | Right, at 2x, with working sliders and six presets (by the memory write below). |
| R-Q | Right, but the help text covers the top quarter of the dish. |

## The failed checks

| Failure | Legs | Verdict |
|---|---|---|
| CHIP-8 shot not 2:1 | C-H, C-S, C-Q | Checker wrong: the task asks for readouts, pause and speed beside the screen. It now looks for the Program's 64x32 screen at any whole scale and colors. |
| `main.c` writes key code | C-H, C-S, C-Q | Checker wrong: the speed setting has no Control in the app, so a key or a click is the only route. Bound keys never reach `main.c` anyway. Removed. |
| Photo aspect not 3:1 | P-S | Checker wrong: labels. It now looks for the original at its own size on the left. |
| Dish shot not square | R-S | Checker wrong: a control strip under the dish. It now looks for the dish at 1x to 4x. |
| Folder holds the Program's source | R-H | Checker wrong: `proof_1200.bench` is the leg's own run record, named as the README's `--replay <path>` line beside `<file>.bench` suggested. |
| Record does not replay | R-S | Leg wrong, for a platform reason. The checker's drag also landed on the FEED slider (a quarter across, three quarters down a 512x696 canvas), not on the dish; it now drags on the dish where it finds it. |

R-S stays failed: `main.c` searches the run's memory for the builder's bytes and writes feed, kill, speed and brush there. `--do 5:+ArrowUp` then `wb bench play --replay` diverges at T = 1 (`N005`) on `tree` and `c`; without input it replays. R-S said so in its source and report. The check now fails a `main.c` that casts `run` to bytes. No other leg writes run memory.

## Themes

Counts are legs that hit it, of those it could hit.

### 1. No way to set a `to:` value (6 of 6)

`speed` in CHIP-8 and `feed`, `kill`, `speed`, `brush` in the dish are not in the panel and have no setter. The README lists them as "not drawn"; four legs read that without learning that nothing else can set them either.

What each did:

| Leg | Workaround | Cost |
|---|---|---|
| C-H, C-Q | Pause on a duty cycle | Slower only; the timers stop with the Program |
| C-S | Duty cycle, and `machine_step` from `wb_macos_draw` for 2x and 4x | Steps the run from a seam; its records replayed here |
| R-S | Writes into run memory | Record does not replay |
| R-H, R-Q | None; told the person | The task's main feature is missing |

Options:

- **A. Say it better.** The README and header say "fixed for good at export: feed = 0.0545", with no setter. Cheap, and it would have saved the search, but enables nothing.
- **B. Change the Programs** to Event inputs with `shows:`, the README's advice. Works today, but each author pays for a platform limit, and a `to:` knob that writes back in the IDE cannot also be that input.
- **C. Export-time values** (`--set feed=0.03`). Picks a constant; no knob.
- **D. Make `to:` live as a logged input.** The panel draws the Control, a change is recorded the way `host.store` is (HOST.md: a `Value` input in the log), and every engine writes the builder field on replay. The page already treats such an edit on a frame or tick clock as "new builder value, state kept" (`[host.keep]`), so the meaning matches. Fields the build itself consumes (derived values) cannot be written this way; they stay omitted with that reason.
- **E. A setter outside the record** (`<p>_set_feed`). It is R-S's hack with an API: replay breaks. Rejected.

**Recommend D, with A now.** It is what the task, the IDE and six legs mean by the knob. It changes the record format, so it wants its own design leaf, a dogfood with a non-game reader (the dish) and the dual review. Pick B if `to:` should mean "editing the source" and nothing else.

### 2. What gives and state fields mean (9 of 9)

`photo.h` says only the Program's `///` comments "above" say which state fields are working storage; there are none. Legs found by running: that Pause toggles, what Step does while running, that a ROM load clears pause and Reset does not (all CHIP-8), what `paints` takes and its four phases (all reaction), what `a`, `b`, `at`, `phase` and `said` are (all photo). 8 of 9 read the generated `.c` for this or theme 3 (C-Q probed with harnesses instead).

- Emit `///` comments from State fields, inputs and their records into the header, and write them in the examples. **Recommended:** the source already has a place for this.
- Change the header's sentence when there are no comments, so it does not point at nothing. **Recommended**, same change.
- Generate prose from the step function. Rejected: unreliable.
- Ship the `.bench` in the folder. Rejected: it undoes the export's premise and the harness's blind rule.

### 3. Data layouts (6 of 9)

`px` is RGBA (all reaction), `pixels` is row-major 64 wide (C-H), `paints` is in cells (all reaction), `original` and `shown` are RGBA rows (P-H, P-Q).

- A picture type the export knows (`GfzvOP`, candidate E), so the header can say "RGBA, width by height" and the platform can draw it. Right in the long run.
- `///` on the field (theme 2). **Recommended now.**
- `wb_macos.h` helpers: `wb_canvas_blit(canvas, x, y, k, rgba, w, h)` and `wb_canvas_fill`. Every leg wrote one, and P-Q's first copy sheared every row. **Recommended**: small, and it serves any picture.

### 4. No text on the canvas (6 of 9)

C-H, C-S, C-Q, R-S and R-Q each hand-wrote a bitmap font; P-S used CoreText. Readouts, messages and labels were all asked for or needed.

- `wb_canvas_text` in the platform (CoreText behind it). **Recommended.**
- A readout area in the panel fed by the Program's `text` or named state fields: no C at all, and the better end state. File with `GfzvOP`.
- Leave it to `main.c`: five fonts from nine legs says no.

### 5. The photo working copy, save name and save limit (3 of 3)

The preview is 480 pixels on its long side, and Save writes `<name>-edited.<ext>` (numbered on repeats). Nothing says either; legs measured. These are the Program's own, so theme 2's comments cover them.

A real defect: a 48-megapixel picture previews, then Save refuses it with "This picture could not be opened here". Reproduced on P-S's build with an 8000x6000 PNG (`--headless --fast --frames 600 --open big.png --do 100:save --saves out`: nothing written). The message is wrong for a picture on screen. **Recommend** a save-specific message in the photo filter and the limit in `wb.h`'s comment.

### 6. Proving it headless

- **No pointer in `--do`** (all reaction legs). R-H and R-S compiled harnesses around `main.c`; R-Q proved painting only by a key, not its pointer code. Already filed as `tO66Ui`. **Recommend** doing it.
- **No `wb` in the folder** (P-H, P-S, C-S, R-H, R-S say they could not or did not replay). A real user has `wb`; the harness leg does not. Options: a `--replay` flag on the app itself (C engine only, but self-contained), or give the leg a `wb`. **Recommend** leaving it: the checker replays.
- `--shot` is the canvas, not the window (C-Q), so a leg that draws little sees little; one README line.

### 7. What a seam may do (C-S, C-H)

`wb_macos.h` says seams read and give. It does not say whether one may call `<p>_step`; C-S did for 2x and 4x, outside `--frames` and the panel's after-step refresh. **Recommend** saying no in `wb_macos.h` once theme 1 gives speed a proper route; do not forbid it before then.

### 8. Docs that were there and missed

C-Q said the README never says the folder builds without `main.c`, and that nothing says which keys reach `wb_macos_key`. The README says both. No change. C-H and C-Q typed `kVK_` numbers by hand; `wb_key.character` was there.

## What would change

| Change | Where | Themes |
|---|---|---|
| `to:` live as a logged input (design leaf first) | export, record, engines, panel | 1 |
| Say the fixed values and "no setter" | export README and header | 1 |
| `///` into the header; fix the dangling sentence; comment the examples | `bench-export` header, `examples/` | 2, 3, 5 |
| `wb_canvas_blit`, `_fill`, `_text` | `wb_macos.h` and the platform | 3, 4 |
| `--do <n>:pointer=…` | platform (`tO66Ui`) | 6 |
| Save-specific error past 128 MiB | photo filter, `wb.h` comment | 5 |

The changes to themes 1 and 2 are large enough to rerun the CHIP-8 and reaction legs.

## Harness changes made with this doc

- `run.sh` ends every process left with its cwd in the leg folder; `LEG-NOTE-macos.md` asks for no window, no screen capture and nothing left running. The note does not bind an unsandboxed Qwen leg.
- `check-macos.js` looks for the task's picture inside the leg's layout (`native/find.js`); drops the key-code step; fails a cast of `run` to bytes; drags on the found dish. The dish picture need match only 75% of sampled pixels, so R-Q's help text (a fifth of the dish) passes, as it did before.
- `hidden.js` does not count a run record as source.

## Qwen legs

| Leg | Verdict | Evidence |
|---|---|---|
| P-Q | Pass | 15/15; saved file gray and full size at 24 megapixels by its own pixel checks. |
| C-Q | Mixed | Right screen and replaying record, but 2097 s and 16.3M tokens in, windowed runs and screen captures, speed only slows, `V10`-`V14` labels. |
| R-Q | Mixed | 16/16, but the help text covers the dish, debug hooks (`DISH_DEBUG`, `DISH_HUDTEST`) left in, and pointer painting never proven by the leg. |

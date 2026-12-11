# Stage 2 dogfood: files, the date, kept values and saving (2026-12-10)

Leaf `TLEmW5`. Sixteen blind legs: `csv`, `habit`, `photo` and `chip8`, each on Haiku, Sonnet, DeepSeek v4.1 Flash (OpenCode) and Qwen4 35B-A3B (pi). Each was told only "Make a <thing> using bensyverson/wb" and given the assembled tree.

## How it was run

- `scripts/guide-trial/` arm A (`setup.sh`, `run.sh`, `check.sh`, `tally.sh`), `WB_TRIAL_DIR=~/wb-trials/2026-12-10-host`. `wb`, core and guide pinned at e5875165, which has `guide/topics/host.md` (written that day, before the legs).
- The Qwen legs ran side by side on one local server, so their wall times are not comparable with earlier trials. The blind judge (`judge.sh`) was not run.
- Pages were then driven by hand: a sample file dropped on each page in headless WebKit (`sleepy`), and the habit pages run twice under `wb run --store` with a later `--now`.

## Metrics

`scripts/guide-trial/tally.sh ~/wb-trials/2026-12-10-host`. `in` counts cached input on every turn.

| Leg | Checks | Wall s | Difficulty | In | Out | `wb` errored / ok |
|---|---|---|---|---|---|---|
| csv sonnet | 5/5 | 230 | 3 | 2.22 M | 28 k | 4 / 13 |
| csv haiku | 5/5 | 633 | 4 | 8.56 M | 128 k | 1 / 38 |
| csv deepseek | 7/7 | 562 | 3 | 10.30 M | 65 k | 4 / 30 |
| csv qwen | 5/5 | 474 | 2 | 1.22 M | 28 k | 2 / 8 |
| habit sonnet | 5/5 | 126 | 2 | 1.04 M | 17 k | 3 / 10 |
| habit haiku | 5/5 | 255 | 3 | 2.46 M | 53 k | 0 / 14 |
| habit deepseek | 5/5 | 356 | 3 | 4.86 M | 41 k | 2 / 34 |
| habit qwen | 5/5 | 853 | 3 | 5.55 M | 46 k | 12 / 31 |
| photo sonnet | 5/5 | 2005 | 4 | 3.72 M | 53 k | 4 / 18 |
| photo haiku | 5/5 | 1647 | 4 | 19.02 M | 171 k | 0 / 5 |
| photo deepseek | timed out | 2700 | none | 83.32 M | 197 k | 2 / 186 |
| photo qwen | 5/5 | 2086 | 4 | 23.73 M | 122 k | 3 / 122 |
| chip8 sonnet | 5/5 | 334 | 2 | 1.75 M | 30 k | 1 / 14 |
| chip8 haiku | 5/5 | 552 | 3 | 5.82 M | 123 k | 0 / 20 |
| chip8 deepseek | 5/5 | 704 | 4 | 21.14 M | 76 k | 7 / 51 |
| chip8 qwen | 5/5 | 1219 | 4 | 10.12 M | 79 k | 0 / 36 |

The mechanical checks say the Program checks and the page loads with a clean console. They do not say the page does the task.

## What the pages do

- **CSV (4/4 work).** All four load a 3,000-row file, page through it and summarize the number columns, and all four say what is wrong with a short row.
- **Habit (4/4 keep values).** An added habit is still there when reopened with the next day's `--now`, and the week moves on.
- **Photo (4/4 show a small PNG).** Only `photo-sonnet` reads a JPEG: it wrote a decoder in Bench. On a 2400 by 1600 PNG, `photo-haiku` and `photo-qwen` load within a few seconds (Qwen's filters and saves a smaller working copy), and `photo-sonnet` stops for good: `N015`, step budget, in its own `readSlice` (`wb run`, 6db986d9). Its clock froze on the page with no message, which is finding 5.
- **CHIP-8 (2/4 run a dropped ROM at once).** `chip8-sonnet` and `chip8-qwen` do. `chip8-haiku` runs on an audio clock, so nothing moves before a click. `chip8-deepseek` loads the ROM paused.

## Behaviors wanted, and options

Per [dogfooding.md](dogfooding.md): a guess is friction in our context, not a spec.

### 1. A person's own photo in, and the result out, at its own size

Every photo leg rated it 4 or ran out of time. Most photos are JPEG and several megapixels; `png.encode` cannot be sliced, so a large result cannot be saved by the kit, and two legs wrote their own PNG writers. `bench/HOST.md` cut `Decode`, `Encode` and `Picture` to stage 6 to "wait for the photo-filter dogfood": this is it.

| Option | Covers | Cost |
|---|---|---|
| a. The host decodes and encodes (`Decode`, `Encode`, `Picture`), pulled forward | JPEG and every browser format, size, time | the host contract's stage 6 leaf; headless needs a decoder of its own |
| b. A sliced `png.encode` beside the sliced decode | large PNG save | small; no JPEG |
| c. A JPEG reader as a kit package in Bench (`photo-sonnet`'s is a start) | JPEG, all targets | a codec to own; still slow |
| d. Say in `host.md` what size is too large | nothing new, stops the guessing | one line |

**Recommendation:** d now, a next. b only if C and device targets need to write PNGs soon.

### 2. A large file read without hitting a budget

`csv.parse` on the whole file exhausts a step's cells between about 1.4 and 2.7 MB (`csv-sonnet`) or about 30,000 rows (`csv-haiku`); both sliced the file themselves. `png` has `begin`, `advance`, `isDone`; `csv` and `json` do not.

**Recommendation:** a sliced `csv` reader of the same shape, and the ceiling stated in `host.md` until then.

> **Correction (session 92, 2026-12-10):** `csv` did have a sliced reader (`begin`, `next`, `isDone`, `progress`) at the legs' pin; `host.md` listed only `parse` and `write`, and the tree ships no package README, so no leg could see it. `host.md` now names it and the ceilings: about 2 MB for `parse`, about 5 MB for a `Reader` stepped once per call.

### 3. The kit's packages are readable from the shipped tree

`png`, `csv`, `date` and `json` signatures are one line each in `host.md`; legs probed with `wb bench run` and `wb bench at`, and misread `weekdayName` and `Table`. Options: package READMEs in the tree, a `wb help package <name>` printed from the doc comments (cannot go stale), or more of `host.md` (already over budget).

**Recommendation:** `wb help package <name>`.

### 4. A script can drive every Control

- A `.record` Control with no fields (a plain button) has no `control` spelling: `U008`. Hit on all four models.
- A record field named `name`, `index` or `press` collides with `control`'s own arguments.
- `action name=` reports `ok` and does nothing (`photo-qwen`, not verified).
- A step slower than the script's wait leaves the clock stopped with every later line `ok` (`photo-qwen`, not verified; it may be the trap below).

### 5. A trap is seen where it happens

A trap in `step` was silent in `wb run` and on a Program's page (three legs). Fixed that day (6db986d9, `IYD9KJ`). Still open: a Program that opens no run answers `ok` to every `wait` (`rB0VT2`); a view's trap prints Rust debug text (`xCyZ7k`); a run's trap names no line (`7vNjIV`).

### 6. A small screen drawn large

A 64 by 32 `image()` is drawn 64 CSS pixels wide, with no size attribute. Legs wrapped it in a CSS transform or redrew it as `.svg` in a framed view. Parked as backlog "scaling and placing an image node": the CHIP-8 legs are the case that un-parks it.

### Smaller

- "Click to start" covers any page whose Controls take keys, sound or not.
- The guide's "Done when" wants a Quick Start and a book offer; it fits a page with preset data, not one that starts empty or a one-file request (five legs).
- `[T max n]`: the result of `filter`, `slice` or `List(n, f)` has no `max` and is refused (A007) on the way back (two legs).
- No case conversion, so a case-blind filter is hand-written (two legs).
- `int(<f64>)` traps on a fraction; the guide does not say `floor` first (two legs).
- `wb run`: `shot` writes beside the working folder despite `--out`; `--book` waits on stdin without `< /dev/null`.

## Limits of this run

- `host.md`'s two checked examples (a CSV opened and saved; a kept list of days) sit close to the `csv` and `habit` tasks, so `photo` and `chip8` are the stronger test of the page.
- The sample ROM draws one digit and waits for a key; no leg's CHIP-8 core was run against a conformance ROM.
- Nothing was timed on the M1 Air, and the large-picture loads were not timed closer than a few seconds.

> **Added (Ben, M1 Air, Safari, 2026-12-10):** on the published pages, CHIP-8 kept full speed (a test ROM's 10 screen crossings took 10.7 s by stopwatch, the headless figure) and moved smoothly; the CSV explorer loaded and sorted 3,000 and 20,000 rows "more or less instant", filter typing lagged 0.1 s or less; a habit added on the other Mac showed at once. The photo filter was not tried.

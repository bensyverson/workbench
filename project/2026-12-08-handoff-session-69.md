# Handoff: session 69 (2026-12-08)

Start with `job orient`, then this doc. It is current only if nothing was committed after the commit that adds it.

## Headline

Arm A of the guide trial was read and turned into fixes across the guide, the checker, the CLI and the page; a second run (arm A again and arm B, dream code first) is mostly done on the fixed guide; Ben ruled on the book; an environment vision is written for him. Seven agents landed, all on `main`, 89605799..2aa66114. **None of it is reviewed: review it first** (below).

## What landed

| Commit | What |
|---|---|
| 89605799 | [arm A findings](2026-12-08-guide-trial-arm-a-findings.md), 13 leaves under `16Hu0V` |
| 33c184ac | wb-ui: target bounds hold an int's width, only a `.number` Control rounds, W007 for an `at` inside a lifted element (PycsBG, kgaLOW, JT8iIh, 58T7Gs) |
| a5a1c971 | the guide fixed from arm A: install on PATH, `topics/simulation.md` (plot, button with `shows:`, drag to set), the hold pad and noise in audio.md, Color, int width, log details; Clock gains audio; Cap/Join members |
| 47abcc0c | six diagnostics (E008 quotes the author's lines, A063 cascade, `label: &x`, A085 by type, one A034 per let, A002 braces) and four CLI outputs (package paths in findings, `wb preview` summary and `--markup`, page title, `reference/` citations) |
| 6f447a54 | the page: no false placeholder E005, findings printed to the console (`Request::Console`), `Severity::Note` with WB007 a note; the trial runner's OS sandbox, `ARM=a\|b`, `judge.sh`; [the book design](2026-12-08-book-design.md) |
| c3644700 | `wb help` (pages and a 218-code catalog, both drift-tested), the core embedded in `wb` (no `--wasm`), boot.js inflates a gzipped core, preview's layout problems are notes; [the environment vision](2026-12-08-environment-vision.md); Ben's book rulings |
| 2aa66114 | wb-run: replay after a rebuild, the heartbeat across short calls (+0.5 ns per bare interpreter tick), the slow probe on the interpreter, `wb bench play` caps and notes |

## Rulings (Ben, this session)

- **The book** ([design](2026-12-08-book-design.md), "Ben's rulings"): Shape A, Markdown, which must be able to hold interactive components; the URL link spelling `wb:<verb>?k=v`; first visit opens the Quick Start in a **Book tab separate from the file browser**, and a book `.md` opened from the file browser is a plain text editor; a missing Quick Start is a `wb check` warning; maths and live figures are parked as **fast-follows** ("the little interactive visualization inline in the book" is one of the magic things in Manuel's books).
- **Artifacts are capped at 16 MiB**; a page is 9.95 MB, so the core goes into the page gzipped (`f4Up83`).

## Decisions made by the main thread (for Ben to check)

- **Our own deflate writer, not a crate**, for the gzipped core (zero-crates policy). `miniz_oxide` would make the page about 0.6 MB smaller and needs Ben's yes. Pick the crate if page weight matters more than the rule.
- **The start.md code list stays until the trial is read**; then it is replaced by `wb help <code>` (help69's exact line is in `vVX6Pa`'s close and below).
- **`9IeLWn` (an unhashed package) is held** until the sandboxed rerun shows whether it recurs. Note: drums-qwen (arm A) computed the hash itself with python.
- **Trial harness change mid-run**: Claude legs deny `open`/`xdg-open` from 08:46 on, after three drums legs opened their pages on Ben's screen (the guide tells a shell agent to). A Qwen leg still can.
- Agents' decisions are in their commit bodies (W009 docs corrected to match `check_bind`; no warning for an unbounded input on a width-bounded target; W007 rather than recursive lifting; replay logs post-rebuild inputs unjudged; examples/slow kept on the interpreter by comparing a Param).

## For Ben

1. **The environment vision's three forks** ([the doc](2026-12-08-environment-vision.md), "For Ben"): paint layers over the textarea vs our own editor; how quiet the margin is by default; whether "keep this as a test" is v1. Ben liked item 4 (every literal is a control); the main thread's notes on it: start with ranged places only, drive `param`s live, and say plainly that a literal edit restarts a running program.
2. **`label: &x`**: should a label before an inout argument ever be legal? Noted on `8Nsqmz`.
3. **The heartbeat's cost**: a bare interpreter tick went 1.11 to about 1.65 ns. Only the interpreter fallback pays per tick; measure a real workload on the M1 if it matters.

## Ben's answers after wrap-up (2026-12-08)

- **The environment vision:** paint layers over the current editor (yes); the margin of values on in the caret's function only (the recommendation); "keep this as a test" was explained (a session's log saved as a package test with pinned values; replay on each edit; a failure opens paused at the first difference) and proposed as a fast-follow to v1 after the position query and fix-its: not yet ruled.
- **`label: &x`:** stays refused. Ben is open to labeled function arguments (Swift); if they come, revisit this with them. Functions take arguments by position only (`[settle.construct]`), and labels exist only on construction and builder steps, which take no `inout`. Reopen only if functions gain labels.
- **The heartbeat's cost:** accepted (a watchdog restart mid-recovery loses work; the live run is compiled).
- **Qwen, read early:** every check passed in both new runs; arm B was faster with half the guesses (102 to 219 s, 7 to 10 guesses, against 246 to 264 s and 12 to 16). Guide gaps it named: a plot computed once from parameters (not a scrolling history), axes and ticks, a fading trail, the A056 tip omitting the typed `let`, A003 (a frame and a constant of one name) not in the first diagnostics, and the pendulum recipe's lifted `r: 14.0` read as frame units (say that `at:` makes it pixels).

- **Trial metrics (Ben):** every leg from now on tracks input tokens (total, plus the final context), thinking + output tokens, and `wb` calls with and without errors, alongside wall time; the goal is to drive all of them down. Filed under `16Hu0V`; build it before reading the trial, and backfill the three 2026-12-08 runs.

## Review first

**89605799..2aa66114 is unreviewed** (about seven code commits, well past 1,500 lines). Highest stakes: the wire change in 6f447a54 (`Request::Console` = 27, `severity::NOTE` = 2, `Severity::Note` in wb-base, all additive), the replay's unjudged inputs in 2aa66114 (does a forged record get through?), the heartbeat's thread-local, and `wb-cli/build.rs` (which core a debug vs release `wb` embeds). One reviewer per surface: (a) checker and parser, 47abcc0c; (b) CLI, help and bundle, 47abcc0c + c3644700; (c) page and ABI, 6f447a54; (d) wb-ui 33c184ac; (e) wb-run and bench-rt, 2aa66114. Then label the leaves `reviewed`.

## In flight at handoff

- **The guide trial, session 69** (`~/wb-trials/2026-12-08-a/` and `-b/`; driver `/private/tmp/claude-501/s/719648735126/scratchpad/s69-trial.sh`, logs `s69-trial-<model>.log` beside it). Haiku, Sonnet and Qwen finished all six legs each; **DeepSeek's queue was still running** (arm A epidemic at 09:05; four legs after it, about 15 minutes each). If it died, run the missing legs with `ARM=<a|b> scripts/guide-trial/setup.sh <task> deepseek` then `run.sh`. Then:
  1. `scripts/guide-trial/check.sh <leg>` for each leg without a `check.txt` (18 are checked: all 5/5 except arm A epidemic-haiku and pendulum-haiku, 4/5 only because Haiku worked in `$TMPDIR`, which the sandbox lets it write, and left only `page.html` in the leg; its Bench is embedded in the page). **Fix the sandbox settings to deny `$TMPDIR` writes, or let check.sh read the Bench out of `page.html`.**
  2. `scripts/guide-trial/judge.sh ~/wb-trials/2026-12-08-a ~/wb-trials/2026-12-08-b`, then `tally.sh` over both.
  3. Read every REPORT.md (Haiku first) and arm B's "What the migration changed" as design research; findings in a dated doc; the verdict decides whether guide/start.md teaches examples first (`NN5lWK`).
  - Already seen: **drums-qwen's sequencer plays 4× fast** (its own bug: a step is `60 * rate / (bpm * 16)`, a sixteenth of a beat, not a quarter). No check catches "the beat is wrong": a finding for `QhbqGq` (`wb run` could report tempo or step timing) and for the guide's audio page.
- **The guide edits held for the trial** (apply after reading it): replace start.md's "The diagnostics you meet first" section with `## A finding's code` / "Each finding prints a tip. `wb help <code>` explains any code (A056, E001, K006, W007): what it means, its usual cause and the fix."; add `wb help topics` to the Help line; drop `--wasm` from shell.md's bundle line and Install ("a release will embed the core" is now true); add `wb help` to SKILL.md. The first read is at about 7,990 of the test's 8,000 estimated tokens.

## Next, in order

1. Review 89605799..2aa66114 (above).
2. The trial metrics leaf, then finish and read the trial with them; the guide edits above.
3. `f4Up83`: the Rust deflate writer in wb-bundle (and wb-core's in-page download), then one 12 MiB tripwire for both core profiles.
4. The environment vision's first two items as `wb` verbs: the position query ("what is here": type, range, unit, doc, definition) and fix-its in place. A leaf to file once Ben answers the forks.
5. The book build (`AdtNby`, `ypfWEI`, unblocked by `8CrETp` closing), with the dogfood plan in the design.
6. A guide gap help69 found: a binary-only install has no `guide/skeleton/`; `wb help skeleton` or `wb new`.
7. `8olMPy` (reference noise; 21 links in the assembled reference point outside the tree), `7vHb3g` (framed view stretched), `9IeLWn`.

## Open

- **Prerelease at wrap-up** (`npm run test:prerelease` at 2aa66114, under the running trial): test:kit 5,270 (5,243 pass, 27 skipped, 0 fail); prerelease JS 710 (710 pass, 0 fail; the slow probe runs again, Gul247); the Rust prerelease-ignored tests 37 pass, 0 fail.
- **Hook timing**: `cargo test` ran 46 to 68 s per commit this session under the load of 3 to 5 agents and the trial; still over the 30 s budget at load.

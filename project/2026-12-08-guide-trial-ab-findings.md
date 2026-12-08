# Guide trial, arms A and B: findings (2026-12-08)

> **Corrected (2026-12-08, guide70):** the restart trap was not only worded badly, it was false. Since `b80a71b5` (TLXWIk, 2026-12-07) an edit of the Program text keeps a clocked run's state (`.tick`, `.frame`, `.audio`) when the State record's type is unchanged (`wb-run/src/run/epoch.rs` `keep_state_of`); only a `.demand` run runs `init` again. So the legs that emptied their Programs to dodge a restart were dodging nothing. Also wrong below: the proposed fix "`param` on a builder step" — a `param(...)` written on a builder field is a build-time literal, not a live param (only top-level ones are; `bench-ir` `Program::params`), and a Program page draws no param sliders (only a workbench page does). The guide's fix now says: keep every word in the Program and read it from `p`; a clicked grid is a copy in State written back; a restart is right for `.demand`.

The second guide trial: the same three tasks (`drums`, `epidemic`, `pendulum`) on four models (Haiku, Sonnet, DeepSeek v4.1 in OpenCode, Qwen4 in pi), in two arms, on the guide fixed after [arm A's first run](2026-12-08-guide-trial-arm-a-findings.md). **Arm A** reads the guide first. **Arm B** first dreams the language as a JavaScript fluent builder in `dream/`, then reads the guide and migrates to Bench. The question (job leaf `NN5lWK`): does dream code first beat help up front, and so should `guide/start.md` teach examples first?

Legs: `~/wb-trials/2026-12-08-a/<task>-<model>/` and `~/wb-trials/2026-12-08-b/…`, run records in `<leg>.run/`. Numbers come from `scripts/guide-trial/tally.sh ~/wb-trials/2026-12-08-a ~/wb-trials/2026-12-08-b`; the means and paired differences below are that table averaged with `awk`. Gap counts come from reading all 24 `REPORT.md` files, checked with `grep -il <term> ~/wb-trials/2026-12-08-[ab]/*/REPORT.md`. Read as design research ([dogfooding](dogfooding.md)): a leg's guess is friction in our context, not a spec.

**Short answer.** Arm B wrote better languages by a small margin that may be noise. Most of the gain is in one task, `drums`, and it has one cause: a guide trap pushed three arm A legs to empty their Program of drum words. Dreaming first set the words before the warning was read. The cheap move is to fix that trap and teach "write the Program first" in `start.md`. A JavaScript dream phase is not needed for that.

## Numbers

Every leg built a page that checks and loads clean. Two arm A Haiku legs show 4/5 only because their `check.txt` predates source recovery (see Harness). n = 3 legs per cell (one per task).

| Arm | Model | Wall (s) | GUESS lines | Judge (mean of READS, WORDS, LEARN) | Input tokens | Output tokens | wb errors |
|---|---|---|---|---|---|---|---|
| A | Haiku | 172 | 8.7 | 3.33 | 1.26M | 36.0k | 5/26 (19%) |
| B | Haiku | 195 | 9.3 | 3.22 | 1.64M | 41.3k | 3/29 (10%) |
| A | Sonnet | 88 | 8.0 | 4.44 | 0.88M | 11.4k | 3/23 (13%) |
| B | Sonnet | 149 | 12.3 | 4.44 | 1.01M | 19.5k | 5/21 (24%) |
| A | DeepSeek | 770 | 11.3 | 3.33 | 5.33M | 48.2k | 5/81 (6%) |
| B | DeepSeek | 1,069 | 19.0 | 4.67 | 8.91M | 76.1k | 12/81 (15%) |
| A | Qwen | 257 | 13.3 | 3.22 | 1.73M | 28.7k | 3/51 (6%) |
| B | Qwen | 173 | 8.3 | 4.33 | 0.78M | 18.1k | 7/30 (23%) |
| **A** | all | 322 | 10.3 | **3.58** (R 3.92, W 3.67, L 3.17) | 2.30M | 31.1k | 16/181 (9%) |
| **B** | all | 396 | 12.2 | **4.17** (R 4.33, W 4.25, L 3.92) | 3.08M | 38.7k | 27/161 (17%) |

Judge by task (mean of the three scores): `drums` A 2.50, B 3.83; `epidemic` A 4.58, B 4.75; `pendulum` A 3.67, B 3.92. Leaving `drums` out, A 4.12 and B 4.33.

Paired by task and model, B scored higher in 7 of 12 pairs, the same in 3 and lower in 2 (sonnet-drums 5.00 to 4.00, haiku-pendulum 4.00 to 3.00). A sign test on 7 against 2 gives p of about 0.18. The two large gains are qwen-drums (+3.33) and deepseek-drums (+2.67). Each is one design choice, a bare Program or a full one (next section).

What is noise and what is not:
- **Judge.** The +0.6 mean gain is not shown to be real at n = 3, and one Sonnet judge call per leg is a noisy reading. The `drums` gap is real in the text, but it comes from one guide trap that a fix could remove.
- **Wall, tokens, wb errors.** No arm effect. Without DeepSeek, mean wall is 172 s in both arms. Input is 1.29M (A) against 1.14M (B), and output 25.4k against 26.3k. DeepSeek's B means rest on one leg (drums-deepseek B: 1,519 s, 17.8M in, 104k out). Arm B's higher wb error rate comes from two legs (pendulum-qwen B 6 errors, drums-deepseek B 8). Sonnet got slower in B (88 to 149 s, output about 1.7 times), Qwen faster (257 to 173 s, output 0.6 times). These are opposite moves, n = 3 each, and the harnesses differ, so neither is a finding.
- **GUESS lines.** 10.3 against 12.2. pendulum-deepseek B alone wrote 30. Within noise.
- **Difficulty** (self-rated): 2.8 against 2.9. No difference.
- **Arm B's wall includes the dream phase**, which was not split out. So B reached the same finish in the same time with an extra writing step for every model but DeepSeek.

**Did B legs read `./wb` before `dream/`?** No. In all 12 arm B transcripts the four or so `dream/` files come before the first read of any `wb/` file. Two legs listed the folder's names first (`ls wb` in drums-deepseek and epidemic-qwen) and read nothing in it. The order was read from the tool calls in each `transcript.jsonl` with a throwaway parser, not a repo script.

## The verdict on A against B

**B is a little better at the language, and no worse at anything else. The mechanism is narrow, and the guide can capture it without a dream phase.** Confidence: low to moderate.

Why B won where it won. The dream fixes the Program's words before the leg meets the machinery. In `drums`, arm A's DeepSeek, Qwen and Haiku legs read traps.md's "Every edit starts the run over" and moved the pattern, the tempo and the volume into run state. Their Programs became `Drums().title(…).rate(44100)` (judge 2.00, 1.33, 1.67: "the drum words … never reach the Program surface"). Arm B's DeepSeek, Qwen and Sonnet kept `.voice`, `.track`, `.hit` and `.tempo(param(…))`, because the dream had already put them there. Elsewhere the effect is small. pendulum-deepseek B (`.arm(Arm().long(1.35).mass(1.2))`) and pendulum-sonnet B (`.hang(length:, mass:, angle:)`) shaped repeated parts where arm A's pendulums wrote flat setter lists (`.length1 .length2 .mass1 …`). Epidemic Programs read the same in both arms.

Where B did not help. Haiku emptied its drums Program in **both** arms: drums-haiku B dreamed `.track(kit.get('kick'), [0, 4, 8, 12])` and `.tempo(110)`, then dropped them in the migration ("A literal in the Program would restart the run on every tap, so the grid had to be state"). Dreaming does not protect a leg from a guide line that tells it to move the words out. haiku-pendulum B lost a point because it delivered one file, so the judge read State and `step` as part of the Program.

What B costs. One more writing step (about 3,700 lines of dream JavaScript over 12 legs), and a risk that the leg takes the dream for the spec. Five B legs concluded "Bench has no user lambdas in a Program", though Bench allows a function-typed builder field (drums-sonnet B used `.feel((voice, s, d) => …)`).

**Recommendation for `NN5lWK`.** Teach examples first. Then the ruling is cheap and testable:
1. Open `guide/start.md` with one finished Program in domain words, and say "write the Program a person would type first, then the package that runs it". That is the dream step in Bench, with no JavaScript.
2. Fix the restart trap (gap 1 below), which caused most of arm A's loss.
3. Keep help up front otherwise. Arm B gave no gain in time or tokens.

**What would change this.** Rerun arm A on `drums` and one new task after 1 and 2, n of at least 6 per cell. If arm A's drums Programs keep their words, B's edge is explained and `start.md` needs no dream step. If B still leads by 0.5 or more on tasks the trap does not touch, add an explicit "sketch your Programs first" step to `SKILL.md`. If a B leg's dream keeps misleading its Bench (a lambda it thinks it cannot have), weigh that cost against the gain.

## Guide gaps, ranked by legs

Each fix is an option, not a ruling. "Recurs" or "new" compares with the arm A findings.

1. **The restart trap empties Programs** (new; 16 legs reasoned about it; 5 lost domain words for it). All 8 `drums` legs designed around it. Four emptied the Program (drums-deepseek A, drums-qwen A, drums-haiku A and B); pendulum-qwen A cut its `damping`, `lift`, `mass` and `gravity` steps ("every `to:` literal … is a place a stray edit restarts the run"); pendulum-haiku B notes a rod-length slider resets the swing. Six `epidemic` legs had to work out that the restart is what a curve computed in `init` wants; three say the trap reads as a hazard (epidemic-qwen A: "for a plot of a deterministic curve the restart is the feature; for sound it is the bug"). The line, traps.md: "Fix: a value that changes while sound plays or a simulation runs is an Event input played by a Control (no `to:`) or a top-level `param`, not a literal." The weaker legs took the event input, because no page shows the `param` route on a builder step. drums-haiku B: "I could not find how a top-level `param` reaches `step` as an input." The legs that found it (drums-deepseek B, drums-sonnet B) wrote `.tempo(param(112.0, in: 40...240))` on a `Param<f64>` field and kept their words. `param(…)` in a Program appears only in gpu.md and composing.md. Options: (a) rewrite the trap's fix to lead with `.<step>(param(<v>, in: <lo>...<hi>))` and say "keep the words in the Program"; (b) add "when the restart is right" (a whole curve computed in `init`); (c) a sequencer recipe: seed in the Program, a live copy in State, an action that writes edits back (drums-sonnet B built this); (d) a check-time note when a builder has no domain steps; (e) a kit change so an edit to a list literal can patch a run without `init` (design).
2. **The core's path** (recurs, item 1 of arm A; 19 legs). Pages still say "use the `<core.wasm>` you were given" and name no path. The newer `wb` given to four DeepSeek legs embeds the core and says `--wasm` is optional, so the guide and that `wb` disagree. Fix: `anSWom` (wb embeds its core) and drop `--wasm` from the loop. Meanwhile: "it is `bin/core.wasm` beside `wb`, or none with a newer `wb`".
3. **A fading trail** (new; all 8 `pendulum` legs; Qwen named it first). No page shows a fade. Legs found `opacity` or `.rgb(a:)` by grep, then hit A056 and A057 on the computed value. pendulum-deepseek B: "That is the one drawing idea this task is *about*, and it is left to the reader." Option: a `trail` recipe (a capped `[vec2]` in State, one `.line` per segment, a typed ranged `let` for the alpha).
4. **Log `"T"` is a fraction** (recurs, item 11; 10 legs). testing.md says `"1"` and `"1/4"`; legs still wrote `"0.1"`. The message is clear, so each cost one round. Options: say "a fraction such as `"1/10"`, not a decimal" where the skeleton's log is shown; or accept decimals (design).
5. **A plot is a curve computed once, with axes** (recurs in part, item 2; axes 7 legs, curve computed once 6 of 8 `epidemic` legs; Qwen named both). The new plot recipe is a rolling history on a ticking clock. Every epidemic leg computed the whole run in `init`, then placed ticks, labels and a legend by hand. epidemic-sonnet B: "A recipe for 'plot a model's full trajectory from its parameters' would have saved me some doubt." Options: a second plot recipe (`.demand`, whole run in `init`, axis and legend); a kit `axis` helper (design).
6. **One file with no package** (new; the 5 legs that delivered one file, all Haiku). start.md's shape and the snippets say `export builder`, which A054 refuses outside a package. pendulum-haiku B: "no page says that a single-file Program with its own builder is the normal shape." Options: say in start.md that one file works, with `pub`; or point A054's tip at that line. Also weigh whether one file should be allowed at all: the judge marks it down, because the Program file then shows the machinery.
7. **No way to see the page** (new as a gap; 9 legs name it, 5 hit the blocked `open`). `wb preview --png` draws panels only, so a view (the plot, the pendulum) is never seen. Option: `wb preview --png` for views (headless render); this is a CLI design question.
8. **A sequencer: edit a grid while the loop plays** (new; 5 legs). drums-qwen B: "the sequencer pattern, the single most common workbench shape, has no recipe." Same fix as 1(c).
9. **Two drags, and fields of your own in a drag record** (new; two drags 5 `pendulum` legs, own fields 2). Nothing says whether two drag inputs in one view are fine or in what order they land, nor that a field the kit does not fill keeps its literal (`Grab(bob: 2)`). Option: one sentence in `[drag.record]` and the release recipe. Also list all four `DragPhase` cases there (pendulum-deepseek A).
10. **A056 and A057 on a computed value** (recurs; 4 legs; Qwen named the A056 tip). The fix is a typed `let <x>: f64 in 0...1`, and neither tip says so. Option: the tips name the typed `let`; add A057 to start.md's first list.
11. **`wb bench play` with no log needs `--program`** (new; 5 legs, all arm A). The loop in start.md shows play with a log only. Option: show the no-log form in the loop; or let `play` pick the only Program.
12. **Lambdas in a Program** (new; 5 arm B legs said there are none). No guide page shows a function-typed builder field. A lambda in a record list item is refused (A032), though `[value.holds-functions]` reads as if it may sit "in a record item" (drums-sonnet B). Options: a one-line snippet in start.md's builder shape; fix the rule's wording or the checker.
13. **Smaller, 2 to 3 legs each:** no step or cell budget in numbers (3 drums legs); a record-typed step is called by its fields, and A012's tip sends you in a circle (pendulum-deepseek B, drums-deepseek B); a required `Param` field cannot be previewed (A036; drums-deepseek B, drums-sonnet B); `reference/VIEWS.md` bullets are long paragraphs (3 legs; recurs, item 12); no list of math functions (`tanh` missing; 2 legs); A003, a frame name clashing with a constant (epidemic-qwen B; Qwen named it); the pendulum recipe's `r: 14.0` in frame units (pendulum-qwen B; Qwen named it).

**Gone since arm A:** the held pad (every drums leg used `hold`), a Control on an event input with `shows:`, a drag that sets a run (every pendulum leg used the drag record), the button, 32-bit `int`, noise, the Color imports (one leg left: `Anchor` as a type needs an import, epidemic-sonnet B), and links out of the checkout. Testing a `to:`-only workbench still has no log entry (3 legs; filed under `QhbqGq`).

One leg's claim, unverified: drums-qwen A says audio.md's held-pad example retriggers on every block while held. If a hold sends one `on` per press, the claim is wrong. Worth one check.

## What the dream languages wanted (Bench design research)

These are behaviors, not syntax. Each dream wanted them; the migration notes say what Bench made the legs drop or rework.

1. **Behavior per part, as a lambda in the Program** (all 12 dreams; the brief asked for it). Examples: a voice's synth graph, a feel per track, `evolve` and `derive` in the epidemic, a trail's width from speed, a swappable integrator. Most legs moved all behavior into the package. Bench limits that the legs hit: no lambda in a record list item (A032); a lambda cannot read running state (pendulum-deepseek B); and the guide never shows one, so 5 legs thought none existed. This is the largest gap between what a domain author reaches for and what the guide shows.
2. **Repeated, nested parts** (voices, tracks, arms, groups and flows). Bench did this well where legs found it: a nested builder (`.arm(Arm()…)`), a named map (`voice: [Drum: VoiceSpec]`, checked names). Where it failed: an open set of compartments and flows (epidemic-sonnet B), and a chain of any length (pendulum-sonnet B pinned `[Arm min 2 max 2]` because the equations are closed-form).
3. **Edit a running thing in place** (`.editable()` grids, live tempo, a slider on rod length). The dream got it free. Bench forces a seed in the Program, a live copy in State, and a write-back action, or a `param`. drums-sonnet B's "Write pattern" action is the best workaround seen; it is worth a recipe or a kit feature.
4. **Presentation chosen per Program** (`.curves()`, `.peak()`, a second chart, show or hide a ghost run). Bench fixes the `ui` per language. Legs read that as a loss of openness.
5. **Verb-like steps** (`.spreadsAt`, `.recoversAt`, `.lasts`). Builder fields are nouns that double as step names; epidemic-deepseek B reads this as "the Program reads less like a sentence". pendulum-sonnet B showed a verb can be a field name (`.hang`). A docs line would cover it.
6. **Several Programs at once** (compare two runs, two rigs on one clock). Not expressible in one editor today.
7. **Richer gestures:** a gain curve over a hold (Bench's hold is on and off), a throw velocity on release (the drag record has no velocity), and a trail faded by time, not by index.

What legs said Bench did **better** than their dream, often unprompted: a ranged field is the value, the slider's bounds and the check at once ("there is no duplication", epidemic-sonnet B); held pads with keys and MIDI for free; frames with real units and `y: .up`; findings at their place in the text; deterministic, replayable logs that prove a drag or a pad with no browser.

## Harness and check problems

- **Stale `check.txt` on two legs.** epidemic-haiku A and pendulum-haiku A delivered only `page.html`. Their `check.txt` (08:57) predates source recovery (d3fd7940, 09:52), so it says "FAIL no .bench file written". Their recovered sources pass `wb bench check` (run by hand on `<leg>.run/recovered/*.bench`). Rerun `scripts/guide-trial/check.sh` on both; 5/5 is expected.
- **The binaries differ across legs.** `setup.sh` copies whatever release `wb` and core are current. Twenty legs got `wb.bin` 957b2c00 and the guide at 6f447a54. Four DeepSeek legs, set up later (pendulum-deepseek A and every DeepSeek leg in B), got newer builds (35a0a991 and 37984e9d), where `bundle` embeds the core, and guides at 2aa66114, 2200d072, 7fc50c9e and d3fd7940. The guide diffs are two trivial lines. The `wb` change matches what those legs reported ("`wb bundle --help` says the core is embedded"). Small, but it falls on arm B's side. Option: `setup.sh` pins the binary and guide for a whole trial, and `tally.sh` prints the `wb` hash.
- **Arm B's wall includes the dream.** Nothing splits dream time from build time. Option: `metrics.js` reports the time or turn of the first read of a `wb/` file.
- **The judge marks down one-file legs.** It reads the whole file as the Program, machinery included (pendulum-haiku B READS 2: "all of that lives in the step function and SVG plumbing"). Haiku writes one file most often. Option: the judge reads only the `pub let` text plus the builder declaration.
- **The judge does not catch a Program that misplays.** drums-qwen B scored 4.67, but its model holds one voice per step, so `.hit(step: 4, voice: .snare)` silently replaces the kick on 4 and 12 (the judge noted it; `shot.png` shows kick at steps 0 and 8 only). drums-qwen A plays four times too fast (known). The check plays nothing.
- **No leg read outside its folder.** pendulum-qwen A (pi, no sandbox) ran `ls ~/wb-trials/2026-12-08-a/`, which shows the other legs' names; it read none of them.

## For the main thread

1. **`NN5lWK`:** adopt "examples first" in `start.md`: open with a finished Program in domain words and "write the Program first". Do not add a JavaScript dream phase. The other choice is a dream step in `SKILL.md`; pick it only if a rerun after the trap fix still shows B ahead on tasks the trap does not touch.
2. **The restart trap (gap 1)** is the top fix. Lead its fix with `param` on a builder step, say when a restart is right, and add a sequencer recipe (seed, live copy, write back). Decide whether gap 1(e), patching a run on a list edit, is a kit design question worth filing.
3. **Cheap guide fixes to gang into the next batch:** the core path (until `anSWom`), the trail recipe, the `"T"` fraction line, the plot computed in `init` with axes, the one-file sentence (or a ruling against one file), `--program` in the loop, the drag record's own fields and four phases, the A056 and A057 tips, and one function-typed builder field in start.md.
4. **Design questions to file:** a view screenshot from `wb preview --png`; lambdas in record list items and lambdas that read state; presentation chosen per Program; several Programs in one page.
5. **Harness:** rerun `check.sh` on the two stale Haiku legs; pin the binary per trial; split dream time; decide whether the judge should read only the Program.
6. **Next run:** arm A only, on the fixed guide, `drums` plus a new non-game task, n of at least 6 per cell, so a 0.5 judge difference can be told from noise.

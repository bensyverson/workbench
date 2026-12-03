# Derive on a wire: what five blind legs found

*2026-12-02, session 36. Legs: Sonnet on T2, T3 and T4; Haiku on T2 and T4 of [the draft](2026-12-02-derive-on-a-wire-draft.md). No checker exists, so nothing was run; every answer was written by reading. Each leg had the kit's author documents, the workbench README, its task's packages and the draft's syntax section. Their folders were in the session scratchpad and are not kept.*

## The result

**Derive and readout carry little of what the tasks needed. No task was done without changing or adding a package.**

| Leg | Verdict | What derive did | What forced a package change |
|---|---|---|---|
| T2 Sonnet | done, difficulty 3 | the real work: `{ worth }` reshaped to `{ factor }`, so the rule stayed in the workbench file | the rover had to remember the last factor |
| T2 Haiku | partly, 4 | not used | the same memory; it moved the rule into the rover |
| T3 Sonnet | done, 3 | rounding a readout | the EFL difference needs two values; the chart needs the other part's fan |
| T4 Sonnet | done, 3 | `!parsed` | two texts (a shared Control); one log and one count (two sources): a new package |
| T4 Haiku | partly, 4 | nothing useful | the same |

## Behaviors wanted

| # | Behavior | Legs |
|---|---|---|
| N1 | Something that happened is remembered as a value ("until the next one") | T2 both |
| N2 | A value computed from several parts' values | T3, T4 both |
| N3 | Two instances of one package each take their own text | T4 both |
| N4 | One log or list from two sources | T4 both |
| N5 | One view draws two parts' data | T3 |
| N6 | A wire scales what the person set rather than overwriting it | T2 Sonnet |

## Ways to enable them (diverge)

| Option | Covers | Notes |
|---|---|---|
| a. Derive as drafted | adapting one value | the smallest, and almost never enough |
| b. Derive over several sources | N2 | still no memory; a second way to connect |
| c. A latch or fold on a wire | N1, N6 | state hidden in a wire: harder to show, replay and explain |
| d. A computed node in the workbench file: named sources, optional state, a pure step, outputs | N1, N2, N6, part of N4 | the glue part again, with a smaller face. The legs' needs add up to it |
| e. A stock package whose Program is the glue: input families and the composer's lambdas | N1, N2 where one seam type serves | no new kit mechanism, if a package can say it. Unknown: a family has one seam, and value output families are not built |
| f. Let a workbench file take a shared Control as a part's own (`page.out["<part>.<control>"]`, S111 today) | N3 | small; relaxes a refusal, so no legal program changes meaning |
| g. Packages take another's output as an input | N5 | works today with a package change |
| h. Fork the package | all | the backstop |

## Weighing and recommendation

1. **Do not build derive or readout as drafted.** One leg of five put real logic in a derive. Adding both would be surface that still leaves the person editing packages.
2. **Probe option e before designing option d.** Have one builder try to write a latch-and-calculate package with today's kit, for T2 and for T3's difference. What stops it is the real gap, and it may be a small one (value output families).
3. **Build option f.** It is cheap and two legs of two hit it. The legs reached for different spellings, so settle the spelling when building.
4. **If e cannot carry it, d is the next design**, with memory in it from the start. **That is a fork for Ben:** whether a workbench file may hold stateful logic of its own, or logic always lives in a package.
5. N5 stays a package's job (g) until a showcase makes the pattern too heavy.

## What the documents got wrong or left unsaid

- `readout` collides with the generated view `readouts` and the UI's tiles (four of the five legs said so). Any successor needs another word.
- S116's queue bound does not say how `delay: true` changes it.
- The docs do not say plainly that a `demand` part steps when a value input changes (two legs assumed it).
- The README's "a workbench file cannot compute between parts" and "a param wire takes no options" are true today; a successor must rewrite both.

## Decisions made without Ben

| Call | Passed over | When that would be right |
|---|---|---|
| Recommend against building derive and readout | build them as a first step toward a computed node | if adapting records between strangers turns out common in real requests |
| Probe a stock package before a kit mechanism | draft the computed node now | if the probe's limits are already obvious to Ben |

## The stock-package probe (option e), same day

A Sonnet builder wrote [a glue package](../examples/gallery/glue/) with today's kit and nothing changed under `kit/`: the workbench file's own lambdas hold remembered numbers, fed numbers and one computed number. It slows the survey rover after a rich sample (the rover unchanged) and subtracts two lenses' focal lengths. Reproduce in `examples/gallery/glue/survey` and `.../compare` with `node scripts/wb/wb.js check workbench.js`; the builder's run was `node scripts/wb/wb.js run workbench.js --for 6 --input '1/10:page.out.drive={"up":false,"down":false,"left":false,"right":true}' --tap ground.out.taken --tap pace.out.result --state=scout --at 6` (on moved sample positions). No blind agent has used it, and no browser has shown it.

**So option e works, and the computed node (d) is not needed yet. The limit is types:** one untagged `f64` per output.

| Limit | Smallest kit change (each is refused today, so legal programs keep their meaning) |
|---|---|
| One result per part | value output families (D024) |
| No bool, str, point or quantity | a port's seam, and the frames, as functions of the built record (D025, D030) |
| A rule over value inputs cannot be tested alone | tests and `--input` set an unwired value input |
| A param wire overwrites the person's slider (N6) | a package offers a factor input, or a new wire mode |

Strings (T4's texts and log) were not tried and cannot be carried.

**Next:** blind legs on this package (T2 and T3, Sonnet and Haiku) before building either kit change. **For Ben:** whether the kit ships a stock glue package, and under what name.

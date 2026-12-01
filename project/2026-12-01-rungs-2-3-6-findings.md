# Rungs 2, 3 and 6 findings: six blind legs build Grotesk, a language playground and an FM synth

*2026-12-01, session 33. Harnesses (all committed): [scripts/grotesk-trial](../scripts/grotesk-trial/README.md) (`00bbeb2`), [scripts/playground-trial](../scripts/playground-trial/README.md) (`cbe0eca`), [scripts/synth-trial](../scripts/synth-trial/README.md) (`b5fd27e`); each runs as `scripts/<name>/run.sh <dir> sonnet|haiku`. Legs in `/private/tmp/{rIPirT,DxUdMy,FwL0Rt}-{sonnet,haiku}`; transcripts are not kept in the repo. Pictures: each leg served through the kit page with `sleepy shot`. A Sonnet reader digested the six REPORT.md files; what it did not verify is listed at the end. Companion: [rung 1](2026-12-01-rung1-lens-bench-findings.md).*

## Result

**All six legs ended with a working workbench, but the checker needed a fix before it could say so for two of them.** Cost and effort (from `transcript.jsonl`):

| Rung | Tier | Turns | Time | Cost | Checker runs | Own difficulty | Outcome |
|---|---|---|---|---|---|---|---|
| 2 Grotesk | Sonnet | 41 | 289 s | $1.21 | 4 | 3 | clean, 2 kit gaps |
| 2 Grotesk | Haiku | 57 | 454 s | $0.79 | 10 | 4 | clean, 2 kit gaps |
| 3 Playground | Sonnet | 50 | 513 s | $1.84 | 16 | 3 | clean |
| 3 Playground | Haiku | 60 | 622 s | $0.92 | 12 | 4 | clean |
| 6 Synth | Sonnet | 60 | 559 s | $2.24 | 19 (8 crashed the checker) | 3 | clean, 2 kit gaps |
| 6 Synth | Haiku | 110 | 830 s | $1.72 | 22 (17 crashed the checker) | 4 | **checker crash**, clean after the fix |

What they drew, seen in a browser: a grotesque set from first principles with labeled handles (stem width, x-height) that write back to the Program; a PEG calculator whose grammar, source, syntax tree and result are all live and whose grammar edits change what parses; an FM synth with waveform, spectrum showing the Bessel sidebands, and knobs. Harder rungs cost 2 to 10 times the lens, and Haiku needed up to 4 times the checker runs; none failed to finish.

## The checker bug (fixed)

`scripts/synth-trial/checker/load.js` took `composed.parts[0]` as the leg's Program. A workbench with a Control on an Event input has a generated `page` part first, so its record was `{"name":"page"}` and `leg.js` crashed on `record.params.sampleRate` (exit 3). Sonnet lost 8 runs and Haiku 17 to it, and neither leg's WAV, knob and sound checks ran. Now `programPart` picks the first part with params; tested in `test/setup.test.js`; both synth legs recheck clean. The crash message also named no stage: the checker should print which rule's stage threw (not done).

## Recurring, independent of the lens rung

| Finding | Legs | Rung 1 | Next |
|---|---|---|---|
| A Grip's or Control's `to` address is composed by hand as `arg.<Program name>.<slot>#<n>:<i>.<path>`; `<tag>` is never defined; a root call has none for some paths; `wb show` lists none | both Grotesk, synth Haiku, synth Sonnet (guessed) | yes | kit leaf `iv5Apm` item 3; raise its priority |
| The page never offers a declared `gives: "file"` action | both Grotesk and both synth legs, from the checkers' own gap lines | n/a | leaf `D8M5Go` |
| A typed word (a Control's Event value) is lost when a Grip's write-back rebuilds the part, because the rebuild reruns `init` | both Grotesk | n/a | new leaf: keep each Event input's last record across a rebuild |
| A `length` Grip's value rule and any scale factor are undocumented; unit-less proportions cannot be dragged by distance | both Grotesk | yes | docs done in the commit after `58392b9` (`iv5Apm` items 1, 2); a `scale` factor not done |
| A Control's default cannot come from the Program | rung 1 both, Grotesk, playground Haiku | yes | `iv5Apm` item 5 |
| ~~A text or number Control's capacity limit is opaque~~ **Corrected 2026-12-01 (leaf `QI4mbw`): this was the playground checker's bug, not a kit gap.** `capacityGap` padded the grammar to 4001–4010 characters, over the Control's `max: 4000`, so N012 refused it correctly and the checker hid the kit's message as T190; 4096 passed by luck. Fixed to pad to exactly 4000. The kit's N012 now also says what to change. | both playground | n/a | done |
| The `defineGrammar` snippet `opens: [name("<ns>")]` puts a child's name under the namespace key (N002) | both Grotesk | n/a | docs fix |
| The generated `controls` view cannot place one Control without the others | playground Haiku (and Sonnet's "controls is not placed") | n/a | new leaf, API |
| A demand part has no time or key-release visibility, and a button sends a press with no release | both synth | n/a | API, with the audio runner |
| Strings are refused in Bench and in the CPU tier (`.length`, `s[i]`, `.charCodeAt`: L002, L009; a growing list: L012; `while`: S101) | both playground | n/a | decision: a `codes(str)` intrinsic or string reads in the CPU tier |
| `scroll` on a fit-height box fails G005 and needs `height: "fill"` | both playground | n/a | docs |

## What the playground rung settled

- **Where the parser lives.** Neither leg put it in Bench or the CPU tier. Both probed them and found strings unreadable (the codes above), and put the PEG interpreter and the evaluator in trusted runtime JS. The CPU tier took `while`, `push` and recursion over a list of numbers, so a parser over character codes made by the runtime is possible and untried: no leg tried it for the whole parser.
- **The playground property works.** The reader ran each leg's compile code on edited grammars: removing the `^` rule makes `2^3+1` stop parsing at 1:2 in both; a broken grammar or a left-recursive one is reported and the part keeps running.
- **Evaluation is coupled to rule names.** Renaming a rule in the Haiku leg gives "the evaluator has no rule for total"; in the Sonnet leg a new operator `~` evaluates `2~3` to 0.667 with no error, so a value is silently meaningless. Whether that is the leg's design or the task's is open: a language playground whose evaluator is fixed to rule names is half a playground. Not traced.
- **Gap: a Control cannot mark a place in its text** (an error caret in the source box), and the editor gives a package nothing (no highlighting or markers).

## What the synth rung settled

- Rendering on demand under `.clock("none")` works with samples kept out of state: a demand part carrying only the voice list stepped 2,000 note instants in 29 ms and 21 MB; the sound reached the view through a `declared` output of `list<f64, 1024>` in about 3 ms for 50 snapshots (the harness agent's probe, a CPU-form answer to gap 3). An action is not handed the run's input log, so "export what I just played" needs a capped note list in state. A view cannot read its record, so structure had to be copied into state (Haiku).
- Live audio is still absent, as the task said. Both legs wrote down where a worklet, a clock and note posting would go (REPORT.md).

## Not verified

The Sonnet reader skimmed Grotesk-Sonnet's report only; the 4000 versus 4096 capacity cause and the `~` result were not traced; page-level behavior of the legs was not tested beyond my screenshots (one frame each, after a Step); the playground legs' pictures were not compared with their checkers' notes.

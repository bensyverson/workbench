# The workbench Dialect on paper: six blind legs

*2026-11-30, session 22, leaf `4Ghw8P`. The design is [the workbench Dialect draft](2026-11-29-workbench-dialect-draft.md). The packet, tasks and records are in [`scripts/workbench-language-dogfood/`](../scripts/workbench-language-dogfood/README.md); a leg is run with its `run.sh <dir> <task> <model>`. Sonnet and Haiku on each task. Nothing could be run by a leg; the integrator read each hand-in by hand.*

## What held

| Question | Answer (4 composing legs: `studio`, `press`) |
|---|---|
| Is `page` handed to `.part`? | No leg did |
| Is anything named by text that a handle could name? | No, except a layout package's own `role: "<face>"`, which its (hand-written) reference asked for |
| Is the page tree a literal? | All four |
| `.wireEach` with a delayed member and a left one | Both `studio` legs wrote it correctly, and both reports say why in the design's own terms |
| `hits` | Written where the task needed it (`"none"` on the caption, both `press` legs). `studio` Haiku relied on the default and was right to; Sonnet wrote the default to make it visible |
| Does a first run of the check refuse anything? | No: the only violation in any first run was the missing report |

Both `gauge` hand-ins (a package author, composing nothing) declared a frame with an `extent`, a view with that `frame`, a Control named by the input it plays, a demand clock and the runtime's maxes, each citing the sentence that told it. Both load and play on today's kit with no errors (`wb check`), after two massages each: a `wb-package.json` was added and the example moved under `examples/`; Haiku's `hits` line was removed (`defineUI` refuses it until built). No input was sent in that play.

## What did not

1. **`"fit"` read as a stretch (silently wrong).** `studio` needs a playhead of height 1 over a roll of N rows. Haiku wrote `"fit"`, believing it spans both axes; `"fit"` is one scale, centered, so the playhead would not span the rows and nothing would say so. Sonnet wrote `{ scale: [1, <rows>] }` and had to count the rows by hand, though the page showed only `scale: <n>`. *Page fixed. The missing word is open question 1.*
2. **Edge direction was guessed** by both `studio` legs (both guessed right). The page pointed at a module README no leg is given. *Page fixed.*
3. **"Handed to `.part` (or to a Program that holds it)"** read as either-or. Three legs asked; all did both, which is right when a held Program's ports are wired or its views shown. *Page fixed.*
4. **A family member of an input**: one `press` leg wrote `.in["metrics.body"]`, which the kit does not take; the other wrote `.in.metrics.body`. The composing page showed no input member. *Page fixed.*
5. **A value output with `.clock("none")`**: one leg could not tell whether a typeface's measurements ever reach the layout when nothing arrives. They do: the run makes one instant at 0. *Page fixed.*
6. **No Control per family member.** Both `gauge` legs wanted one limit input per dial, found a Control cannot play a family, and fell back to a keyed Control with the dial's name as text in each record. Another package wiring that input must write the name as text. This is a gap in today's kit, not in the workbench language. *Open question 2.*
7. **A frame per member.** `gauge` Sonnet noted that frames do not follow the Program as ports do, so a label is placed over a dial by arithmetic from a note. Parked with question 2: one family mechanism, not two.

## Artifacts of the packet, not of the design

- `loops` has no tempo input, so a studio's tempo reaches only the transport; both legs said so.
- No reference says where a mark sits on the beat axis.
- The `press` task asks for a link that takes no press. That is deliberate; both legs did what it asked and said the link is then unreachable by pointer, which is what `hits: "none"` means.
- `docs/` still teaches `compose()`, and no leg mixed the two.
- The `gauge` legs had no manifest page.

## Changes to the draft

Made in place in "The draft API", findings 1 to 5. No rerun on paper: each is a sentence that states what the design already did, and the built dogfood (`E58Kx2`) runs the same three tasks.

**Decided by the integrator before the build: a broken part.** [Stage 2 as built](2026-11-29-workbench-dialect-draft.md) runs no check of a holder while a held Program is broken, where `compose()` still judges the sound parts. Recommended and taken: keep it, so an author fixes parts first and sees wiring errors after. Passed over: letting the kit's own Grammar judge the sound parts, which Ben would pick if one extra round of diagnostics per broken part costs agents more than the second path through the check.

## Open for Ben

1. **An edge that stretches each axis.** Recommended: add `"stretch"` beside `"fit"` (a's extent onto b's, one scale per axis), because a playhead, a ruler or a gauge band over a picture of another height is common and a hand-counted scale goes stale without a word. Passed over: leaving `scale: [<x>, <y>]` as the only way, which suits if distorting a view should always be written out in numbers.
2. **A Control on a family member.** Recommended: not yet; park it until a workbench needs it. You would pick it now if instrument panels or mixers are an early client.

> **Ruled 2026-11-30 (session 23), question 1.** Ben: "Sure, we can add stretch". Question 2 is still open.

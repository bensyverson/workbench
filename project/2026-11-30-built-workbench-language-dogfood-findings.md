# The built workbench language: six blind legs

*2026-11-30, session 23, leaf `E58Kx2`. The paper dogfood's three tasks, rerun on the built kit. Sonnet and Haiku on each, never Opus. Harness and records: `scripts/workbench-language-dogfood/built/` and `runs/2026-11-30-built-*`; rerun with `built/run.sh <dir> <task> <model>`. Counts of cost, turns and tool reads are in each run's `metrics.json`. Compare [the paper findings](2026-11-30-workbench-language-dogfood-findings.md).*

## Result

All six pass `check.sh` (`check.txt`). Difficulty as each reported it: studio 2 (Sonnet), 3 (Haiku); press 2, 3; gauge 2, 3. No hand-in was massaged.

A pass means the kit built and played it with no input sent. Nothing was seen in a browser, and **no workbench was written around either gauge package**, so whether others can wire, stack and play it is read from its declarations, not run.

## What worked

- **`"stretch"`: both studio legs wrote it unprompted**, and both said why `"fit"` would leave the rows short. On paper Haiku wrote `"fit"` believing it stretched. The tilt: `kit/workbench/README.md` names this case almost directly.
- **Whatever a handle can name was named by handle** in all four composing files. `page.out.tempo`, `.wireEach`, `.leave`, `delay` and the page tree were each used as written.
- **`hits`**: both press legs wrote `"none"` on the caption for the reason the page gives.
- **Anchors** replaced hand-computed offsets in both press legs.
- **Diagnostics**: no leg reported a message that sent it the wrong way in a composing file.

## What did not

1. **Manifest tests cannot name a port family's member** (`reading.rpm` is K020), so neither could test the family. The message also says the Dialect's Event outputs are "none" when it has an Event output family. Filed.
2. **A `required` input makes the package's own example unplayable** (S113 alone, then H008, whose fix says to correct the expectation: the wrong remedy). Haiku dropped `required`. The paper draft told a composable package to declare it. *Page now says it; open question 1.*
3. **Where a placed view lands cannot be checked.** `wb show` and `wb check` print no frames, edges, extents or `hits`. All four composing legs said they could not confirm placement. Added to the filed `wb` issue.
4. **`wb help workbench` has no answer** and does not point at the reference. One leg. Filed.
5. **A package check prints `fix: undefined`.** One leg. Filed.
6. **A per-step Event max cannot follow the Program** (a dial count is data); one leg bounded the dials to make the number true. No change.
7. **Two value inputs that disagree on tempo**: `loops` has none, so playhead and marks run at different rates. An artifact of the packet (also on paper).
8. **A text's `role` naming a face is not checked** (`"bodi"` builds). The fixture package's gap, not the kit's: a handle argument would check it.

## Open for Ben

1. **A composable package's `required` input against playing its example alone.** Recommended: let an example run alone with a required input unfed, as a warning, because a preset is a trial of one part and the requirement is about compositions. Passed over: the page note only, which suits if a package that needs a feed should never be tried alone.

   > **Ruled and built 2026-11-30, session 24 (Ben):** "We can let it play with a warning." An example run alone plays; an unfed required value input reads its seam type's zero (the integrator's choice, passed over: null), with S113 as a warning. A type with no zero still refuses. A workbench file refuses as before (`119da89`).

2. **Tab labels.** A leg's two specimen tabs share a label and the tree has no key for one. Recommended: not yet.

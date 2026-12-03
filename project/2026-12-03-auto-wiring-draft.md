# Auto-wiring page Controls

*2026-12-03. Leaf `PxIbh5`. Status: **built** (2026-12-03), as drafted, with the corrections and readings in "As built" below; dogfooded once as a draft (below); Ben ruled on 2026-12-03 to build it without a separate blind test, the next rungs being its dogfood. Option A is Ben's lean of 2026-12-02: every unwired Control of a part plays that part's input as its own copy.*

## Why

A workbench file today writes a wire for every Control the person plays, and almost every one says what the package already said. Across the 15 workbench files under `examples/`, all 86 page wires join a Control to the input of the same name; 24 of them share one Control between two parts, and 62 only turn a Control on. No file leaves a Control unwired (no S120) or binds one key twice (no S121). Counted with a one-off script: a regex over each file's `.wire(page.out…)` calls, and `node scripts/wb/wb.js check <file>`; which wires share was read from the page Controls `wb.js show <file>` lists. (A `record` Control is always its part's own, so the sequencer studio's `page.out.fling` into both boxes reads as sharing and is not.)

## Must serve

The lens comparison (`examples/gallery/glue/compare`): two instances of one non-game package, many unkeyed Controls, most of them meant to be shared. And the sequencer studio (`examples/gallery/sequencer-studio`): two instances with keys, sharing some Controls and not others.

## The rules

1. **An input a part's UI declares a Control for, and that no written wire feeds, is played from the page** by that part's own Control, `<part>.<control>`, with its own value, form and range. The composed record lists the wire, so kit/run and the hosts see an ordinary one.
2. **Share** by writing the shared Control into each part, as today: `.wire(page.out.<control>, <part1>.in.<control>).wire(page.out.<control>, <part2>.in.<control>)`. Equal declarations only (S119).
3. **Feed from another part** by writing that wire. A written wire replaces the automatic one. An input still takes one wire (S112).
4. **Hide** with a new call, `.hide(<part>.in.<control>)`: the input gets no Control, its keys are free, and it reads its default. Hiding an input that is also wired from the page, or that has no Control, is an error.
5. **A key two Controls claim is an error when either was wired automatically.** The error names both and asks for one of: share them (rule 2); hide one (rule 4); or write each part's own wire, `.wire(page.out["<part>.<control>"], <part>.in.<control>)`, which accepts that the part handed to `.part` first takes the key (S121, a warning, as today). The kit never picks for a person who has said nothing.
6. **A wire that says only what rule 1 says is a warning**, with the fix "delete it": a part's own Control into its own input, or a shared name that reaches that one input and nothing else. The exception is a wire that rule 5 asked for.
7. **A Program played alone follows the same rules.** `presetOf` stops writing page wires.

## What changes for existing programs

- A program that loads today with every Control wired means the same thing.
- A program with an S120 warning gains a playable Control. If that Control claims a claimed key, it is now an error. No file under `examples/` is in either case.
- **S120 is retired.**
- Deleting a now-redundant wire renames the Control on the page, from `page.out.<control>` to `page.out.<part>.<control>`. Saved inputs, tests and `--input` addresses that use the old name must follow. The same applies to rule 7.
- On the two workbenches above: the sequencer studio drops 14 of its 16 page wires and keeps the 2 that share `kick`. The lens comparison keeps all 22, since every one shares.

## Options passed over

| Question | Chosen | Passed over | When that would be right |
|---|---|---|---|
| What an unwired Control is | its part's own | shared by name (B); opt-in per part (C) | B if most multi-part files share, as the lens comparison does |
| Two parts declaring one name, unkeyed | two Controls, silently | require a wire to say which | if people are surprised by two sliders where they expected one. It keeps 12 of the studio's 16 wires, the `fling` and `pop` four included |
| Key clash | error that asks | first part wins, with a warning | if the error mostly gets answered by writing both own wires |
| Hiding | `.hide(…)` | no way to hide (backlog until asked); an option on `.show` | no file today needs it, so cutting it is defensible |
| Name of an automatic Control | always `<part>.<control>` | the bare name while only one part declares it | the bare name keeps saved addresses, but adding a second part renames the first one's |
| Redundant wire | warning | silent; error | silent if both spellings are worth keeping |

## Dogfood, 2026-12-03

Three blind legs wrote a workbench file from the kit's docs with this draft's page section, with no checker (nothing is built): the studio (Sonnet, Haiku) and the lens comparison (Sonnet). All three used no wire for a part's own Control, shared by writing into each part, and used `.hide` where the task asked. Difficulty 2, 4, 2 of 5. Nobody expected one slider where two parts declared one name; both Sonnet legs had expected to wire everything. No leg triggered rule 5's error, so whether its text can be acted on is untested.

| Finding | Legs | Change |
|---|---|---|
| The draft said a person and a part could both feed an Event input; one input takes one wire | studio Sonnet | rule 3 corrected above |
| What a view's own drag or button does when its input is hidden, or fed by another part's Control, is unsaid. Both studio legs guessed it is refused; one dropped the drum box's panel to avoid it | studio, both | say it in the docs: the view cannot play it (N013), as today for an unreached Control |
| "One fling acts on both boxes" cannot be a shared Control, since `record` Controls are own. Sonnet fed `page.out["bells.fling"]` into the drums; Haiku gave up on the request. The task was written on the wrong belief that the studio shares them | studio, both | say beside rule 2 that feeding one part's own Control into another is how to do it, and what that costs (the second box's drag is dead; `pop` sends ids that count per box) |
| A hidden input reads its runtime's default, which need not be the Control's `value` | lens | say so in rule 4 |
| A `to` Control has no input, so `.hide` and sharing cannot name it | lens | leave; say so |
| Whether the controls panel can tell two parts' same-named Controls apart | lens | check in the build |

## To check in the build

- How the controls panel labels two parts' Controls of one name; it needs a browser check on the sequencer studio. (Done: see "As built".)
- Queue sizing (S116) and view reach (N013) both read the wire list, which now holds automatic wires. (Done: both do. S116 on an automatic wire adds how to write the wire to give it options.)

## As built

Code: [kit/workbench/auto-wire.js](../kit/workbench/auto-wire.js); the reference is [kit/workbench/README.md](../kit/workbench/README.md#the-page). New codes: **S129** (rule 5's error) and **S130** (rule 6's warning); `.hide` mistakes are S102; S120 is retired. The S130 and S131 the dogfood legs saw were placeholders.

Readings taken where a rule was silent or ambiguous:

| Question | Reading |
|---|---|
| Two Controls of **one** part on one key | S121, as before, not S129: it is the package's own declaration, a workbench file has nothing to answer, and a package played alone (rule 7) could not be answered at all. S129 needs two parts |
| A Control whose input another part feeds, or that is hidden | not on the page at all, so it holds no key and has no value to send to. Before, an unwired shared Control was listed and held its keys |
| Which parts share `page.out.<control>` | those a written wire takes it into (any input of theirs). A part's declaration counts toward S119 only then. Into a part that declares no such Control, with no part sharing the name, it is S111 listing each part's own |
| `.hide` of an input another part feeds | allowed and silent: it says what is already so. Hiding the same input twice is S102 |
| The automatic wires' place in the composed record | after the written ones, in the order of the parts and their declarations |
| `presetOf(chain, { wirePage: false })`, which package tests and Open on a failed test use | hides every Control, since leaving them unwritten would now play them |
| S129 when the two Controls have different names or declarations | the fix offers hide and own wires, not sharing |
| A wire into an input the part lacks (B003) | holds back the automatic wire it would have collided with, as S120 was held back |

### Rulings after the review

Two faults found in review of the build, each decided and fixed.

**A shared name into another input of a part** (leaf `P60RfW`). A part's automatic own Control does not capture `page.out.<control>` wired into a different input of that part: the wire keeps its old meaning, the shared Control `<control>`, and the part's own unfed input still gets `<part>.<control>`. The part then counts as sharing the name (S119, whose fix names the wire to rewrite). An own Control that exists for another reason (keyed, `to`, `record`, or named by its page name) still wins. S130 never asks to delete the one wire whose page name makes such a wire mean the own Control. A part's own and its share of the same name on one key are S129, not S121, since the file made them two; the fix offers sharing or hiding.

**A view whose Control the file took away** (leaf `aWBbvP`). When a view or panel can send to a Control the package declares, and the workbench file took it away (the input is `.hide`'d, or fed by a part's output or another Control), that is the file author's intent, and they cannot edit the package's view: `wb check` reports no W009 for it, and the send is dropped at event time without an error (nothing logged into the run, no stopped part). A name the package does not declare, or another part's by page name, stays refused (N013). Passed over: keeping N013 with a better fix (right if file authors could edit views), and a warning (right if dead buttons turn out to surprise people). The cost: a bad record sent to a taken-away Control goes unreported in that file; the package played alone still checks it. This replaces the dogfood table's "say it in the docs: the view cannot play it (N013)".

With `.hide(<part1>.in.<control>)` and `page.out["<part1>.<control>"]` wired into another part, `<part1>.<control>` stays on the page and `<part1>`'s view still plays it. The docs had claimed a view cannot play a hidden input; that was wrong for this case.

### The controls panel

Two parts' own Controls of one name read apart: each form carries its part as a tag before the label. Checked in a real browser engine (a WKWebView snapshot of the sequencer studio served by `scripts/serve`, 1600x1000; no Chrome was available) and by DOM-level tests. The check found one fault, which predates this change: a **shared** Control was tagged with its first part alone, so the studio's one Kick read as `bells`' own. It is now tagged `bells + drums`, in the forms and in the line of keys, which also names each own Control's part.

### Counts at the build

A regex for `.wire(page.out` over the 16 workbench files under `examples/`: 88 page wires before, 26 after, so 62 were unnecessary, as drafted. Left: 22 in `gallery/glue/compare`, 2 in `gallery/sequencer-studio` (`kick`) and 2 in `survey/two-rovers.workbench.js`, all shares. 35 page Controls changed name, from `page.out.<control>` to `page.out.<part>.<control>`; `wb show` on each file before and after lists the same Controls otherwise. Behavior: `wb run <file> --state` prints the same for all 16 before and after; the sequencer studio with 18 `--input` records (with taps) and the lens comparison with 11 end in identical states. `gallery/strings-parser-sonnet-r2` did not build before the change (L003) and does not now.

> **Corrected at the build:** the counts under "Why" are of 15 workbench files; `examples/survey/two-rovers.workbench.js` (2 page wires) was not counted. See "Counts at the build".

> **Corrected at the build:** "A program with an S120 warning gains a playable Control" holds, but a related case was missed: a Control whose input another part feeds was on the page (and held its keys) without S120, and now is not.


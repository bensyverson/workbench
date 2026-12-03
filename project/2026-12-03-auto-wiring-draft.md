# Auto-wiring page Controls (draft)

*2026-12-03. Draft for leaf `PxIbh5`: dogfooded once (below), not built, not yet seen by Ben. Option A is Ben's lean of 2026-12-02: every unwired Control of a part plays that part's input as its own copy.*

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

- How the controls panel labels two parts' Controls of one name; it needs a browser check on the sequencer studio.
- Queue sizing (S116) and view reach (N013) both read the wire list, which now holds automatic wires.

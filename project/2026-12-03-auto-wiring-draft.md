# Auto-wiring page Controls (draft)

*2026-12-03. Draft for leaf `PxIbh5`: not dogfooded, not built, not yet seen by Ben. Option A is Ben's lean of 2026-12-02: every unwired Control of a part plays that part's input as its own copy.*

## Why

A workbench file today writes a wire for every Control the person plays, and almost every one says what the package already said. Across the 15 workbench files under `examples/`, all 86 page wires join a Control to the input of the same name; 30 of them share one Control between two parts, and 56 only turn a Control on. No file leaves a Control unwired (no S120) or binds one key twice (no S121). Counted with a one-off script: a regex over each file's `.wire(page.out…)` calls, and `node scripts/wb/wb.js check <file>`.

## Must serve

The lens comparison (`examples/gallery/glue/compare`): two instances of one non-game package, many unkeyed Controls, most of them meant to be shared. And the sequencer studio (`examples/gallery/sequencer-studio`): two instances with keys, sharing some Controls and not others.

## The rules

1. **An input a part's UI declares a Control for, and that no written wire feeds, is played from the page** by that part's own Control, `<part>.<control>`, with its own value, form and range. The composed record lists the wire, so kit/run and the hosts see an ordinary one.
2. **Share** by writing the shared Control into each part, as today: `.wire(page.out.<control>, <part1>.in.<control>).wire(page.out.<control>, <part2>.in.<control>)`. Equal declarations only (S119).
3. **Feed from another part** by writing that wire. A written wire replaces the automatic one. For the person and a part to both feed an Event input, write both.
4. **Hide** with a new call, `.hide(<part>.in.<control>)`: the input gets no Control, its keys are free, and it reads its default. Hiding an input that is also wired from the page, or that has no Control, is an error.
5. **A key two Controls claim is an error when either was wired automatically.** The error names both and asks for one of: share them (rule 2); hide one (rule 4); or write each part's own wire, `.wire(page.out["<part>.<control>"], <part>.in.<control>)`, which accepts that the part handed to `.part` first takes the key (S121, a warning, as today). The kit never picks for a person who has said nothing.
6. **A wire that says only what rule 1 says is a warning**, with the fix "delete it": a part's own Control into its own input, or a shared name that reaches that one input and nothing else. The exception is a wire that rule 5 asked for.
7. **A Program played alone follows the same rules.** `presetOf` stops writing page wires.

## What changes for existing programs

- A program that loads today with every Control wired means the same thing.
- A program with an S120 warning gains a playable Control. If that Control claims a claimed key, it is now an error. No file under `examples/` is in either case.
- **S120 is retired.**
- Deleting a now-redundant wire renames the Control on the page, from `page.out.<control>` to `page.out.<part>.<control>`. Saved inputs, tests and `--input` addresses that use the old name must follow. The same applies to rule 7.
- On the two workbenches above: the sequencer studio drops 10 of its 16 page wires and keeps the 6 that share `kick`, `fling` and `pop`. The lens comparison keeps all 22, since every one shares.

## Options passed over

| Question | Chosen | Passed over | When that would be right |
|---|---|---|---|
| What an unwired Control is | its part's own | shared by name (B); opt-in per part (C) | B if most multi-part files share, as the lens comparison does |
| Two parts declaring one name, unkeyed | two Controls, silently | require a wire to say which | if people are surprised by two sliders where they expected one. It keeps 12 of the studio's 16 wires |
| Key clash | error that asks | first part wins, with a warning | if the error mostly gets answered by writing both own wires |
| Hiding | `.hide(…)` | no way to hide (backlog until asked); an option on `.show` | no file today needs it, so cutting it is defensible |
| Name of an automatic Control | always `<part>.<control>` | the bare name while only one part declares it | the bare name keeps saved addresses, but adding a second part renames the first one's |
| Redundant wire | warning | silent; error | silent if both spellings are worth keeping |

## To check in the dogfood

- Do agents expect two parts' equal Controls to be shared or separate? (The lens comparison, and a second two-instance task.)
- Can they act on the rule 5 error from its text alone?
- Does anyone need `.hide`, and do they find it?
- When a wire from another part silently takes away the person's Control (rule 3), does that surprise them? `wb show` should list each input's source.

## To check in the build

- How the controls panel labels two parts' Controls of one name; it needs a browser check on the sequencer studio.
- Queue sizing (S116) and view reach (N013) both read the wire list, which now holds automatic wires.

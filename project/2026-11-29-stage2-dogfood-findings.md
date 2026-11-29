# Programs and handles as values, dogfooded on paper: six legs

*2026-11-29, session 16, leaf `hovFva` (criterion `blX`). The paper dogfood of [the stage 2 draft](2026-11-29-programs-and-handles-as-values-draft.md). The packet and the records are in [scripts/stage2-dogfood](../scripts/stage2-dogfood/README.md). Six blind `claude -p` legs (three tasks, each on Sonnet and Haiku) got the kit's pages, both drafts' API sections and a task, and wrote a Dialect, a Grammar and three Programs they could not run. Read by the integrator from each leg's `REPORT.md` and `REPLY.md`; the Grammars were not read line by line, and nothing was built or checked.*

## The answer

**All six took the other language's Program as a value and its ports and views as handles. None fell back to a name in text.** That is the reverse of the design probe, where all three kit legs wrote references as text. **On the spelling of a nested value, one leg of the four that nested wrote calls, and it was a Sonnet leg; both Haiku legs wrote the literal.** The draft's own test for building the call form ("only if the Haiku legs choose it again") is not met.

| Leg | Programs and handles | Structure | Spelling | Cost | Seconds | Its difficulty |
|---|---|---|---|---|---|---|
| bench, Sonnet | values throughout | parts and wires flat; the screen one nested value | calls | $0.50 | 115 | 2 |
| bench, Haiku | values throughout | the same | literal | $0.04 | 170 | 3 |
| orbits, Sonnet | values throughout | flat: nothing holds itself | none | $0.44 | 114 | 2 |
| orbits, Haiku | values throughout | flat; a marker is one object | none | $0.04 | 144 | 3 |
| sheet, Sonnet | values throughout | faces named; boxes one nested value | literal | $0.43 | 118 | 2 |
| sheet, Haiku | values throughout | the same | literal | $0.04 | 159 | 3 |

Cost and seconds: each record's `metrics.json`. The bench task is the workbench language's core; orbits (a Sequencer) and sheet (Page Layout) are the legs that are not a workbench.

## What the legs agree the draft is missing

1. **A port as data, not as text to parse** (four legs: both bench, both orbits). Every check that compared anything with a held port parsed `seam` text: `startsWith("Event<")` for the kind, and a hand-written field parser of about 25 lines "that every language writing records to a held Program would repeat, and a wrong one passes mistakes silently" (orbits, Sonnet). They ask for `kind` and `fields: { <field>: { type, default? } }` beside `seam`. The orbits legs go further: a shape taken from a handle, so the kit checks a record against the input it is sent to.
2. **A held Program's record has no published layout** (both sheet legs). Each had to read `ctx.programs.<face>.record.sizes` and guessed the key and its form; the Sonnet leg notes that a wrong guess "silently passes everything". "A language that wants others to check against its declarations has to publish its record's layout."
3. **An error at a nested node** (four legs: bench Sonnet, orbits Sonnet, both sheet). `kit/docs/codes.md` says `arg` is "an argument's position, or a path into it" and gives no form for the path, so three legs spelled the path into the message and let the error land on the whole call. This is [the tree helpers draft's](2026-11-29-tree-helpers-draft.md) second item, found again by legs that were not asked about it. The path's form is documented today (see "Fixed at once").
4. **A minimum on `listOf`** (bench Sonnet, sheet Haiku). In the shape build already.
5. **When a slot's check may read `ctx.programs`** (bench Sonnet, orbits Sonnet). "Whatever their order in the file" against "a slot's check runs at the call": both moved the check to the root.
6. **Their own words on a refusal the kit makes** (both orbits legs, bench Sonnet, both sheet legs). Both orbits legs gave up `data("number", { above: 0 })` for a plain number and a check, to say what to write, and so lost the bound a page would read. A `oneOf` of exactly one key was written as optional keys and a check for the same reason.
7. **Which Dialect a held Program must be** (sheet Sonnet): `program("<ns>", { dialect: "<name>" })`, the draft's option D in part, would remove its check.

## Holding is not running: what the non-workbench legs said

The draft's question 1 for Ben. The orbits Sonnet leg calls it "the largest gap": ports are declared once in a Dialect, so its language cannot have an output per held instrument, a wire has no filter, and with two instruments "the record says who gets what, and nothing can deliver it". It declared no ports and wrote no runtime. The bench Sonnet leg says the same of the screen: "checked data that nothing in the kit consumes" (that one is stage 3's job, by design). So for a language that is not a workbench, holding without composing gives checked names and no behavior. That does not decide the question, but the draft's client (b) cannot do what its sketch says with recommendation 6 as written.

## The call form

- **Calls, because one kind of bracket** (bench, Sonnet): "deep nesting then has one kind of bracket to balance instead of two, and a share can sit first in an options object".
- **The literal, because a bare word in a call reads as a name** (bench, Haiku): `"text"` as a call's child "reads as a name and I did not want to rely on that".
- **The literal, because keys are harder to swap than positions** (sheet, Sonnet), and because one shape of optional keys lets its own check word the refusal, where "one `box` call can't take both `across` and `down`".
- **The literal, because options first and every key positional reads worse** (sheet, Haiku).

Across both dogfoods: of seven legs that nested, five wrote the literal and two wrote calls, one on each model. The earlier reading (the small model needs calls to balance braces) did not repeat.

## What this does not show

- **Six legs, one run each, nothing run.** No leg could learn that what it wrote would be refused.
- **The draft's snippets show a Program and a handle as arguments** and text has no snippet. "None fell back to text" is partly that.
- **The other languages were three lines in the task, not packages.** The sheet legs' missing record layout is real, but a real package's generated reference might have answered it (issue `nKloJ9` says that reference omits things today).
- **Two faults in the bench task, the integrator's**: it says "knob" where the kit says param, so both legs guessed `.param.<knob>`; and it asks for a delayed connection into a knob, which `kit/API.md` says a param wire cannot be. Neither is a finding about the draft.

## Fixed at once

`kit/docs/codes.md` now gives the form of `arg`'s path (a list: the argument's position, then keys and indexes), which four legs had to guess.

## For Ben

1. **Do not build the call form; park it** in the backlog with this record. The draft's own bar was a repeat of the Haiku result, and it reversed. The one thing only calls could give, a diagnostic at the node, the tree helpers' `at` with a path gives the literal. This is the smaller surface, and the integrator has gone ahead on it: say so if you want the calls anyway.
2. **Is holding composing?** The draft recommends no. The orbits legs show what that costs a Sequencer: it cannot sound. The integrator still recommends no for stage 2 (a workbench Program wires the two, and a second way to wire is what `compose()` retiring removes), with one addition to design before stage 2 is built: how a language whose outputs depend on what it holds declares them (an output per held Program, or one output whose records name their target).
3. **Take into the draft now** (done, as a marked revision): a port as `{ seam, kind, fields, note }`; `ctx.programs` in a slot's check holds the Programs handed over so far, so a check across Programs goes in the root's; the code for a wrong kind.
4. **For you to choose**: `program("<ns>", { dialect })` (one leg asked; small); and whether a language publishes its record's layout in its generated reference or declares what others may read (both sheet legs; not designed).

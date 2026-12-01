# String stage A: findings of the first four blind legs

*2026-12-01, session 34, leaf `78nz2P`. Harness: [scripts/strings-trial](../scripts/strings-trial/README.md) (`run.sh <p|g> <dir> <sonnet|haiku>`, then `node scripts/strings-trial/check.js <p|g> <dir>`; each leg got a $8 cap). Design under test: [the strings draft](2026-12-01-strings-design-draft.md), stage A (`s.utf16Codes()`, `fromUtf16Codes`, CPU tier). Legs in `/private/tmp/78nz2P-{p,g}-{sonnet,haiku}` (outside the repo; may vanish). Wall times from each leg's `wall.txt`: P Sonnet 178 s, P Haiku 343 s, G Sonnet 69 s, G Haiku 87 s.*

## Result

All four legs passed the checker with no violations and no massage: P (a parser and evaluator for an arithmetic-and-`let` language with an arena AST, 142 checked sources including empty input, syntax errors, characters above U+FFFF and 100-deep nesting) in Sonnet's 262 lines and Haiku's 440; G (word layout from an advance table in a data file, non-game) in 69 and 70 lines. Self-rated difficulty: P Sonnet 2 of 5, P Haiku 4, G Sonnet 2, G Haiku 2. Checker runs before passing: 5, 8, 4, 2 (every leg's first run also lacked `REPORT.md`, ST180: the prompt should say to write it early). **Stage A is enough to write a parser in the checked language.** The parser did not need `s.length`, slicing or indexing, which the draft left out.

## Friction, by how many legs hit it

| Finding | Legs | Disposition |
|---|---|---|
| A helper's diagnostic is reported at the lambda's line, not the helper's | 3 of 4 | leaf filed: needs the helper's file line carried through `BuildOptions` |
| **L020: a list made in one helper and pushed onto by another is read-only**; the arena had to be made and used inside one function | P Haiku, P Sonnet (worked around) | leaf filed: design, since a parser's helpers share an arena |
| A list read before its first push is L003, so legs seeded placeholder items (`names`, `values`, a dummy node 0) | both P | leaf filed with the L020 one: a typed empty list (`[] as <record>`), or a rule |
| A record field's first string literal types the field as that literal (`name: ""`, then L003 on a later `str`) | P Haiku | leaf filed: widen in a record field, as a `let` and a grown list literal already are |
| `const nd = nodes[i]` in a counted loop is L008, although `<list>[i]` is not empty there; the docs do not say a `const` alias differs or what "the body never assigns" covers (a push in a helper counts) | both P | docs fix, and a leaf to narrow a `const` alias |
| A growable list returned from a helper is L003 against a bounded `list(WORD, 2048)` result, yet built inline in the lambda it is accepted (the `cap` at a boundary) | G Sonnet | in the same leaf: the same value should be accepted in both places |
| The call budget of 372 made recursive descent impossible for 100 nested parentheses at about 5 calls a level; both P legs wrote an explicit operator stack before running anything | both P | a finding about the tier, not a bug: the draft's PEG-interpreter ambition (recursive rules) will meet it. Left at 372 (Ben, 2026-12-01): an explicit operator stack worked for both legs |
| No number-from-digits intrinsic: both wrote `m / 10**d` by hand and say it may differ in the last bit beyond ~15 digits | both P | goes in the standard library backlog item (Ben, 2026-12-01: primitives first, a library later) |
| `docs/lambdas.md` does not say whether `break` or `continue` exist; legs used flags | P Sonnet, G Haiku | docs fix |
| `kit/API.md` still said strings were not in the tier | P Sonnet | **fixed in this commit** |

## Not kit findings

- The checker prints violations only; P Haiku and G Haiku asked for a `--print` of what each source evaluated to. Cheap and worth adding to the harness.
- P Haiku wrote a scratch script to `/tmp` outside its folder (and deleted it): a blind leg's folder is advisory, not a sandbox.
- R3 (the arena is a list of records) is a text scan: P Haiku's helper-built records (`mkNode(...)`) were refused though they build the same arena. Loosen the scan or say so in the rule.
- A leg's guesses were mostly message wording, a lone surrogate (all counted it as one character at the fallback advance) and the order of floating-point additions in G; the task text should pin the pen arithmetic.

## What this changes

Stage A stands as built. The next design questions are the L020 and typed-empty-list gap (it is the one that shapes how a parser is written) and the depth budget. Both are filed. CPU stages 3 and 4 stay parked: nothing here needed a function value or a shared package function.

## Round 2: the playground rerun after the kit fixes

Same harness, fresh folders `/private/tmp/78nz2P-p2-{sonnet,haiku}`, run after the arena, record-field and helper-line commits (`run.sh p <dir> <model>`; `check.js p <dir>`). Both pass with no violations: Sonnet in 4 checker runs (was 5; one was the missing `REPORT.md`), difficulty 2 of 5; Haiku in 3 runs (was 8), difficulty 4 of 5. Both again wrote an explicit-stack parser by choice. No L-code stopped Sonnet. What remained:

| Finding | Leg | Disposition |
|---|---|---|
| **The docs promise a list takes its type from a push "anywhere", but a helper that reads `names[i]` before its own push still gets L003**, so Haiku seeded the list with a dummy item. The rule as built reaches the next pass for a literal in the lambda; a helper-owned list is not covered | P Haiku | leaf filed: make the code match the docs, or correct the docs |
| L012 "push is lowered as a statement only" advises "push on its own line, then read `xs.length`", but the push was on its own line; reading the length into a local before the push cleared it | P Haiku | leaf filed (same leaf): the message misleads |
| `.run(run)` with a `function` declaration is B007; a leg wrapped it in an arrow | P Sonnet | docs: `lambdas.md` should say which forms a slot accepts by name |
| The step and item budgets have no stated numbers, so a leg could not size its parser | P Haiku | docs: print them beside the 372 depth |
| No number-from-digits intrinsic | both | standard-library backlog (Ben, 2026-12-01) |

The shared-arena fix worked as built for a lambda-owned arena, and the line-number fix removed the "which helper?" hunt. The remaining friction is a gap between what `lambdas.md` says and what the kit does for a helper-owned list.

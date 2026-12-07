# peg-sonnet report

## 1. Runs
4 runs of check.sh.
1. 4 EXPECTED, 0 FALLOUT, 1 REAL (A002, no type `Int`, my typo for `int`). Fixed it.
2. 4 / 0 / 0, all passed.
3. Same, after rewriting the action bodies (see 2).
4. Same, after adding the GUESS and STRAIN marks.
The 4 EXPECTED were A005 for `Gives`, `Step` and `edit` (the first run only; I later dropped `edit`) and A084 for the `action` entry. I took no finding for fallout.

## 2. Misleading diagnostics
- E001 "Unexpected `return`; expected an expression." (scratch file only, from `wb bench run`). I wrote statement-match arms as `.case(x) => return <v>`, the way `[rec.match-ends-function]` suggests. An arm is an expression or a block, so `return` needs `{ return … }`. The message should say "an arm that returns needs a block: `=> { return <v> }`, or make the match an expression".
- The check script passed my first version, so it never saw this error. The `action` entry is dropped whole, and the checker does not parse an action's body. Only the scratch copy of the helpers caught it. The script's "all passed" is empty for everything inside an action.

## 3. Fixes you wished the checker had offered
- A002 for `Int` could have offered "did you mean `int`?".
- E001 on `=> return` could have offered to wrap the arm in braces.

## 4. Guesses
- `use "view" { Gives, Step }`: that an import list names only what is used. Settled by the checker (A005 only says `view` lacks them).
- `pub ui Play` for a builder imported from the package `langplay`. VIEWS.md says only that `ui <B>` for another package's builder is read as that builder's own language. The checker dropped the block, so it settled nothing.
- `.clamped()` on an f64 gives the `progress` range. The drafts say nothing about the type of `progress`.
- Unmarked guesses: the `Work` record is declared in my file as a plain `record` (the draft says "a record the package declares"); and an action's label comes from its `///` line.

## 5. Strains
- The task wants "empty source: say so beside the button", but `.nothing(why:)` shows only after a press. Nothing in the drafts says a button's idle note.
- The one-call action reuses a helper whose result union (`Slice`) has a `more` case it can never get, so one arm is "unreachable".

## 6. What you reached for first
- A recursive walk for the whole tree, then for the node search. I used an explicit stack (`todo`) instead, because a slice must stop mid-tree and because recursion could hit the depth trap.
- A progress callback and a cancel flag. The draft's `.more(progress:)` replaced them.
- A `return` inside a one-line `match` arm (see 2).

## 7. The declaration
`action <name>(st, p[, w: inout Work]) -> Step | Gives` is easy to write, and the label-from-doc-comment rule is easy. I was unsure whether the `///` first line is the button's whole text, and whether an action may share a helper with another action. The page says "`<package>: <label>`", so I wrote labels without the package name.

## 8. What it receives and cannot read
`st`, `p` and `w`. I needed the chosen node, and `st.selected` has it, because `step` keeps the Select input. I did not need the time or the input log. The "state at the press" copy is good: the run moving cannot disturb a slice.

## 9. What it gives
- `.text(name, type, text)` for both files: `parse-tree.txt` and `subtree.txt`, type `text/plain`.
- A number's text goes into the file through plain interpolation (`{t.id}`).
- `.nothing(why:)` for an empty source, no choice and a chosen id that is not in the tree. I never used `.bytes`, `.edits` or `edit(…)`.
- Lines have the form `<indent><id> <rule> <s>..<e> "<piece>"`. Line breaks and tabs in a piece are written out as `\n`, `\r`, `\t`. A root piece is the whole source, so the file can grow with nodes times source length; I did not cap it.

## 10. Slices, time and latency
- A slice writes 40 nodes. The work record (`Work`) keeps the stack `todo` of nodes still to write, the lines made so far, a started flag, the total (counted once with a stack walk) and the count done.
- Progress is done over total, `.clamped()`.
- Cancel needs nothing from my code: the page stops calling. The partial `lines` are dropped.
- The one-call subtree action loops slices inside one call, so it is held to the whole hook budget. A subtree of many thousand nodes could trap `steps` (H013). The draft has no way to ask for more.

## 11. Total and safe
- `removeLast` traps on an empty list. It is guarded by `todo.count > 0` in the loop.
- Tree recursion: avoided, using stacks. The kit's `numbered` does recurse, but that is not mine.
- `slice(s, e)` clamps its bounds, so a stale tree cannot trap.
- `fractionDone` guards total 0.
- An empty source (`st.tree == none`) and `selected < 0` return `.nothing`. A chosen id missing from the tree returns `.nothing`.

## 12. What you would change
1. VIEWS.md: say when a `.nothing` / idle note shows (the task wants it before the press), or add a way to declare it.
2. A statement-match arm with `return`: say in LANGUAGE.md's `match` rule that it needs braces (the draft's snippets show `.ok(<v>) => …`).
3. The `Step`-from-helper pattern: a draft `Step`-typed helper (so `.more` / `.finished` could be built in a checked `fn`) would remove my `Slice` union.
4. Say whether one `Work` type can serve two actions, and what `.more` progress type is.

## 13. Difficulty
2. Everything is plain Bench; the draft's shape was clear. The cost was knowing nothing in an action body is checked.
Counts: peg.bench 159 lines; 3 GUESS lines, 2 STRAIN lines. (scratch-t.bench 161 lines, scratch only.)

## 14. The drafts, rule by rule
- [action.serves]: clear
- [action.decl]: clear
- [action.receives]: clear
- [action.cannot-read]: clear. `st.selected` was enough.
- [action.gives]: clear
- [action.file]: unsure. I did not use it; I do not know if `text/plain` for `.txt` is accepted.
- [action.edits]: clear (not used)
- [action.slices]: unsure. Read: "a record with a default for every field". Did: `Work` with defaults. Wanted: how big a slice may be (the hook budget's number).
- [action.page]: unsure. I could not tell where a note like "empty source" shows before a press.
- [action.failures]: clear
- [rec.match-ends-function]: misled (the arm-return form, see 2)
- [values.recursive-types]: clear
- [list.change], [inout.pass-on]: clear

What I expect the built checker and run to say:
- `use "view" { Gives, Step }`: none once those names exist.
- `pub ui Play` with an imported builder: unsure, possibly an A-code about the builder; I expect none.
- `.clamped()` on `f64` into `progress`: none if `progress` is `f64 in 0...1`; otherwise a range finding.
- `return match … { .more(fraction) => .more(progress: …) … }` in a `Step` action: none.
- The unreachable `.more(fraction)` arm: an unused-binder warning at most.
- H013 `steps` at run time for a very large subtree in the one-call action. I expect none for a few thousand nodes.
- Nothing is run for the actions today; the helpers `wholeSlice` and `subtreeResult` I ran with `wb bench run` on a scratch copy and they gave the right text for an 8-node tree.

# Report

## Difficulty
2. The logic is small; the one real obstacle was typing the growable list as the slot's bounded `list(WORD, 2048)` result.

## What I built
The `layout` lambda in `workbench.js`, written inline in the slot's arrow. It copies the text with `utf16Codes()` and walks the code units with `while` loops. Runs of non-space units (code 32 separates) become words, with `text` made by `fromUtf16Codes`, `start` as the unit index, and `x` as the pen. Helpers are `adv` (table for codes < 128, else fallback), `unit` (read with `?? 0`) and `measure` (sums advances per code point; a surrogate pair counts once, at the fallback). The space advance is `advances[32]` taken from the table argument. No string work is done in JavaScript. No table is written into the lambda.

## What I guessed
- That `advances[code] ?? fallback` in `adv` is the right way to read a possibly-empty item.
- That a lone surrogate unit counts as one character at the fallback advance. The task does not say.
- That a lone high surrogate followed by a non-low unit is one character.

## Where the docs or rules misled me
- idioms.md says a helper may be a top-level function and the lambda calls helpers. It does not say that a helper which returns the growable list cannot be returned as the slot's bounded list. Doing so gave L003 ("growable ... but a layout's result needs ... 2048"). `[...words]` did not fix it either.
- Neither API.md nor lambdas.md says how a growable list becomes the bounded result type. I found by trial that building the list inline in the lambda body, with `return { total, words }`, is accepted.

## Where the kit stopped me
- L003 on the first version, where a helper `layoutText` built and returned the words (see above). I moved the body into the lambda itself.
- No N015 trap was seen in my own runs; I did not see a note from the checker.

## Kit gaps
- The docs do not say how to hand a helper-built growable list back as a bounded list. The smallest change is a sentence in API.md under "A slot's `tier`" saying the list must be created in the lambda itself, or a way to state the bound (for example a typed `list<max>` constructor).

## Checker runs
4 runs. Run 1: L003 at the lambda's return (words growable vs 2048), plus ST180 (no REPORT.md). Run 2: the same L003 after trying `[...words]`. Run 3, after inlining: only ST180. Run 4, with this report: no violations and no `note:` lines.

# The thin slice's prompt, tried blind

*2026-12-01, session 30. Probe 2 of [the thin slice plan](2026-12-01-thin-slice-plan.md).*

**Both Sonnet and Haiku can drive the loop from the prompt alone.** Eight legs, no retries and no diagnostics. Seven did what was asked; one Haiku leg misread the request.

## Method

> **Later, 2026-12-01:** these legs tried an `apply` tool. The prompt now describes one `eval` tool ([kit/agent](../kit/agent/README.md)), which needs its own legs. Both commands below run at `f83a419`; `check.js` has since been removed and `build.js` takes a workbench file.

`node scripts/slice-trial/build.js "<request>" --out <prompt>.md` (30 KB at `e90cc08`), four requests, each to a fresh Sonnet and a fresh Haiku agent that read the prompt and no other file. `apply` was stood in for by `node scripts/slice-trial/check.js <file>`. The integrator diffed every returned file against `examples/survey/workbench.js`.

| Request | Sonnet | Haiku |
|---|---|---|
| Eight samples in a ring, a faster rover | right, 1 call | **wrong**: kept the five old samples and added eight; 1 call |
| Tally and drive buttons under the pictures, a narrow problem list | right, 1 call | right, 1 call |
| A second rover on the same buttons, both taking samples | refused, rightly (the site has one `probe` input) | refused, rightly |
| A sound on each sample, a red trail | refused, rightly | refused, rightly |

Haiku's report said it had "added eight samples", so a person would be told what happened. Nothing checks a request against a result; undo is the remedy.

## What they had to guess, and what changed

| Guess | Change |
|---|---|
| What `speed` and `reach` do: no step code was shown (both ring legs) | The prompt now holds each package's runtime source (35 KB) |
| Whether one Control or output may feed several inputs (both second-rover legs) | Said in the prompt and in [the workbench guide](../kit/workbench/README.md); checked: `wb check` passes both |
| What to do with a request only partly possible | **Decided:** apply the part that can be done and say what was left out. The call is memoryless and the person can undo, so an offer would be lost |
| Whether loops and `Math` are allowed in the file | Said (checked by the prompt builder's author with a `for` loop) |
| Whether a view reads something the file could set (the trail's color) | Said: view modules are not shown, and the file cannot change how a view draws |

The changed prompt was not rerun on blind legs: each change adds a fact or a rule the legs had inferred correctly or asked about.

## Left open

- "Narrow" and share sizes have no unit; legs chose 1 against 6 or 7. Nothing checks how a cell looks.
- The legs could not see the page. Every layout was judged from its text.
- The two-rover request is a real limit of `examples/survey`, not of the prompt: the site takes one probe.

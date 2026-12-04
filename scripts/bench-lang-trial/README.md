# bench-lang-trial

A dry blind trial of draft designs for the Bench language. Each blind leg reads one draft and ports the same JavaScript routine into it. Nothing parses or runs: the port and the leg's report are the data. The principles the drafts answer to are in [the Bench language principles](../../project/2026-12-03-bench-language-principles.md).

## Files

- `drafts/a.md`: strict TypeScript (every program valid TypeScript, meaning what it means as JavaScript).
- `drafts/b.md`: JavaScript with seven tweaks (values copied, one absence `none`, `int`, named string units …).
- `drafts/c.md`: a small language of its own (`fn`, `record`, `if let`, calls on a value).
- `task.md`: the shared task, porting Grotesk's `prims.js` plus `nameOf` and `shape`, with the rules and the report's sections.
- `LEG-PROMPT.md`: the brief each leg gets.
- `legs/<draft>-<model>/`: each leg's `prims.bench` and `REPORT.md`.

## Usage

Dispatch one agent per draft and model with the brief in `LEG-PROMPT.md`, writing to an empty folder, then copy the folder to `legs/<draft>-<model>/`. Blind legs are Sonnet and Haiku, never Opus. Count the marked lines with `grep -c -E "(//|#) *GUESS:" legs/*/prims.bench` (and `DIFFERS:`, `REWRITE:`).

Findings of the first run: [the trial findings](../../project/2026-12-03-bench-language-trial-findings.md).

## Traps

- **A leg's `REPORT.md` write is refused ("Subagents should return findings as text")** → ask for the report as the final message and save it yourself. (confirmed 2026-12-03)
- **Difficulty scores track the model, not the draft** (Sonnet gave 2, Haiku 4, on every draft) → compare marked-line counts and correctness instead. (confirmed 2026-12-03)

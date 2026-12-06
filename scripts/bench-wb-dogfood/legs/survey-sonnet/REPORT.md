# survey-sonnet: the leg's report (condensed by the main thread, session 54)

- **Runs:** 4 check.sh runs (one was a failed sed, not a run): 20 findings, then 17, all stand-in noise. Real findings: A007 on `param(6, …)`/`param(30, …)` (int literals make Param<int>), A065 on `.probe(scout)` in a non-pub `let`.
- **Misleading:** A007 at the top-level param (the task's "reach 6" invites it; should offer `6.0`). A065 contradicts WORKBENCH [wb.part-let] ("pub or not"). Stand-in A007 `Expected int, found Site` at `.part(ground)` especially confusing.
- **Fixes wished:** `6` to `6.0`; add `pub` for A065.
- **Guesses (2):** `overflow: .keepLast` on the taken wire (which to keep is unsaid); tally edge scale `[1.0]`, offset `[2.0, 2.0]` (no cell size given); edge direction c to m.
- **Reached for:** string port names (`"probe.scout"`), `.wire(from: scout.at …)` without `.out`, `.rename("worth", "points")`; WORKBENCH steered off all.
- **Handles:** `ground.in.probe.scout` where `scout` is also a part `let`: does the part shadow the declared name in a handle path? Not covered by [name.place]/[decide.name-vs-local].
- **Wires:** exact match after the rename held (tally takes `at`).
- **Would change:** [wb.part-let] say a name-declaring part must be `pub` (or fix A065); warn on int-literal top-level params; say how `<part>.in.<port>.<name>` resolves when `<name>` is a part; state the unit of an edge's scale between cells and meters.
- **Difficulty 2.** survey.bench 46 lines; 2 GUESS, 0 STRAIN.
- **Rules:** misled: wb.part-let; unsure: wb.handle-miss, wb.wire-options (which record to keep), wb.edge (direction, scale unit); the rest clear. Expects no findings; unsure of `.in.probe.scout` against the part `scout`.

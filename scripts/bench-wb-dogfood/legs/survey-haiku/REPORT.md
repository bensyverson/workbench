# survey-haiku: the leg's report (condensed by the main thread, session 54)

- **Runs:** 2 check.sh runs: 18 findings, then 17 (stand-ins). Real: A065 on `.probe(scout)` in a non-pub `let`; fixed with `pub let ground`.
- **Misleading:** A065 is accurate but contradicts [wb.part-let] ("pub or not"); should offer the `pub` edit. Stand-in A007 at `.part(ground)` and on `.show` items.
- **Guesses (none marked, a process miss):** plate edge `scale [1.0, 1.0], offset [2.0, 2.0]`; page shares 2, 1, 1; reach and speed inline as `param(...)` fields.
- **Handles:** used package-qualified records (`site.Site`, `rover.Rover`) since two packages export `Pos`; labeled record calls.
- **Frames:** the direction of `offset` (the from frame's origin in the to frame?) reads from one sentence only.
- **Would change:** [wb.part-let] say a name-declaring part must be `pub let`; A065 offer the edit; MODULES [settle.program-def] and WORKBENCH say it in one place; what the `.edge` offset is measured from, with an example; stand-in `.part` A007 wording.
- **Difficulty 2.** survey.bench 39 lines; 0 GUESS, 0 STRAIN.
- **Rules:** misled: wb.part-let; unsure: wb.handles (stand-ins), wb.edge (offset direction), wb.frames, wb.frame-path; the rest clear. Expects no findings; weakest on frames.

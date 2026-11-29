**Difficulty: 2 out of 5.**

**Hardest part:** a client language has to know what each package declares, and the kit gives a Grammar no way to read another package's ports, knobs or views. So the refusals for unknown names and wrong sorts rest on a table I copied by hand from the task into `client.grammar.js` (`PACKAGES`). It is a stand-in, not a solution: a new or changed package means editing the language. For the same reason it can't check that wired values are compatible, that linked knobs share a range, or what fields a triggered event needs. These are listed under Gaps in `REPORT.md`.

The Dialect, Grammar and six examples pass `./check.sh` with no violations. Clients 1–5 fit; client 6 partly fits, because its faces and knobs can't follow whichever text the editor is showing. No page was run, so how any client looks or behaves is unverified.

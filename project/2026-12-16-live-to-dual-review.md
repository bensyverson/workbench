# Dual review of the live `to:` commits (2026-12-16)

Leaf `FFx2k5`. Commits reviewed: `3b42fec9` (target entry), `64cd40be` (C adjust), `ed561d1c` (rebuild crossing), `197b424a` (`replayed`). One brief with a "what must never happen" list; a Sonnet (`s-rev`) and a Qwen at high thinking (`q-rev`) reviewed independently; one Sonnet fixer (`s-fix`) took the union. Fix and probes: `382d1bc6`.

| Finding | Finder | Result |
|---|---|---|
| A stepless tick/frame Program with a live target became demand in the C export (re-ran `init`; replay N005). Behind it, `bs_step` recorded a phantom grid instant for such a Program | s-rev | Fixed (`session.rs` `clock_of`, `session.c` `bs_step`) |
| A package edit of a clocked producer "double steps" (n = 6, expected 3) | s-rev, suspected | Not a defect: the edit rebuilds the producer from zero, six ticks follow by 2 s; the probe's expectation was wrong and is rewritten |
| Nothing else; five green tree/wasm/c differential probes (`qrev_diff.rs`), each shown able to fail by editing a record | q-rev | Kept (0.6 s each) |

**Unique finds:** s-rev found the defect; q-rev found none and missed it (it probed demand and clocked-with-step, never clocked-without-step). q-rev's probes are the kept differential tests.

**Not reached by either reviewer:** a part trapping at its rebuild instant, a rebuilt part feeding a param wire, Grip and preview crossings, T advancing 1 ms on a preview, wasm against C on the target entry, `note_replayed` attaching to the last Rebuild entry rather than the one that landed (no path found that makes it wrong).

**Lesson for review briefs:** name a probe matrix (every clock class, with and without a step) when the change branches on a class; the reviewer that read the branch but did not probe the cell missed it.

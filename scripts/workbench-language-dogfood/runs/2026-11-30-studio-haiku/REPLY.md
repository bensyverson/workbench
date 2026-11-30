Difficulty: 3 of 5. Most of the file follows from the pages. Four points had to be guessed: where a mark's start beat comes from, the direction of the `.edge`, the handle spelling in `.leave`, and whether the delayed drum wire needs `overflow`.

**Handed in** (in `leg/`):
- `workbench.js`: two tones, one drum machine and a transport, with marks for all three. The drum wire is delayed one step. The second tone's marks are left unwired. A `wireEach` line covers the rest of the `sends` family. The tempo Control is wired to the transport. A `fit` edge puts the playhead over the marks. The page is two columns: the marks and playhead stacked on the wide side, controls and readouts as tabs on the narrow side.
- `REPORT.md`: the six headings from `task.md`.

`./check.sh` reports 0 violations. That only means the file passes the rule checks, not that it is right. Nothing was run.

**The guess that mattered most:** the pages never say where a mark sits on the beat axis, and `loops` takes no beat argument, so I wrote no beat for any mark. That leaves the sequencer's positions undefined. Nothing in the kit links the tempo or the playhead to the sequencer's playback either, because `loops` has no inputs that could carry them. The report also lists the `compose/README.md` gap: the page is linked but not in the folder, and it would settle the edge direction and the `overflow` question.

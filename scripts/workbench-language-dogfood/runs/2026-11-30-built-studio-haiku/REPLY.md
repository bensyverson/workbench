Difficulty: 3 of 5. The file built and played clean on the first try, but the one-time-axis requirement cannot be met with these packages as given.

**Handed in:** `workbench.js` and `REPORT.md` in the working folder. `./check.sh` passes with 0 errors. The file wires the sequencer to a lead tone, a bass tone and a drum machine, with four marks over an 8-beat ring. The drums get `delay: true`, the other sends are wired with `.wireEach`, the bass sends are `.leave`d, and the page tempo drives the transport. The playhead is stacked over the marks with a `"stretch"` edge, in a two-column page. I did not open the packages' source, only their READMEs and `wb show`.

**Finding:** the sequencer runs at a fixed 4 beats a second and has no tempo input, while the transport at 120 bpm runs at 2. After 2 seconds the marks read beat 9 and the playhead read 4.125, so the playhead does not stay on the marks' time axis, and the page tempo changes only the playhead. I could not see the picture because there is no browser here.

**The guess that mattered most:** the transport README gives no extent for the bar frame in x, and `wb show` does not print extents, so I assumed the bar spans 0 to 8 beats to match the roll. The `"stretch"` scale depends on that assumption, and I could not confirm it. The REPORT.md lists this and the other guesses.

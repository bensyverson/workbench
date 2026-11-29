*The leg's closing reply, from its transcript, saved by the integrator.*

Difficulty: **3 of 5**. `./check.sh` exits 0 and `REPORT.md` is written.

The hardest part was the grip addresses. A drag writes a new radius into the Program text by naming the call as `<tag>.surface#<k>:0.radius`, and the docs don't settle what the tag is for a Program's root call or how `#k` is numbered. Two docs contradict each other on the numbering. I found a working form only by trying variants against the checker: the Program's own name as the tag, with `surface` declared before `param` so the index is the same under either numbering. The Draw points problem came second: a state vector can't feed a `line`'s points, so I rewrote the state as scalar segments. Both are in the report's Docs and Gaps sections.

What's in the folder:
- **`lens/`**: the package, with the Dialect, Grammar, runtime, UI, trace module, glass table, the two prescribed examples and the manifest.
- **`workbench.js`**: a Sonnar glue with the aperture and field controls wired to it.
- **`REPORT.md`**: all nine sections in order.

Three things to know:
- **Known wrong: the aperture form starts at 1.4** even for the f/2 Sonnar, because a control's value is static in the UI (Gap G3).
- **Unknown glass codes fail only at run start**, with a plain error rather than a coded diagnostic, because the Grammar can't see the glass table at build time (Gap G1).
- **I wrote two scratch files outside the working folder** while probing the trace: `/private/tmp/hM86u4-scratch` and `/tmp/hM86u4-haiku-check.txt`. I deleted both, and the report says so.

I did not build the optimizer or the charts, and I wrote no manifest tests. I left `transcript.jsonl`, `stderr.txt` and `wall.txt` in the folder alone.

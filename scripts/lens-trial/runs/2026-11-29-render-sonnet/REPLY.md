*The leg's closing reply, from its transcript, saved by the integrator.*

**Difficulty score: 2** (1 is easy, 5 is could not finish).

The package, `workbench.js` and `REPORT.md` are in the folder, and the final `./check.sh` run reports no violations; the Double Gauss (EFL 99.913, BFL 65.329) and the Sonnar (EFL 100.030, BFL 48.366) match its reference trace. Nothing was opened in a real browser: I checked the cross-section only through my own PNG rendering (the Sonnar not again after the last drawing fix), never looked at the data panel, and never exercised its table edits or "Keep" buttons.

**Hardest part:** getting the field-angle and aperture Controls both to pass the check and to keep their values. Any radius edit restarts the part and loses settings held in run state, so I first used Controls that write into params (`to: "param.…"`). Those persist, but they accepted a record with an unknown field, which the check fails and which looks like a kit defect. Giving such a Control an Event input as well left examples with no playable Controls. I ended up with ordinary Controls, so **the field angle and aperture reset to the Program's values after a radius drag**. The "Keep" buttons are meant to save them into the Program by hand, and the report lists this under Gaps.

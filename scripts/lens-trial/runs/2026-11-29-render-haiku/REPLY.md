*The leg's closing reply, from its transcript, saved by the integrator.*

`./check.sh` still exits 1, so the task is not done. Everything else is in place, and the blocker is a kit behaviour I could not route around without hiding it.

**What passes:** both prescribed examples build and play. EFL and BFL come out at 99.913 and 65.329 for Double Gauss, and 100.030 and 48.366 for Sonnar. Both EFLs are within 0.5% of 100 mm. The radius Grip writes back into the Program's text and the EFL moves when it is dragged. Both Controls change what the view is handed. The view is a declared, pure `render` with a native input bound to a Control.

**What fails:** the fuzzer sends a Control's record with an extra field (`{ value, zz }`), and the kit accepts it. This happens on every part-local Control, in both examples and in the glue. The checker stops at the first failure, so the other 119 interactions have not run.

**Files:**
- `lens/` is the package: the Dialect, Grammar, runtime, UI, `view.js`, the glass table `glasses.json`, and the two examples.
- `workbench.js` is the glue.
- `REPORT.md` has the ten sections R5 asks for, in order.

**Decisions I made:**
- Field angle and f-number are part-local Controls that write back to their params.
- The trace runs in the runtime's `step`, so a param preview recomputes the picture.
- Each radius handle sits at its surface's centre of curvature, a `length` Grip along the axis.

**Other findings:** the docs describe `axis` as a point where the code needs a lambda. Controls given an Event input of their name are not wired from the page in the example check, which contradicts the API page. I reverted that experiment, since it did not help.

I ran `check.sh` seven times, all exit 1. I did not open a browser, so the picture itself is unverified.

**Difficulty: 4 of 5.**

The hardest part was the Controls. Each one has to be playable in the example check and also refuse malformed input. A part-local Control is the only form the example check plays, and that form accepts an unknown field. Giving the Control an Event input, which is the form the controls draft describes, was not played in the examples at all. Either way I could not satisfy both checks, and the kit's own docs do not say how an example's Event-input Control gets its page wire.

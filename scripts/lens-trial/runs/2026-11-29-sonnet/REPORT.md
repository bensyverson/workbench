# Lens Bench report

## 1. Difficulty

**2 of 5.** The documented pieces (Draw stage, Grips, write-back to params and arguments, value outputs) fit the task, and only one type error needed fixing; the thought went into keeping state across a Grip's rebuild.

## 2. What I built

The package `lensbench/` and the glue `workbench.js`.

A Program is one lens, one line per surface, object side first:

```js
lensbench("sonnar")
  .param("field", { value: 10, min: 0, max: 25 })     // half field angle, degrees
  .param("fnumber", { value: 2, min: 1, max: 22 })    // aperture
  .image(36, 24)                                      // imaging area, mm
  .surface(57.0, { thickness: 8.0, glass: "619605", semi: 34.5 })
  .surface(146.3, { thickness: 0.4, semi: 31.5 })     // no glass: an air gap
  ...
  .surface(0, { thickness: 7.5, semi: 15.0, stop: true })   // radius 0: flat
```

The language refuses an unknown glass (E001), a radius smaller in size than the semi-diameter (E002), a wrong surface count (E003), no stop or two (E004), a missing thickness (E005), glass after the last surface (E006) and a missing `field` or `fnumber` param (E007). Three of these (E001, E002, E004) are kept in `refusals/`; I did not prove E003, E005, E006 or E007.

**Using it.** The stage shows the elements, stop, image plane (as tall as the format's diagonal, with ticks at its height), a 7-ray on-axis fan and a 7-ray field fan. Blocked rays are drawn faint up to where they stop. Each curved surface has a Grip near its rim: drag it along the axis and the radius, rays, EFL and BFL follow, and the release writes the radius into the Program. Two Controls set the field angle and f-number, and their release writes the param's value into the Program. A tile shows EFL, BFL, the f-number in use, image height at the field angle, the half-angle the format needs, and a surface table. `efl` and `bfl` are value outputs.

The examples are `double-gauss.js` (EFL 99.913, BFL 65.329) and `sonnar.js` (EFL 100.030, BFL 48.366). The glue plays a small cemented doublet. The optimizer and performance charts are not built.

**What was and was not checked.** `./check.sh` exits 0. I also drew both examples to SVG with a throwaway script that reused the runtime's geometry, and looked at them; that was not the kit's renderer. I did not try the page by hand.

**One thing to look at.** The checker's note says a drag on the Double Gauss's first surface wrote radius 44.4, although its semi-diameter is 44.5 and E002 should refuse that. E002 does fire on a Program written that way (`refusals/tight.js`). I could not tell whether a slot `check` sees a Grip's overridden argument, or whether the checker's drag skips the build. If it is the former, kit/define's "the Grammar's bounds still refuse a bad one" does not extend to slot checks, and the page could accept such a radius. The runtime clamps the drawn arc, so it would not crash.

## 3. Where the trace lives

- `lensbench/trace.js`: the paraxial y-nu trace (EFL, BFL, stop height), the exact meridional trace and the ray aiming.
- `lensbench/lensbench.runtime.js`: calls it, and turns the result into state (outputs, polylines, Grip positions).
- `lensbench/glasses.js`: the glass table.

The trace is in the runtime's side because it needs loops, `Math.sqrt` and early exits, and nothing in it is a lambda a Program writes. The table is a JS module, not a data file, because the Grammar's check must refuse an unknown glass at build time and a check cannot read a data file. The runtime imports the same module, so there is one copy. Its values are copied by hand from `prescriptions/glasses.json`.

## 4. Where the docs misled me

- `docs/kit/API.md` (Seams, "Pairing" and "A picture on the wire") with `docs/kit/draw/README.md`: they say a point output's state is a declared `vector(2, "f64")`, so I stored polyline points as a list of my vector type. A Draw `line` op refused it: `L003 This is [pt; 64], but field 'points' needs [[f64; 2]; 9007199254740991]`. A `list(list("f64", 2), 64)` works. The docs should say a nominal vector in state is not an op's point (or the kit should accept it). The max in the message is also noise.
- `docs/kit/API.md` (`defineUI`, `defineRuntime`): neither says that a Grip's preview rebuild runs `init` again and loses state. `docs/kit/run/README.md` does. My first design held the field angle and aperture in state from Event inputs, so any radius drag would have reset them while the Controls still showed the person's values. I saw this before writing code, and made them params.

## 5. What I guessed

- That a Control with `to: "param.<name>"` and no Event input of its name is a fair way to "set the field angle and aperture", and that the glue then needs no wire. The task says the glue "wires what a person plays"; there is nothing to wire here.
- That a Grip's argument address for a root slot is `arg.<program name>.surface#<n>:0`. The checker's note confirms it.
- That a Program name with a hyphen is fine in that address and as a part name.
- That a slot `check` may call `ctx.error` with the letter E.
- That `slots: {}` is allowed for a Dialect with no lambdas, and a state list may hold lists of lists.
- That a `demand` clock suits a part that only reacts to param changes and rebuilds.
- How a part-local Control shows its current value. Its `value` is static (10 and 2), so on the Double Gauss, declared at f/1.4, the f-number form may show 2. I could not confirm either way.
- Design choices: stop opening computed paraxially from the f-number and capped at the stop's `semi`; EFL and BFL are 0 for an afocal lens; the view's scale follows the lens's length and heights, with the back space in steps, so a drag rarely rescales it.

## 6. APIs I fought

- **Points in state for Draw builders** (above): one rewrite of the types.
- **Grip `length` is linear in its target.** A radius moves the rim very nonlinearly. I computed `axis` as d(sag)/d(radius) per Grip and clamped it away from 0. The rim follows the pointer only to first order, and a short drag on a flat-ish surface changes the radius a lot.
- **State lost on rebuild** (above): changed the design from Event inputs to params.

## 7. Gaps

- **Data files at build time.** Needed: the glass table as `glasses.json`, with unknown names refused. As far as the docs show, Grammar checks and `environment` cannot read it; only the runtime has `ctx.files`. Smallest change: give slot and construct checks `ctx.files`.
- **Live catalog.** The sketch prefers fetching a real catalog. I found no documented way for a package to fetch, or for a host to supply data after load. Not built. Smallest change: a data source the host resolves and passes as a file.
- **A Control's value from the Program.** Needed: the field and f-number forms starting at the example's values. Smallest change: for `to: "param.<name>"`, let `value` be left out and show the param's.
- **Grip on a nonlinear quantity.** Needed: dragging curvature (1/R), so a surface can pass through flat. `kind: "length"` edits the target linearly, and radius jumps from +∞ to −∞ at flat. Flat surfaces therefore have no Grip. Smallest change: a Grip value lambda from the pointer position to the target's value, `(item, point, s) => <number>`.
- **Bounds that depend on other arguments.** "|radius| ≥ semi" cannot be a Grammar bound; I used a check (see the open question in section 2).
- **A value output with no value.** An afocal lens has no EFL, and `f64@mm` cannot say so; it gives 0. Smallest change: allow an optional quantity seam.
- **State kept across a rebuild.** Smallest change: let a runtime's `init` receive the previous state on a rebuild.

## 8. Docs I could not reach

None needed. For R1: beyond the listed files, I also printed `check.sh` and `hash.sh` themselves (both in my folder). They name paths outside it, which I did not open.

## 9. Checker runs

4 runs of `./check.sh`.

1. 4 violations: K012 (both examples, carrying L003) and L003 (the glue), all the points type.
2. No violations.
3. No violations, with the E002 refusal added.
4. No violations (final, after removing scratch files).

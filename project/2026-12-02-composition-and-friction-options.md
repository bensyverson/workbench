# Composition and friction: behaviors wanted, options, a staged path

*2026-12-02, session 35. Following [dogfooding](dogfooding.md): behaviors first, then every way to enable each, then what covers several, then weighing, then a recommendation. Inputs: [the glue findings](2026-12-02-composition-glue-findings.md) (seven legs) and the three completeness builds (Lens Bench, playground, FM synth; their `REPORT.md` files under `examples/gallery/`). This replaces the glue findings' "Recommendation" section, which converged too early.*

## 1. What people (and models) wanted

Stated as behaviors, apart from anyone's syntax. Legs' names for the thing are in parentheses.

| # | Behavior wanted | Seen in |
|---|---|---|
| B1 | Two instances of one part feed one consumer | T1 (two rovers), T4 |
| B2 | A part remembers something between steps, outside any package | T2, T1, T4 (`.next`, `{state}`) |
| B3 | A value is adapted or computed between two parts | T1, T2, T3 (glue) |
| B4 | A number held once is used in several places (a base speed, a face's x-height) | T2, Grotesk |
| B5 | A view draws data from several parts | T3 (one chart, two fans) |
| B6 | A person sees a derived readout | T3, T4 |
| B7 | A log holds text | T4 |
| B8 | Two instances do not fight over keys | T1-haiku, two-rovers build |
| B9 | A package can do something its author did not plan, without a fork | T1, T3, T5 |
| B10 | Interacting with a package's data is cheap to check: tests see data files, a bound input costs one check not a rebuild per value | playground G1, lens gaps 1 and 2, FM gaps 5 |
| B11 | The page offers a declared action, and structural edits (add or remove a call) | FM gaps 2 and 6, lens 5, playground G7 |
| B12 | Marks, a caret, and dynamic options inside text and choice Controls | playground G4 to G6 |
| B13 | An unframed view fills its cell as documented | playground G3 |

## 2. Ways to enable each (diverge)

**B1, B8 (many instances).**
a. A package declares an input as a family (done for the site; the author opts in).
b. Fan-in on Event inputs, merge by instant then wire order.
c. A value input with `many: true` (a list of values in wire order).
d. A workbench-level `repeat(part, names)` that stamps out instances and their wires.
e. Documentation only: show the family pattern in START.md, since models reached for it unprompted.
f. For keys: a Control declared per instance (`each`), or a workbench-level key map that rebinds a part's keys.

**B2, B3, B6, B7 (state, adapt, readout, text).**
a. A glue part: typed ports, a CPU-tier step lambda, state, an optional readout.
b. A `derive` on a wire: a pure lambda over the wire's record (no state), covering B3 and B6 without a new part kind.
c. A `previous`/delayed read: `delay: true` already gives the last instant's value, which covers some memory.
d. Packages ship small standard parts (`log`, `counter`, `hold`) instead of glue.
e. Let a package expose a `summary: str` output (B7) and a view show it.
f. Bring strings to the CPU tier (B7 in glue) — deferred, large.

**B4 (a number once).**
a. A workbench or Program `const` the Grammar can reference by name.
b. A face-level default a child inherits (Grotesk).
c. A param a part's lambdas and a Grip can both read.
d. A wire from a param to an input (a param wire exists: `.param`).

**B5 (view over many parts).**
a. A workbench-level view that reads several parts' states.
b. A package view reads its own declared inputs, so a package takes another's output as an input (T3-haiku's route, which works today, at the cost of a package change).
c. Stack views with a frame each (blocked where a view declares none).
d. A glue part may declare a view.

**B9 (extend without a fork).**
a. Authors opt in with families and `many`.
b. An overlay extension: adds ports with inert defaults, state and a view beside the package; the base step is untouched.
c. A sweep: the base step runs once per member of an input.
d. A wrapper: code before and after the base step.
e. A cheap fork: copy a package, keep its hash and name, record the original (the already-ruled backstop).
f. Reshape: split a package into pieces that compose.

**B10, B11, B12, B13 (friction).** One option each, since they are defects, not designs: pass data files to package tests; judge each distinct markup once and bound inputs by their ends and nearest step; a generated button per declared action; set height on `wb-view` for an unframed view; later, insert and remove edits, ranges over a text box, state-driven options.

## 3. What covers several

- **Authors opt in, with families (B1 a, B9 a)** is built and works for B1, B8 (with an `each` Control), and part of B9. It needs no kit mechanism, and the survey shows it. The cost is that the author must foresee the need.
- **A derive on a wire (B3 b)** covers B3 and B6 and most of T2 with no part kind and no state; **delayed reads (B2 c)** cover a good share of B2. Together they might make a full glue part unnecessary, which fits the smaller-surface rule better than the glue part.
- **Packages that take another package's output as an input (B5 b)** covers B5 and most of B9's T3 case with a package change. It is the same move as the site's family: the package, not the workbench file, is where the extension lives.
- **A cheap fork (B9 e)** covers whatever the rest cannot, and is ruled already. Making it cheap (a one-line copy that records its original) may do more for B9 than the extension mechanism.

## 4. Weighed against our goals

| Option | Legal programs keep meaning | Surface | Checkable and replayable | Distance to the original's freedom | A model finds it obvious |
|---|---|---|---|---|---|
| Author-declared families | yes | none new | yes | low (the author's foresight) | yes (T1-haiku wrote it unprompted) |
| Fan-in on Event inputs | yes | a rule relaxed | yes | low | no (6 of 7 legs found it irrelevant) |
| Derive on a wire | yes | one wire option | yes (pure, in the CPU subset) | medium | likely |
| Glue part | yes | a new part kind | yes (CPU tier) | high | yes, but legs invented its state shape three ways |
| Overlay or sweep extension | yes by design | a new file kind | yes if hashed apart | high | unknown (T5 invented a route) |
| Cheap fork | n/a (a new package) | a command | yes | highest | n/a |

## 5. Recommendation, staged

1. **Fix the defects (B10, B11 part, B13) now, as one kit-friction batch.** They are small, they cost every builder time, and three agents each reported the same ones: tests see data files; one judgment per distinct markup and a cheap bound-input rule (so `wb check` on FM synth is not nine minutes); a generated button per declared action; the unframed-view height. No design is needed. This unblocks demo-complete examples.
2. **Document the family pattern** (B1 e) in START.md and API.md with a placeholder, not an example (models copy examples), and add a keyed-Control note for B8.
3. **Try a derive on a wire** before a glue part (B3, B6, B2 via delay), in the next dogfood batch, with the T2, T3 and T4 tasks again and the non-game legs. If a pure, stateless derive plus delayed reads cover most of what legs wrote as glue, glue is not needed; if state is still wanted, specify it then, with the three shapes the legs invented as the options.
4. **B5:** let packages take another package's output as an input (already possible), and write a worked pattern in the docs; decide a workbench-level view only if the pattern is too heavy in the next batch.
5. **B9:** make a fork cheap first (the already-ruled backstop), then try one overlay extension on one real case (the lens `fan` taking a second fan) before a general mechanism.
6. **Defer** strings in the CPU tier and structural edits from the page (B7, B11 part, B12) until a showcase needs them; both have an un-park trigger in the backlog.

## Decisions made without Ben

| Call | Passed over | When that would be right |
|---|---|---|
| Fix the friction defects before any composition mechanism | start with glue | if composition is more urgent than the examples' cost |
| Try a derive on a wire before a glue part | build glue as drafted | if legs insist on state across steps |
| Make fork cheap before an extension mechanism | build the overlay first | if extension is wanted by people who will not fork |

# Programs and handles on the built kit: six blind legs

*2026-11-29, session 21, leaf `6fLk0v`. The packet, its check and the records are in [scripts/holder-dogfood](../scripts/holder-dogfood/README.md) (`built/`, `runs/2026-11-29-built-*`), all from commit `dd88f56`. Run: `scripts/holder-dogfood/built/run.sh <dir> <orbits | sheet | bench> <sonnet | haiku>`. Cost, turns and time are each record's `metrics.json`. Read by the integrator from each leg's `REPORT.md` and composing files; the legs' package code was not read line by line, and nobody checked by hand that what each run computes is what its task asked.*

## The answer

**Stage 2 holds on the built kit. All six legs finished with 0 violations and 0 warnings, and every leg that wrote a language took the other language's Program and handles as values.** None fell back to a name in text. `orbits` and `sheet` are the legs that are not a workbench.

| Leg | Writes | Its difficulty | Cost |
|---|---|---|---|
| bench, Sonnet | 3 composing files | 2 | $0.55 |
| bench, Haiku | 3 composing files | 2 | $0.13 |
| orbits, Sonnet | a `to`-family holder and 3 files | 2 | $0.70 |
| orbits, Haiku | the same | 3 | $0.39 |
| sheet, Sonnet | an `each`-family holder and 3 files | 2 | $0.79 |
| sheet, Haiku | the same | 3 | $0.40 |

What `6fLk0v` asked to watch:

- **Programs and handles or text:** values, all four holder legs.
- **A held Program's record:** both sheet legs needed a face's weights at check time, found there is no `record`, and added a `declared` output to `face` (Sonnet a `list<f64, 64>`, Haiku a string, because a list needs a max).
- **`each` and `to`:** orbits used `to`, sheet used `each`, with no leg building fixed ports.
- **`.wireEach`, `.leave`, each wire:** both orbits legs used `.wireEach` (with one named `.wire` for the delayed member); both bench legs wrote one `.wire` per member so that each delivery is on a line.
- **The uncovered-member warning:** read, and quoted with its fix, by the legs that met it (S126).
- **What no declared output could carry:** a consumer's per-step max on an Event input and its step length (both orbits legs copied them from the instrument's runtime or README).

## What the legs agree is missing

1. **Nothing shows what a run did** (all six). `wb run` prints which parts ran, not a state, a record or a Kernel's output, so no leg could confirm a delivery, a line break or a delay. Three legs built temporary packages that threw or logged to find out. This is the strongest finding, and it is what the lab CLI's `show` is for (leaf `n7MhDc`).
2. **A holder cannot be tested in its package** (all four holder legs). A package example imports only its own package (K007), so no `tests` entry can hold another language, and none of the four packages has a test. Recorded in `D2DeV2` and `nUxZkw`.
3. **An `each` family has no one-line wiring** (both sheet legs). Each face is written three times (`.face`, `.part`, `.wire`), and wires swapped between two faces check clean, since the seams are identical and nothing ties a member to the Program it is named for. Open for Ben, below.
4. **What `delay: true` does to an Event** (three legs). Fixed at once.

## Messages and pages that misled

| Found by | What | Done |
|---|---|---|
| orbits, Haiku | API.md's import list leaves out `program`, `handle`, `seamProblem`, `defineRuntime` | fixed |
| both bench, orbits Sonnet | delay's length and whose step it is | fixed in compose/README.md |
| both sheet | a bad face name gives a second error, D037, at the Grammar's own line | filed |
| orbits, Haiku | a misspelled orbit also reports the real orbit as unused | filed with the row above |
| sheet Sonnet, bench Sonnet, orbits Sonnet | S113 does not name the held face's output; S103 gives no usable fix; S202 does not name the marked input; N002 tells a Program's author to edit a runtime | filed |
| orbits, Haiku | "add the Program 'rings' holds" reads as naming the wrong Program | filed with the row above |
| orbits, Haiku | a hand-written check with no `tip` prints no fix | no change: the Grammar's author's omission |

## Changes to the design

None. The pages change as above. `wb`'s next verbs move up: a run nobody can look into is the first thing every leg hit.

## Open for Ben

- **Should the glue wire an `each` family in one line, and should a member refuse an output that is not its namesake's?** Recommendation: not yet. Wait for a second workbench that needs it; the explicit lines were readable, and a namesake rule would refuse a deliberate redirect.
- **Should an Event delay take a length** ("one beat late")? Recommendation: no. A sequencer can say it in its own language.

## What this does not show

- Whether the runs compute the right thing: the check plays 4 s and reads only diagnostics.
- A page edit of a held call: the legs had no browser.
- A holder holding a holder.

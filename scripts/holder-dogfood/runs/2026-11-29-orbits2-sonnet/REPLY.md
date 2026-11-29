I've written the Dialect, Grammar, runtime, three example files and `REPORT.md`. Nothing could be run, so all of it is checked by reading only.

**Difficulty score: 3 out of 5.**

**How the language says what it sends and takes, how each delivery is written, and why:** orbits takes nothing and declares one output that follows the Program, `play: { to: "instrument" }`. That gives one Event output for each instrument input a marker names by handle, as in `.marker("pulse", 0, beat.in.hit, { drum: "kick" })`. I chose this over fixed `note` and `hit` ports or an `each` family because any kit language that takes events can be an instrument, each with its own record shape, and a wrong instrument or input is refused by the draft's handle checks. File 1 delivers nothing, so it makes no sound on its own. File 2 uses a single `.wireEach(score.out.play)`, since the markers already say where everything goes. File 3 adds `.wire(score.out.play.beat.hit, beat.in.hit, { delay: true })`, which puts the one late delivery on its own visible line, and `.wireEach` carries the two tones as before.

Three limits to know about (details in the report):
- **Defaulted values must be written out.** For example, `velocity: 1` is required on every note. The draft asks the runtime to fill in an instrument's defaults but gives it no way to read them.
- **A missing delivery is only a warning.** If `.wireEach` is deleted, something a marker plays reaches no instrument and the file isn't refused, although the task asks for that.
- **`bend` can't be played by a marker.** It is a value input, and the draft's per-input outputs only send events.

I also assumed that a part's audio is heard without any wiring, and that `delay: true` means exactly one step late. Neither is stated in the pages I had.

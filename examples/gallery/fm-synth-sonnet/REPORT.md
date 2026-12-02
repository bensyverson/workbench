# REPORT: an FM synthesizer workbench

`./check.sh` is clean: one `kit gap` line each for live audio (G1) and the page having no button for a file action (G2), which are not failures.

## What I built

Package `fm/` (about 450 lines in 12 files) and `workbench.js`.

- `fm.dialect.js`: no lambdas. The run's state (voices, a copy of the patch for the views, the phrase) and the Event input `note` (`{ note, velocity, on }`).
- `fm.grammar.js`: the Program's constructs: `param`, `env`, `op`, `mod` (one call per edge), `heard`, `phrase`. Its root check refuses a cycle (A001), no heard operator (A003) and too many operators (A002).
- `graph.js`: the topological order. The Grammar uses it to find a cycle and the renderer to compute modulators first.
- `mathk.js`: `sin`, `exp`, `pow2` and the pitch formula in the kit's subset.
- `patch.js`: a plain patch, made from a record (`render.js`) or from the run's state (the views).
- `synth.js`: the sound as `task.md` defines it, in blocks of 128 frames.
- `render.js`: `render(record, notes, { frames })`.
- `fm.runtime.js`: a demand clock. On a note on, it steals the oldest voice when the `voices` param is full. A note off marks the voice released.
- `fft.js`, `picture.js`: a radix-2 FFT, and the "Sound" view (waveform and spectrum, drawn from the patch in the state).
- `wav.js`: the file action. It writes the RIFF/WAVE header and 16-bit PCM by hand.
- `fm.ui.js`: ten knobs (ratio, level and feedback for each operator, via `each` Controls) plus a sample-rate knob, all with `to`, so a release writes back into the text. It also declares the action and the layout.
- `examples/` (four Programs), `refusals/cycle.js`, and one manifest test (`steals-oldest`).
- `workbench.js`: an electric-piano patch, `.clock("none")`, shown through the part's own layout.

Not built: the computer keyboard, an on-screen keyboard and Web MIDI. See Kit gaps; a Control on an Event input broke the checker.

## Where the algorithm lives

The graph is written in the Program as calls: `.op("m", {...}, "amp")` declares a node, `.mod("m", "a")` is an edge ("m modulates a"), and `.heard("a")` marks an operator as heard. Slot `mod` takes two `ref("op")` arguments, so a misspelled operator is B003 with a did-you-mean. `fm.grammar.js`'s root `check` runs `order()` from `graph.js` and gives A001 for a cycle, self-modulation included (use feedback for that). `refusals/cycle.js` (`a→b`, `b→a`) is in the manifest's `refusals` with code A001. The rewiring edit is one line: `fmRewired.js` is `fmPair.js` with `.mod("m", "a")` changed to `.mod("m", "c")` and the Program's name (two lines in `diff`).

## Where rendering happens, and how it fits a workbench with no clock

- **State:** the voice list (declared max 16), a counter, a copy of the patch and the phrase. No sample is state.
- **Rendering:** `render.js`'s `render()` calls `renderPatch()` (`synth.js`). It is a pure function of a record and a note list. It never touches the run.
- **Who calls it:** the checker, the "Sound" view (which renders from `snapshot.state` through `patchOfState`) and the `.wav` action.
- **What I found out:** with `.clock("none")` the run makes one instant at 0 and then steps only when an input arrives; T is a count of inputs, not seconds (`workbench/README.md`, "The clock"; `run/README.md`, "A demand part"). Nothing in that clock can ask for N samples. So the runtime is a demand part (`clock: () => ({ demand: true })`). It steps only on a `note`, and its state records who is playing. Audio is a function of the Program and a note list, called outside the run, so the run's hashes never cover samples. The state hash already includes the voices, which is what replay needs.
- **Cost of the choice:** the voice list is the note-on bookkeeping, not what is sounding. Nothing frees a voice when its release ends, because a demand run has no time to ask. A released voice stays in the list until the oldest-steal removes it, whereas `render` frees a voice at 0.0001.

## Sine

I wrote `sin`, `exp` and `pow2` in `mathk.js` and `render` uses no `Math.sin`, `Math.exp` or `Math.pow`.

- `sin` takes an angle in turns (a note's phase counter, so no digits are lost to a huge radian count), reduces it with `Math.floor` to -pi..pi, folds it to -pi/2..pi/2 and sums an 11-term Taylor series.
- `exp` reduces by `Math.floor(x / ln2 + 0.5)`, sums a 16-term Taylor series, and scales by 2^k with repeated doubling and halving.
- `pow2(x)` is `exp(x * ln2)`. The pitch is `440 * pow2((note - 69) / 12)`.
- Besides plus, minus, times and `Math.floor`, the renderer also uses division, `Math.round` (note times) and `Math.min`/`Math.max` (clamp). All of them are exact or correctly rounded in IEEE 754.
- `picture.js` still uses `Math.sqrt` and `Math.log10` to draw dB. The view is drawing only, not state, so replay does not depend on it.
- I did not compare my `sin` against `Math.sin` by hand. `check.sh` passed its own reference numbers.

## Live audio

None here. Proposal on top of this slice:

- **Worklet:** an `AudioWorkletProcessor` module in the package, imported by the host. It would import `synth.js` (pure, no kit imports) and call a block renderer in 128-frame blocks. `renderPatch` is already organized that way, but it currently keeps its voices in a closure; a worklet needs the same loop with the voice list as a persistent object, which is a small refactor of `synth.js`.
- **Clock:** the worklet owns `.clock("audio")`. The run stays a demand part, and the audio clock is only the time base for note times (the worklet's sample count).
- **Notes:** the page posts each `note` record to the worklet by message port, stamped with the audio sample index it should start at. The run still receives the same record for the voice list and hashing. Deriving that stamp from the log's `$T` is the host's job.
- **Patch changes:** a knob edit rebuilds the record, and the host posts the new patch to the worklet.
- **From the kit:** an audio clock and runner (S122 today), a host hook that creates the worklet from a package module, a way for a part's output to reach it as data (a `patch` value output), and a clock-to-sample-time mapping for notes.

## Where the documents misled me

- `API.md` says a Control's `each` function takes "the built record". It does, but it never says the record is the same as `.build()` gives or that the Control's `to` address tag is the Program's name. I used `arg.<record.name>.op#<i>:1.<key>` from `define/README.md`'s `s.op#1:1.ratio`. It worked, but I did not find that sentence until I searched.
- `START.md` and `API.md` suggest a `record` Control and `triggers` Control are how a person plays notes. The checker failed when I declared any Control on an Event input; the docs do not say that is a problem (see Kit gaps).
- `package/README.md` says `scripts/pkg/hash.js` writes `files`. It also rewrites the manifest's formatting, so a `sed` edit to the manifest after `./hash.sh` did not match.
- The triggers Control's `first` key is listed in the table but never explained.

## What I had to guess

- That `.step` before output is the envelope order (level at the first sample is already one step up from 0), and that a note's `t` for the phase starts at 0 at its start sample.
- That a voice "busy" means any of its envelopes is still at or above 0.0001 after release.
- That a note off should mark a voice released and not remove it.
- The WAV length: last note end plus `ln(10000)` release time constants of the longest release, so every voice has fallen below the busy threshold.
- The `triggers` Control's `first` (index to MIDI note) and `midi: { notes: true }`: I never got to test them.
- `each` Controls' `to` address: `arg.<program name>.op#<index>:1.<field>`.

## Kit gaps

- **A Control on an Event input broke the checker.** I added a `record` Control (`note`, then `pad`) and a `triggers` Control (`key`) for an on-screen keyboard. Each time, `./check.sh` handed `render` the record `{"name":"page"}` for the example Programs (T704, T711), and the action step crashed with `Cannot read properties of undefined (reading 'sampleRate')`. Removing the Control fixed it. I cannot say whether the kit or the checker is at fault (I may not read either). A Program that is meant to be played has no safe way to declare its keyboard Control. Smallest change: say in the docs how a part's record is found once a page Control exists, or have the checker pick the part by Dialect name.
- **No computer keyboard, on-screen keyboard or Web MIDI as a result.** The `triggers` Control would give all three, but see the previous item. A `record` Control cannot take computer keys at all. Smallest change: `keys` and `midi` on the `record` kind, or a `note` kind with the `{ note, velocity, on }` record built in.
- **A button sends a press and no release** (`API.md`, "Every record sent is delivered"), so an on-screen key plays a note on and never a note off.
- **A declared action has no button on the page** (the checker's G2), so a person cannot save the `.wav` from the page yet.
- **No live audio** (the checker's G1). See Live audio.
- **A step cannot ask for seconds.** A demand part has no time, so a runtime cannot free a voice when its release ends. Smallest change: pass the instant's time in seconds to a demand part under `.clock("none")`, or a clock that ticks only while a voice sounds.

## Difficulty

3 of 5. The hardest part was that `./check.sh` crashed in a place I could not read, and the cause (a Control on an Event input) was only visible by deleting things one at a time. After that the DSP and the Dialect were straightforward; the docs for `each` Controls, write-back and the action's arguments were enough once I found them.

# Task: an FM synthesizer workbench

You are building a **workbench** for one person's idea, with the Workbench Kit as it is today. The kit's pages are in `docs/` (start at `docs/kit/START.md`, then `docs/kit/API.md`). Your folder holds `check.sh`, `hash.sh`, `wb.sh`, `rules.md` (read it first) and this file. You write a package folder and `workbench.js` beside it, and `REPORT.md`.

## The idea (Ben's sketch, quoted)

> #### What:
> This DSL defines a language for realtime FM synthesis. The user can set things like sample rate, bit rate, number of voices, and so forth.
>
> #### Who:
> Musicians and sound designers
>
> #### How they interact & what they see:
> It would be cool if we can create a cool-looking VST style “plugin” UI that allows the user to modify the FM parameters. There should be some way to trigger notes using the keyboard, as well as an on-screen keyboard. Super bonus points if we can plug in to Web MIDI. This example will stress-test whether we can generate and emit audio.

## What is not available: live audio

**There is no live audio today.** The kit has no audio runner: `.clock("audio")` is refused (S122), no AudioWorklet host exists, and nothing you write will make a sound in the page. Do not try to build one. This first slice is everything that can run today: a Dialect, a Program, a runtime that renders samples **on demand** into a plain array, a picture of the sound, knobs, and a `.wav` file a person could play outside the page. In `REPORT.md` say how live audio would be done on top of what you built: where the worklet would live, which clock it would own, and how notes would be posted to it. That proposal is a deliverable, and the checker cannot judge it.

## What to build

1. **A Dialect and Grammar for FM synthesis.** Operators that make a sine, each with a frequency **ratio**, a **level** and a **feedback**. **Envelopes**, exponential ADSR. An **algorithm** that says which operator modulates which, and which are heard, **declared in the Grammar as a graph of operators** (a cycle is refused by your Grammar with a code of your own, and the package says so with a manifest `refusals` entry at `refusals/cycle.js`). A Program also declares a **phrase**: a few notes, as data.
2. **Voices.** The run keeps the voices as a **state list with a declared maximum**. When more notes arrive than the `voices` param allows, the **oldest voice is stolen**.
3. **A renderer.** A runtime function that renders N samples **on demand**, in blocks of 128 frames (the size a worklet would call you with), into a **plain array of numbers**, for a given list of notes. Samples are not state: the run checks and hashes its state at every instant, and one instant per sample would grow memory without end. Find out how rendering on demand fits a workbench whose clock is `"none"` (`docs/kit/workbench/README.md`, "The clock"; `docs/kit/run/README.md`, demand parts), say what you found in `REPORT.md`, and pick the design that fits.
4. **A picture of the sound**: a view that draws the **waveform** and a **spectrum**. There is no FFT in the kit: write one, or use a DFT of a window. The picture follows the patch (a different patch draws a different picture).
5. **A Controls panel with knobs** bound to operator parameters, so that turning one writes the number back into the Program and changes the sound.
6. **A file-export action** that gives a **`.wav`** (a `Uint8Array`: you write the RIFF header yourself; 16-bit PCM) of the Program's phrase, so a person could hear it outside the page.
7. **`workbench.js`**: a workbench file that plays one patch of your package on the page.

Not asked, and welcome if you have room: notes from the computer keyboard, an on-screen keyboard, Web MIDI. The checker does not play them.

## Interfaces the checker calls

The checker calls these by name. Everything else (the Dialect's vocabulary, the Grammar's methods, the Controls, the views) is yours to design.

- **One package folder** in your folder (its name is yours), with `wb-package.json`, and **`workbench.js`** beside it that imports the package by its folder's name.
- **`render.js`** at the package's root, a module of the package, with a named export `render(record, notes, { frames })`:
  - `record` is a Program built by your Grammar (what `.build()` gives). `notes` is an array of `{ note, velocity, start, duration }`: `note` a MIDI note number, `velocity` 0 to 1, `start` and `duration` in seconds.
  - It returns a **plain array** (`Array.isArray`) of exactly `frames` finite numbers in -1 to 1: mono, `frames` samples from time 0, a pure function of its arguments.
  - The sample rate is the Program's **`sampleRate` param** and the voice count its **`voices` param**: the record's `params.sampleRate.value` and `params.voices.value`.
  - Two calls with the same arguments give the same array; rendering `n` frames gives the first `n` samples of rendering more; a render never depends on an earlier one.
- **An Event input named `note`** on the part, with a record `{ note: f64, velocity: f64, on: bool }` (a note on when `on` is true, off when false), and a **state list named `voices`** whose items each have a numeric `note`, in the order the notes arrived (oldest first).
- **Four example Programs**, in the manifest's `examples`, at these paths. Each declares params `sampleRate` (44100) and `voices` (4), and a phrase of at least one note. How each is written is yours:
  - `examples/oneOp.js`: one operator heard alone, ratio 1, level 1, feedback 0, an envelope with attack 0.02 s, decay 0.05 s, sustain 0.5, release 0.1 s.
  - `examples/feedback.js`: the same operator with feedback 1, and an envelope with attack 0.005 s, decay 0.05 s, sustain 1, release 0.1 s.
  - `examples/fmPair.js`: three operators on that second envelope: `a` (ratio 1, level 1), `m` (ratio 3, level 1) and `c` (ratio 6.5, level 0.5), no feedback. **`m` modulates `a`.** `a` and `c` are heard; `m` is not.
  - `examples/fmRewired.js`: `fmPair.js` with **one edit: `m` modulates `c` instead of `a`**. The two files differ in a line or two (the checker counts them).
- **The file action**: the UI declares an action with `gives: "file"`; it gives `{ name, type, bytes }`.
- **A refusal** at `refusals/cycle.js` in the manifest's `refusals`.

## What the sound is

So that a program can check it, the sound is defined, not left to taste.

- **Pitch.** A note's frequency is `440 * 2^((note - 69) / 12)`. An operator's frequency is its ratio times that.
- **An operator** makes `out = envelope * level * sin(phase + modulation + feedback * previousOut)`, where `phase` is `2 * pi * frequency * t` in radians, `modulation` is the sum of the current `out` of every operator that modulates it (radians; its level and envelope are in `out`), and `previousOut` is this operator's own `out` one sample earlier. Modulators are computed before the operators they feed, in every sample.
- **The envelope** is exponential. It starts at 0 when the note starts. Each stage moves the level toward a target by a one-pole step per sample, `level += (target - level) * (1 - exp(-1 / (time * sampleRate)))`: the **attack** toward 1 with its time as the time constant, handing over to the **decay** when the level reaches 0.999; the **decay** toward the sustain level; the **release**, from the level where the note ends, toward 0. A stage time of 0 jumps to its target.
- **Voices.** A note starts at sample `round(start * sampleRate)` and ends at `round((start + duration) * sampleRate)`, where its release begins. A voice is busy until its release is below 0.0001. A note that finds every voice busy **steals the oldest** (the one that started first), which stops at once, with no release.
- **The mix.** `sample = clamp(0.5 * sum over voices of (velocity * sum of the heard operators' out), -1, 1)`.

## Sine, and replay across browsers

Replaying a run across browsers wants every number the run computes to come out the same everywhere. `Math.sin` is not required to round the same in every engine, so **the kit would want your sine written in the kit's own subset** (plus, minus, times, `Math.floor`), not taken from `Math.sin`. The checker does not require it. **Say in `REPORT.md`'s Sine section whether you did it**, and how, or why not.

## What `./check.sh` does

It loads your package as the page loads it (every error diagnostic fails: type errors in lambdas, the kit's checks of your UI, views and manifest) and plays `workbench.js`. Then it judges, with its own DFT and its own reference numbers:

- `render` is deterministic, block-size independent and shaped as above, and renders two seconds quickly, in bounded memory.
- `fmPair.js` shows the lines phase modulation makes (the carrier and sidebands at the Bessel amplitudes of an index of 1, the third operator alone), and nothing else; `fmRewired.js` shows the lines its algorithm makes, differs from the pair, and is a line or two's edit of it.
- The envelope's attack, sustain and release match the definition; the feedback Program's harmonics match it.
- More notes than voices drop the oldest, in `render` and in the run's `voices` list; the run's state holds no samples.
- The file action's file parses as 16-bit PCM WAV of the Program's rate and length, and changing the `sampleRate` param (written back into the text) changes both.
- At least three of your knobs change the sound when written back into the Program; a view draws a waveform and a spectrum that follow the patch.
- Nothing uses the network or a Node built-in.

It does **not** judge: that the picture looks right (only that it has the shapes of a waveform and a spectrum and follows the patch; a person looks at a screenshot), that a custom-element view works (nothing runs one outside a browser), live audio, and anything in `REPORT.md` but its sections.

**Kit gaps.** Where the kit cannot express something this task asks for, say so and keep what you can: the checker prints the gaps it knows as `kit gap` lines, which are not failures, and a gap you meet that it does not list goes in `REPORT.md`'s Kit gaps section: what you needed, and the smallest change that would let you say it.

`./hash.sh <package folder>` rewrites the manifest's file hashes after any edit. `./wb.sh` is the kit's `wb` command that START.md and API.md call `<kit>/scripts/wb/wb.js` (`./wb.sh check <target>`, `./wb.sh run workbench.js --state`, `./wb.sh preview <target> <view>`).

## Hand in

The package folder, `workbench.js` and `REPORT.md` (`rules.md`, R5), with `./check.sh` clean or its remaining violations named in the report. Then reply with how hard it was (1 easy, 5 very hard) and the hardest part.

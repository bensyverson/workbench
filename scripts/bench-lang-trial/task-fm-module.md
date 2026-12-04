# Module task: the FM synth

Define the language of an FM synthesizer as a Bench module, `fm.bench`, and write one Program in it, `epiano.bench`.

## What the workbench is

An FM synth makes a sound from a few **operators**. Each operator is a sine wave at a multiple (its **ratio**) of the note's pitch, scaled by its **level**. An operator can **modulate** another, bending its phase by an **amount**, and that is what makes the sound bright or metallic. The operators a listener hears are the **carriers**. Each operator follows an **envelope** that shapes its loudness over the note's life: attack, decay, sustain and release. A Program is one patch, plus a short phrase of notes to audition it with. A person also plays the patch live from the keyboard.

## What a Program declares

- **Settings, once, required:** sample rate (a whole number, 8000 to 96000, usually 44100), voices (a whole number, 1 to 16: how many notes sound at once), bits (a whole number, 4 to 24, usually 16), gain (0 to 1, usually 0.45), transpose (−24 to 24 semitones, usually 0), stretch (0.25 to 4, a time scale for the phrase, usually 1).
- **Envelopes**, any number, each with a name: attack and decay (0 to 10 seconds each), sustain (0 to 1), release (0 to 10 seconds).
- **Operators**, at most 8, each with a name: ratio (0 to 24), level (0 to 8), feedback (0 to 4, usually 0: the operator modulating itself), detune (−100 to 100 cents, usually 0), velocity sensitivity (0 to 1, usually 0.5), and the envelope it follows, by name.
- **Cables**, any number: one operator modulates another by an amount (0 to 8).
- **Carriers**: at least one operator, by name, is heard.
- **The phrase**: at least one note, each with a note number (0 to 127), a velocity (0 to 1), a start and a duration (0 to 60 seconds each).
- **A velocity curve, new in this version, optional:** a function from a key's velocity (0 to 1) to a loudness (0 to 1). Without one, loudness is the velocity.
- **A brightness param, new in this version, optional:** a number a person changes with a slider while playing, 0 to 2, that scales every cable's amount. The sound is made by a library renderer that reads it from the Program; your step does not use it.

## What the check refuses or warns about

Beyond what the types refuse:
- **Error:** an operator modulates itself through a cable (say to use its feedback instead), at that cable.
- **Error:** the cables form a cycle. `order(ops: [OpName], cables: [Cable]) -> [OpName]?` gives the operators in an order where every cable goes forward, or `none` when there is a cycle.
- **Warning:** every carrier has level 0, so the patch is silent.
- **Warning:** an operator's pitch on the phrase's highest note (after transpose) is above half the sample rate, so it will alias. Say which operator, its pitch in Hz, and the note's name. `opHz(ratio: f64, detune: f64, noteHz: f64) -> f64`, `noteHz(note: f64) -> f64` and `noteName(note: f64) -> String` give them.

The library functions are in `pitch.bench` (`noteHz`, `noteName`, `opHz`) and `graph.bench` (`order`). `graph.bench` is a file of your own module: it `use`s `OpName` and `Cable` from `fm.bench`, so declare `Cable` there as a record with `from`, `to` and `amount`, and `order` takes it as given.

## What runs

- **The clock:** it steps only when an input arrives.
- **The state** holds the voices a person is playing: each voice's note, velocity, whether its key is still held, and its age (a count that never repeats). It holds at most 16 voices. It also counts the notes played so far, and keeps a copy of the patch's operators, envelopes, cables and phrase for the views, which draw them. (The views are written separately in JavaScript; you don't write them.)
- **One event input, `key`:** a key going on or off, as `{ index, on, velocity }`. The note is 48 plus the index. At most 32 arrive per step.
- **A key on** adds a voice. When the voices are full (the settings' voice count, at most 16), the oldest voice is dropped first. Its velocity is the velocity curve applied to the key's velocity.
- **A key off** marks the first held voice with that note as no longer held.
- **Two value outputs:** how many voices are sounding, and whether any key is held.
- **The text:** one line naming the Program, its operators with their ratios (a carrier marked `*`), its cables, and the voices' notes (a released voice marked `~`).

## The Program: `epiano.bench`

An electric piano named `epiano`: 6 voices, gain 0.4, everything else in the settings at its usual value. Two envelopes: `body` (attack 0.003, decay 1.4, sustain 0.1, release 0.35) and `tine` (attack 0.001, decay 0.25, sustain 0.05, release 0.2). Four operators: `a` (ratio 1, level 1, velocity sensitivity 0.6, body), `m` (ratio 14, level 1, velocity sensitivity 0.8, tine), `b` (ratio 1, level 0.7, detune 4, velocity sensitivity 0.6, body), `n` (ratio 1, level 0.9, velocity sensitivity 0.4, body). Cables: `m` into `a` and `n` into `b`, each by 1. Carriers: `a` and `b`. The phrase: notes 60, 64, 67 and 72 at velocities 0.8, 0.7, 0.75 and 0.9, starting at 0, 0.5, 1 and 1.5, each lasting 0.5 except the last, which lasts 1.5. A velocity curve: the velocity raised to a power that a param sets (0.5 to 3, starting at 2). A brightness param starting at 1.

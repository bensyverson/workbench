# Page task: an FM voice, heard

Write `fm.bench`: a package, in one file, of a small FM synthesizer voice bank that a page plays as sound. A person presses keys on an on-screen keyboard or a MIDI keyboard and hears notes while turning knobs that change the sound as it plays. This is not a game; it is a part that makes sound.

There is **no fixture**: you write the whole package in your one file (a builder, a state, a `language` block, and what the drafts ask for the audio). Your file is the only file you write (plus `scratch-<anything>.bench` files).

## What to build

1. **A Program** with the knobs of a two-operator FM voice, each a param a person can move while it plays: the modulator's frequency ratio to the carrier's, the modulation index (how much the modulator bends the carrier), the output level, and how fast a note dies away after its key is let go. The sample rate and the block size are the Program's too, with values you choose and explain.
2. **A key input.** Keys arrive as records that say which key (a note number), whether it went down or up, and how hard. At most four notes sound at once; a fifth key takes the place of the oldest. A key up lets its note die away at the Program's rate; a key down starts a note again from its start.
3. **The voices.** Each sounding note keeps its own carrier phase, modulator phase and loudness. Sound is made the way FM does it: the carrier's phase is moved by the modulator's output scaled by the index. The note's pitch comes from its note number (a note number is a half step; 69 is 440 Hz) and the ratio.
4. **The audio out**: at each step the part fills one block of samples of its stereo or mono output, as the draft says, so that all the notes sound together, never louder than the device's full scale however many keys are down.
5. **A meter.** The part also gives a value output that a view could draw as a level meter: the loudest sample of the last block.
6. **No NaN, no click on a held note, and a total step.** A key number or a param at the end of its range, an empty key list and a block with no voice sounding must all be safe.

The check script looks for the audio clock, an audio output parameter of `step`, a write into that output's samples and a key input.

## What you hand back

`fm.bench` and your report. Read `rules.md`; the audio does not parse yet, so the check script and the checker cannot run your step, and your report is the data. In its last section also write the one line a workbench file would hold to make your part's output the workbench's sound, and what you expect the checker to say of it.

# COMPLETE: what a person experimenting with FM synthesis expects

Written before building (2026-12-02), from the domain: Chowning's FM, the DX7 and its descendants, and what a browser FM toy such as a DX-style editor offers. Not derived from the first trial leg's feature set. "Check" says how each item is tested by hand or by `wb`.

## Sound model
1. **Several operators (up to 8), each a sine** with a frequency ratio to the note. Check: a patch with 6 operators builds and renders.
2. **An algorithm**: any acyclic modulation graph, carriers (heard operators) chosen, each cable with its own amount. A cycle is refused with a clear message. Check: `refusals/cycle.js` fails A001.
3. **Self-feedback** on an operator (saw-like to noise-like). Check: feedback 0 vs 2 changes the spectrum.
4. **Per-operator output level** (which is also the modulation index of a modulator) and **velocity sensitivity**. Check: two velocities give two loudnesses and brightnesses.
5. **Frequency ratio and fixed frequency**: ratio mode (harmonic and inharmonic ratios) and a fixed-Hz mode (for noisy or metallic partials). Check: fixed 0 means ratio mode.
6. **Detune in cents** per operator. Check: ratio 1 vs ratio 1 at +7 cents beats.
7. **A separate ADSR envelope per operator** (shared by name between operators is fine), with clear time meaning (a stage's time is to within 0.1% of its target). Check: an envelope picture matches the rendered waveform.
8. **Polyphony** with a voice limit and voice stealing (oldest first); overlapping notes mix. Check: a test in the manifest.
9. **Global settings the spec names**: sample rate, bit depth (really applied), voice count, master gain, transpose, time stretch.

## Playing and composing
10. **Notes with pitch, velocity, start and duration**, edited as a phrase; pitch in MIDI numbers shown as note names. Check: sliders change the phrase text.
11. **Play from the computer keyboard and an on-screen keyboard; Web MIDI notes** (a triggers Control). Check: `wb run` with key records changes the voices.
12. **Hear it**: an audio player for the rendered phrase (render-to-buffer, not live). Check: the page has an `<audio>` with a valid WAV.
13. **Export a .wav** with the chosen bit depth and sample rate, from the page (a download link) and as a declared action. Check: header bytes and length by node.

## Seeing it
14. **Waveform** of the whole phrase, with note boundaries, a zoomed window of a few cycles, and a clip indicator with the peak level.
15. **Spectrum** (magnitude in dB over a labeled frequency axis) at a chosen time, with the note's harmonic ruler so inharmonic partials stand out.
16. **Algorithm diagram**: operators as boxes, cables with amounts as arrows, carriers marked, feedback marked.
17. **Envelope picture** per operator over a note with its release.

## Editing and learning
18. **Every number is editable from the page** (sliders writing back into the Program text), and the algorithm itself can be rewired from the page (cable source and target), not only by editing text.
19. **Presets** that sound like known FM timbres (electric piano, bell, bass, brass, organ, marimba, clav, a metallic gong, a feedback lead, a pad), each readable as a short Program.
20. **The Program text is the patch**: it can be read, edited and shared as text, and a bad edit says what is wrong and how to fix it.

## Edge cases
21. **Refusals and warnings**: no carrier, a cycle, too many operators, an operator above the Nyquist frequency for a note (an alias warning), an out-of-range value. Check: `wb check` reports codes.
22. **Silent and extreme values behave**: level 0, velocity 0, zero-length envelope stages, duration 0, ratio 0, sample rate 8 kHz, more notes than voices, output above full scale (clamped and flagged).

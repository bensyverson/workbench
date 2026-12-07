# fm-sonnet report

(Saved by the main thread: the harness refused the leg's own Write. Text as the leg returned it.)

check.sh passed (all passed, exit 0) after 4 runs. fm.bench: 197 lines, 1 GUESS, 0 STRAIN.

## 1. Runs
4 runs. (1) 2 EXPECTED, 1 PROBABLE FALLOUT, 1 REAL: A084, `ui` block needs `use "view"`; added it. (2) 1 REAL: A009, `midi: .(channel: 0)` outside `int in 1...16`; changed to 1. (3) all passed; then fixed `clampTo` mapping a non-finite final sample to -1.0 instead of silence. (4) all passed. EXPECTED: A033 (`.audio` not a Clock case), A002 (`Mono`). PROBABLE FALLOUT: A026 on `audio.samples[i] = f32(s)`.

## 2. Misleading diagnostics
- A026 "A computed property cannot be assigned." on `audio.samples[i] = ...`: fallout from unknown `Mono`, but reads as if a list in a record cannot be assigned by index. Should say `audio`'s type is unknown.
- A084's tip `use "view" { Node, View, el, text }` names things not used; a bare `use "view"` suffices.
- A009 is clear, but VIEWS.md never says a MIDI channel is 1 to 16 (1-based). Cost one run.

## 3. Fixes wished for
A084: an edit inserting `use "view"` after the edition line. A009: an edit to the nearest in-range literal.

## 4. Guesses
GUESS: whether a `.triggers` record's `index` is the note number or counts from 0 at `first` ([control.kinds], [control.devices] say "notes from `first`"). Assumed note number. Unmarked: left `t: Time` out of `step` ([port.time] says optional).

## 5. Strains
None marked. Near: Param fields take no default ([settle.param-call]), so four knobs are four required Program steps. MIDI velocity-0 note-on vs separate `on`/`velocity`: treated `on` as truth.

## 6. Reached for first
Web Audio gain/oscillator chain with ADSR (wrote one-pole exponential attack/release); per-voice arrays and `for ... of` (fixed list of four `Voice` records); voice queue push/shift (an `order` counter); MIDI library (`440 * pow(2, (n - 69) / 12) / rate`); `Stereo` (chose `Mono`).

## 7. The declaration
`.audio(rate: p.rate, block: p.block)` and `audio: inout Mono` quick to write. Rate/block are Program fields with the clock's own ranges. Port named `audio`; page doesn't say any name is allowed.

## 8. Receives / cannot read
Step gets `st`, `p`, `notes: [Key max 16]`, the `Mono` output (`block` zeros). Wanted: sample count so far (LFO, click-free restart), a note's age in samples, per-sample param values. No keys-down list; voices kept in state.

## 9. Gives
`f32` per sample by index; silence is zeros; clipping avoided by construction plus a final clamp; non-finite sum -> 0.0.

## 10. Slices, time, latency
48000 Hz, block 256 (5.3 ms), four voices; ~175 ms key-to-ear with the page ring. T never read.

## 11. Total and safe
Key `int in 0...127`; empty lists guarded; every param through `clampTo`, release floored at 0.001 s; phases wrapped `x - floor(x)`; `st.order +| 1`; exponential envelopes and one-pole smoothing; ratio change keeps phase; re-pressed key resets phases, keeps envelope.

## 12. What you would change
1. VIEWS.md [control.kinds]/[control.devices]: say what `.triggers` `index` is, and that the MIDI channel is 1 to 16.
2. MODULES.md [audio.output]: show one `Mono` write (`<port>.samples[<i>] = <s>`); say whether the port name is free.
3. MODULES.md [builder.param]/[settle.param-call]: say a Param field cannot be left unset, and why.
4. A kit helper for "finite and held to a range".
5. WORKBENCH.md [wb.audio]: show which port name `play:` takes.

## 13. Difficulty
2 of 5.

## 14. Rule by rule
All audio.* rules, wb.audio, port.events, port.out, lang.clock, lang.state: clear. [audio.output]: clear, missing port-name freedom and a `Mono` example. [control.kinds], [control.devices]: missing (`index` meaning, MIDI channel range, `first` mapping). [builder.param]/[settle.param-call]: unsure.
Predicted: no findings once `.audio` and `Mono` exist (A026 goes away); no A086 for `.triggers` Key; none of H011, H012, H013, N006, N025, S122, S201.
Workbench line: `.clock(.audio(play: voice.out.audio))`, expected no finding.

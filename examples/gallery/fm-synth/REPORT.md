# REPORT: the FM synth, completed

Built by a Sonnet agent against `COMPLETE.md` (22 checkable items, from the domain) on 2026-12-02, from the trial sketch `fm-synth-sonnet`. Difficulty 3 of 5.

## What it is

Up to 8 operators (ratio, level as modulation index, feedback, detune in cents, fixed-Hz mode, velocity sensitivity), per-operator ADSR, modulation cables with amounts (`.mod(from, to, amount)`, `.heard(op)`), 13 presets, a `triggers` Control (25 computer keys, MIDI notes), one `.settings({...})` call (sample rate, voices, bits, gain, transpose, stretch, probe, window). Views: Sound (audio player, `.wav` link, whole waveform with note bars, zoom, spectrum with harmonic ticks, clip count and peak), Algorithm diagram, Envelopes, and a Patch panel with a tab per operator whose sliders write back into the text; cable ends can be rewired from the page (only acyclic ones are offered). Errors A001 to A003 (cycle, too many operators, no carrier); warnings A004 (an operator above Nyquist on the highest note) and A006 (silent patch).

## COMPLETE.md

All 22 met or partly met; none outright unmet. Partly: 11 keys and MIDI (declared, wired and tested by manifest records; page behavior unverified), 12 hearing it (the rendered `<audio>` loaded the WAV locally; not checked in the artifact; not live), 13 export (declared and tested; no page button). Nobody has listened to a preset, so 19 (presets sound as named) is met in intent only.

## Gate

`wb check <workbench> --wall-guard 900` has 0 errors, 13 examples, 2 refusals, 2 of 2 tests; it took **9 minutes** on a loaded machine. **At the default 60 s guard `check` exits 3** after a few presets (gap 5). `npm test` and typecheck pass; `gallery.json`'s test needs a `preset` entry's path to be the package folder.

## Kit gaps, with the smallest change

1. **Live audio (G1):** the audio-runner design (S122). Meanwhile the Sound view renders the phrase to a buffer.
2. **No page button for a `gives: "file"` action:** a button per declared action.
3. **The artifact `downloads` allowlist excludes `.wav`:** add `wav`; the data-URL link may be blocked by the artifact sandbox (untested).
4. **A panel is handed no argument ranges:** the snapshot carries each argument's declared bounds, or `slider({ range: "arg.<address>" })`.
5. **Panel-send judging is expensive and silent:** every slider value is judged by rebuilding the Program (every step up to 512 steps, ends plus first step above). Roughly 15 s per example here. Judge the ends and the nearest step only; name the panel and the count in the guard message.
6. **No add or remove of a call from the page** (a cable, an operator, a note): an edit kind that inserts or deletes a call.
7. **A `render` view's cost:** it runs for every key, drag and check; a module-level memo keyed by what is drawn was used (is that allowed by W006?).
8. **A demand part has no time,** so a voice's release end is invisible.

## Decisions in the build

Dropped `whole` on `note` and `transpose` (forced by gap 5; allows quarter tones); `Math.sin`, `exp` and `pow` are used since samples are not state; one `settings` call replaces per-preset `param` slots.

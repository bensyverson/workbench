# DMG audio: beeps, one part, and a shorter ring

*2026-12-15, leaf `byKkNJ`. Why: DMG shipped silent, which Ben called a notable oversight (2026-12-14). Figures come from `cargo test -p wb-cli --test it -- dmg_audio metronome` and `node scripts/audio-lag/measure.mjs` ([README](../scripts/audio-lag/README.md)).*

## What was built

- **Both games beep from their rules.** The `dmg` package has `sound(&next, .square | .noise, <hz>, <frames>)` (`types.bench`: `Wave`, `Voice`, `World.voices`, at most 8) and `sound.bench` mixes the voices into the block a frame makes. Whack-a-mole: a hit is a square at 1175 Hz for 6 frames, a miss is noise, game over a 196 Hz square. Coil: eating is a square at 880 Hz, dying noise. Voices fade out linearly and live in the `World`, so they are hashed state and a replay hears the same sound.
- **One part, not two (probe answer).** A language has one `clock`, and an audio clock must pair with an audio output. `.audio(rate: 48000, block: 800)` is a step every 800/48000 = 1/60 s exactly, which is the game's frame, so **the screen and the sound are one part on one clock**. `dmg_audio::one_part_holds_the_screen_and_the_sound_since_a_frame_is_a_block` pins it (60 frames after one second). Passed over: a `.tick` game part wired to an audio synth part (a second package, a workbench file for every game, the page opening a workbench instead of a Program; events across the wire cost a frame of delay). Cost of the choice: **every Dmg program is an audio program** (the output is in `step`'s signature), so every game waits for the first gesture to run, and a silent game still plays 800 zeros per frame. Un-park the two-part route if a game must run before any click or must not open an audio context.
- **Until the first click** the page shows the game's first frame under the "Click to start" cover (`web/lock-overlay.js`) that the pad's key Control already raises; the first key or click unlocks it, and a key pressed to unlock is stamped at the first block, so it is heard. No new page element was needed. Passed over: a caption in the game ("PRESS A KEY"): it would be wrong the moment the cover goes.
- **The ring is the page's setting today:** `page.html?audio-ring=<ms>` (`web/boot.js`) becomes `ringSeconds` in `createAudio`'s environment; `format(rate, channels, block, ring)` takes the run's own ask (not yet sent by anything), and the person's number wins over it. The ring stays a time, at least two blocks (a 800-sample block floors it at about 33 ms).
- **A non-game serves it:** `examples/metronome/metronome.bench` (a tick each beat, `crates/wb-cli/tests/it/metronome.rs`), measured below; `web/test/audio.test.mjs` tests the setting with no program at all.

## Stopped, with a recommendation: a workbench declaring its ring

The brief's stop rule applies. The run must tell the page, so the clock case and the format cross crate APIs: `Clock::Audio { rate, block }` and `AudioFormat { rate, block, channels }` in `wb-run`, `Request::AudioFormat` in `wb-abi` (`[AUDIO_FORMAT, rate, channels, block, 0, 0, 0]`: slot four is free), the checker's `Clock` case, `web/relay.js`. Smallest design:

> `.audio(rate: <int>, block: <int>, ring: <int ms> = none)` (`int in 10...1000`). The run puts `ring` in the spare slot of `AUDIO_FORMAT` (0: none); `relay.js` hands it to `audio.format` as seconds (already built). The page keeps the floor of two blocks, and a person's `?audio-ring` wins over the workbench's ask. The default stays 170 ms. A game writes `ring: 40`, a metronome nothing.

Options passed over: a `.settings(...)` field on the Dmg builder only (the DMG special case Ben ruled out); a workbench-file `.audio(ring:)` beside `.clock` (`[wb.clock]` has no audio case, and the ring is the audio part's own); a per-package page flag (a JavaScript escape hatch); deriving the ring from the block (hides the dial). Needs: a leaf for the crates (bench-check, wb-run, wb-abi, wb-core, MODULES.md `[audio.clock]`, `[audio.ring]`) with TDD. Un-park: when Ben accepts the clock syntax.

## Measurements (Brave 159 headless, `wasm-dev` core, `file://`, M5 Pro, default output; `node scripts/audio-lag/measure.mjs --html mole.html --rings 0,60,40,25 --trials 6 --stalls 5`)

| Ring | Key to sound, ms (6 presses) | Underruns, 5 s quiet | Underruns, 5 stalls of 100 ms |
|---|---|---|---|
| default (8192 samples, 170 ms) | 168 to 181 | 0 | 0 |
| 60 ms | 59 to 75 | 0 | 64 |
| 40 ms | 35 to 48 | 0 | 108 |
| 25 ms (floored at two blocks, 33 ms) | 32 to 48 | 0 | 118 |
| metronome, default / 40 ms | n/a (no input) | 0 / 0 | 0 / 119 |

An underrun counts a 2.7 ms render quantum, so 108 over 5 stalls is about 60 ms of silence a stall. A second run: default 171 to 187 ms, 0 stall underruns; 40 ms 37 to 53 ms, 101 stall underruns. The lag is the software part: add `outputLatency` (16 ms here) and the key event's delay; the press is a pointer press, since a CDP key press did not reach the game (README trap, unsolved and not tried again after the window fix).

**What it means:** a shorter ring buys about 130 ms of lag (a key to a beep in about 45 ms) and costs a gap whenever the page's main thread stalls for longer than the ring. Chromium behaves as WebKit did in the spike: the worker feeding the worklet does not protect it. A game page that keeps its main thread free (the run is in a worker) can take 40 ms; a page with an editor open and typing is the risk. Recommended game default: 40 ms.

**Not measured:** Safari and WebKit (Ben owes the run: open the page as `mole.html?audio-ring=40`, press the on-screen A, read the status line's underruns); Firefox; a real keyboard; a stall's effect while the game itself is busy; Bluetooth output; ears (clicks below the counter); the C export (out of scope).

## Findings

- The game's `ring` of 8192 over an 800-sample block is ten frames: the screen runs ahead of the sound by up to 170 ms (`[audio.views]`); at 40 ms it is two.
- Rendering 800 samples a frame for an active voice in the interpreter is the cost of a beep, and the silent frame skips it (an empty voice list).
- `expect audio=` lands a `wait` on a whole block (0.78 s reads as 0.75 s), so a window's edges move by up to 1/60 s.

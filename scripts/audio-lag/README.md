# scripts/audio-lag: key-to-sound lag and underruns of a bundled page

`measure.mjs` (leaf `byKkNJ`, [the DMG audio design](../../project/2026-12-15-dmg-audio-design.md)) opens a bundled workbench page in a headless Chromium-family browser (Brave by default) over the DevTools protocol, with no dependency, once per audio ring depth (`?audio-ring=<ms>`, `web/audio.js`; 0 is the default, about 170 ms). Per depth it prints one JSON line:

- `quietUnderruns5s`: underruns while the game plays untouched for 5 s (the status line's count).
- `keyToSoundMs`: per trial, the audio-clock time from the pointer press (the page's `pointerdown`, read as `ctx.currentTime`) to the first sound the page's worklet plays after it, seen by a tap worklet the script adds. It is the software part: add `outputLatency` (printed) and the event's own delay.
- `stallUnderruns`: underruns after the given number of 100 ms busy loops on the page's main thread.

```
cargo build --release --target wasm32-unknown-unknown -p wb-wasm   # or the wasm-dev profile
cargo run -p wb-cli -- bundle examples/dmg/mole.bench --wasm <wb_wasm.wasm> --out mole.html
node scripts/audio-lag/measure.mjs --html mole.html --rings 0,60,40,25 --trials 6 --stalls 5
node scripts/audio-lag/measure.mjs --html metronome.html --rings 0,40 --trials 0 --unlock ""   # a page with no input
```

`--browser <path>` picks another Chromium-family binary, `--key <label>` the on-screen button a trial presses (default `A`: the mole game's whack), `--unlock <label>` the one the first click lands on (default `B`; empty clicks the page). A trial presses START first and waits, since a mole game that ended on its misses ignores a whack.

## Traps

- **Every trial reports no sound** → the button is outside the headless window (a default window is 800 by 600 and the pad sits below it): the script asks for 1400 by 1100; keep the window flag when adding another.
  (confirmed 2026-12-15)
- **A pointer press that releases at once does nothing** → the pad's `hold` needs a moment between press and release; `tap` waits 120 ms. (confirmed 2026-12-15)
- **A keyboard press (`Input.dispatchKeyEvent`) of X did not whack** → unsolved: the script presses the on-screen A with the pointer, which reaches the run the same way. (confirmed 2026-12-15)
- **Sound before the trial's whack is counted as the answer** → a mole that expires unhit also makes noise; the tap's onsets are paired with the first one at or after the press, so a trial can read a little short when one lands just after it. Read the spread, not one trial. (confirmed 2026-12-15)
- **WebKit (Safari) is not measured here** → `sleepy` is WebKit but headless and takes no DevTools protocol; the spike's own page is the way ([the audio spike](../../project/2026-12-07-audio-out-spike.md)). (confirmed 2026-12-15)

# wav: encode and decode WAV files, in Bench

`use wav { encode, decode, Wav }`. A WAV file in, samples out, and the way back: `encode` writes 16-bit PCM under a 44-byte header, `decode` reads PCM 8, 16 and 24-bit and 32-bit float. Samples are interleaved, one `f64` a channel, each in -1...1. A bad file is a failure value that says what is wrong, never a trap. Written entirely in Bench, so it gives the same samples on every engine.

`wav` is built into the checker, as `csv` and `png` are (`crates/bench-check/src/builtin.rs`): `use wav` needs no `packages/` folder, in `wb`, in the page and in an artifact. After editing `wav.bench` here, `wb package hash bench/packages/wav` refills the manifest; the checker holds the new text at its next build.

```
use wav { encode, decode, Wav }

fn render(secs: f64, rate: int) -> Bytes fails {
  var samples: [f64] = []
  for i in 0 ..< rate * int(secs) {
    samples.push(0.5 * sin(2.0 * pi * 440.0 * f64(i) / f64(rate)))
  }
  return try encode(samples, rate, 1)          // a second of A at half volume
}

fn loudness(file: Bytes) -> String fails {
  let w = try decode(file)
  return "{w.rate} Hz, {w.channels} channels, {w.samples.count} samples"
}
```

## API

| Name | Does |
|---|---|
| `encode(samples: [f64], rate: int, channels: int) -> Bytes fails` | samples to a 16-bit PCM WAV, one call |
| `decode(file: Bytes) -> Wav fails` | the whole file in one call |
| `Wav { rate, channels, samples }` | the decoded file: rate and channels from the fmt chunk, samples interleaved |

Failures are `String`s that say what is wrong: "the sample rate must be above zero, not 0", "the data chunk declares 4294967295 bytes, over 2 GiB of samples".

**Encoded:** 16-bit PCM, little-endian, under a 44-byte header (fmt tag 1, one fmt chunk, one data chunk, no metadata). Each sample is clamped to -1...1 and rounded to nearest with halves to the even neighbor; -1 maps to -32768 and 1 to 32767. **Refused, with a failure value:** a rate of zero or less, no channels, a sample count that is not a whole number of frames, a sample that is NaN or infinite, and an encode whose data would pass 4 GiB (or 2 GiB, past what a `Bytes` can hold).

**Decoded:** PCM 8, 16 and 24-bit and 32-bit float, little-endian; WAVE_FORMAT_EXTENSIBLE whose subformat is PCM or float; unknown chunks are skipped, an odd-sized chunk's pad byte included. 8-bit is unsigned (128 is silence); each PCM sample is divided by its full scale (128, 32768, 8388608) to -1...1. **Refused, with a failure value:** a file that is not RIFF/WAVE, a missing fmt chunk, a fmt chunk too short (under 16 bytes, or under 40 for an extensible one), a missing data chunk, an unsupported format tag (ADPCM, A-law, mu-law...) or bit depth, zero channels or rate, a rate past an `int`, a data chunk whose declared size runs past the end of the file or over 2 GiB, and a data chunk ending mid-sample. The RIFF size field is not trusted: the file is walked chunk by chunk, so a hostile header (a declared size of 0xFFFFFFFF) fails like any other and never traps.

## Files

`wav.bench` is the whole package. Only what `export` marks is the package's API.

## Sizes and budgets

A call's default budget is 10,000,000 steps and cells. A sample is one cell in a `[f64]` and two bytes out, so the input bounds the encode: two minutes of 44.1 kHz mono (5,292,000 samples) renders and encodes on the C engine in **0.101 s wall** (M5 Pro, wb debug build, 2026-12-11), needing **11,000,000 steps** — 10,500,000 traps `steps`, 11,000,000 writes the file; the render loop's sine and the encode share the count. macOS `afinfo` reads the result: 1 ch, 44100 Hz, Int16, 120.000000 sec, and its first six samples match a Python `wave` read exact. Decode holds the samples it reads and refuses past 2 GiB of data bytes; encode caps at what a `Bytes` can hold, 2 GiB.

## Tests

[`bench/tests/wav/tests.bench`](../../tests/wav/tests.bench) has the checks; `crates/wb-cli/tests/it/wav_package.rs` runs each on the tree walker, the IR, the LIR and wasm, and wants every list empty. The hand-built files (a 24-bit one with unknown chunks around the data, an extensible one, a lying header) are built inside the test file, not committed.

## Traps

- **A round trip is not bit-exact** -> encode scales by 32767 and decode divides by 32768, so compare within a step of full scale, as the tests do. (confirmed 2026-12-11)
- **`slice(from, to)` takes absolute ends, not a length** -> `b.slice(40, 4)` of a 44-byte file is empty, never a trap; write `b.slice(40, 44)`. (confirmed 2026-12-11)

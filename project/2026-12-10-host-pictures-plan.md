# Pictures in and out on every platform: `host.image` (2026-12-10)

Ben, 2026-12-10: pull `Decode` and `Encode` forward from stage 6, given a clear answer for platforms other than the web. This is that answer. **Ben ruled the two dependency questions at the end (2026-12-10).** Evidence: [the stage 2 dogfood](2026-12-10-stage-2-dogfood-findings.md), finding 1.

## What a Program sees

The draft's records, unchanged (`scripts/host-draft/host.bench`): `Decode { blob, fit }` answers with `Picture { width, height, rgba }`; `Encode { picture, format: .png | .jpeg, quality }` answers with bytes for a `Save`. Both are requests with outcomes, as `Save` is, so they take as long as they take without a step budget. `fit` bounds the long side, so a page can ask for a screen-sized copy.

**The contract on every place that offers it:** PNG and JPEG, both ways. Any other format a place happens to read (WebP, HEIC) is a bonus; elsewhere it is `.failed` with a reason.

## Who does the work

| Place | Decode and encode | Offered |
|---|---|---|
| Browser page and artifact | the browser (`createImageBitmap`, `OffscreenCanvas`) | yes |
| Headless `wb run` | Rust, inside `wb` | yes |
| C command-line export (stage 4) | C code compiled with the export (see Ruled, below) (the platform function, as for blob reads) | yes |
| Native app (stage 6) | the system's picture library (ImageIO on Apple) | yes |
| ESP32, Game Boy | none | no: the target profile refuses a Program that needs it |

## Replay and parity

A decoded `Picture` is an outcome, so it is logged like any other input, and a replay reads the log rather than decoding again. Two places may decode one JPEG to slightly different pixels (rounding, color profiles). PNG without a color profile is exact everywhere. Parity tests compare engines on one logged picture, not decoders with each other.

> **Corrected (2026-12-11, building step 2):** in a browser "PNG is exact" holds for opaque pixels only. The browser path reads and writes pixels through a canvas, which keeps colors premultiplied, so a partly transparent pixel is rounded, more the clearer it is (Brave: alpha 128 came back exact, `10 20 30 3` came back `0 0 0 3`). Headless `wb` is exact. `bench/HOST.md` `[host.decode]` says so.

## What stays

The `png` kit package stays: it is exact on every target and needs no host. `guide/topics/host.md` should send a person's photo to `host.image`, and a shipped or computed picture to `png`.

## Order

1. State today's size limit in `host.md`.
2. The host calls in the browser and headless `wb`, with `wb run` fixtures.
3. Rerun the photo dogfood legs.
4. The C platform functions with stage 4. The native ones with stage 6.

## Ruled (Ben, 2026-12-10)

1. **Headless `wb`: add pure-Rust codec crates** (a JPEG decoder and encoder, and a PNG reader). They go in `wb` only: never into the wasm core (the browser has its own codecs) and never into a C export.
2. **C export: vendor `stb_image` and `stb_image_write`**, "if that's the most effective library given our constraints and goals". The case: nothing to install, C only, the same pixels on every OS. The costs: slower than libjpeg-turbo, larger PNGs than libpng, and not hardened against a malicious file (from memory; verify when vendoring, and say so in the export's README). The picture platform function is the seam, so a build can link the system's libraries instead.

## The C boundary

The slowdown the C spike measured was emitted C calling back into Rust's string primitives, hundreds of times a step at about 20 us each ([findings](2026-12-09-c-spike-findings.md)); Ben ruled then that a C build is 100% C. This keeps to it: an export calls a C function to decode, once per picture. Under `wb run --engine c` the child asks its parent, as for any host request: one crossing per picture, not per pixel.

> **Ruled (Ben, 2026-12-10), replacing ruling 2's decoder** (after asking about libjpeg-turbo and a safer PNG library): decode in the C export with [Wuffs](https://github.com/google/wuffs) (a single C file, nothing to install, written to decode untrusted files) and encode with `stb_image_write` (it sees only our own pixels). libjpeg-turbo with libpng stays the option a build links for speed. stb's README says not to use it if slow security fixes are an unreasonable risk. Wuffs is adopted provided this checks out before vendoring: confirm Wuffs's current release and the maturity of its JPEG decoder.

> **Checked and vendored 2026-12-12 (leaf `iWppFI`).** The condition above is met, with these facts: Wuffs `v0.4.0-alpha.12` (2026-10-20) is the newest tag; 0.4 is an alpha (the release README still calls 0.3 stable), and its JPEG decoder (`std/jpeg`, new in 0.4) reads baseline and progressive JPEGs, refuses arithmetic and lossless coding by name, and matched the Rust oracle within a mean of 0.32 levels over the test set and survived about 5 million mutated files under the sanitizers. License: Apache-2.0 or MIT. Encode: `stb_image_write` v1.19 (MIT or public domain); its PNGs are about 1.4 times the Rust encoder's. The files, hashes and the tests that hold them to `wb`'s codecs are in [bench-export's README](../crates/bench-export/README.md) ("The picture platform function"). Not yet run: the run's own `Decode`/`Encode` calls into these slots (the host leaf's), and a camera's JPEG (the repository holds none).

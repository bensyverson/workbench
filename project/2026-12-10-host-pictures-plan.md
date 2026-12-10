# Pictures in and out on every platform: `host.image` (2026-12-10)

Ben, 2026-12-10: pull `Decode` and `Encode` forward from stage 6, given a clear answer for platforms other than the web. This is that answer. **The two dependency questions at the end are not yet ruled.** Evidence: [the stage 2 dogfood](2026-12-10-stage-2-dogfood-findings.md), finding 1.

## What a Program sees

The draft's records, unchanged (`scripts/host-draft/host.bench`): `Decode { blob, fit }` answers with `Picture { width, height, rgba }`; `Encode { picture, format: .png | .jpeg, quality }` answers with bytes for a `Save`. Both are requests with outcomes, as `Save` is, so they take as long as they take without a step budget. `fit` bounds the long side, so a page can ask for a screen-sized copy.

**The contract on every place that offers it:** PNG and JPEG, both ways. Any other format a place happens to read (WebP, HEIC) is a bonus; elsewhere it is `.failed` with a reason.

## Who does the work

| Place | Decode and encode | Offered |
|---|---|---|
| Browser page and artifact | the browser (`createImageBitmap`, `OffscreenCanvas`) | yes |
| Headless `wb run` | Rust, inside `wb` | yes |
| C command-line export (stage 4) | C code compiled with the export (the platform function, as for blob reads) | yes |
| Native app (stage 6) | the system's picture library (ImageIO on Apple) | yes |
| ESP32, Game Boy | none | no: the target profile refuses a Program that needs it |

## Replay and parity

A decoded `Picture` is an outcome, so it is logged like any other input, and a replay reads the log rather than decoding again. Two places may decode one JPEG to slightly different pixels (rounding, color profiles). PNG without a color profile is exact everywhere. Parity tests compare engines on one logged picture, not decoders with each other.

## What stays

The `png` kit package stays: it is exact on every target and needs no host. `guide/topics/host.md` should send a person's photo to `host.image`, and a shipped or computed picture to `png`.

## Order

1. State today's size limit in `host.md`.
2. The host calls in the browser and headless `wb`, with `wb run` fixtures.
3. Rerun the photo dogfood legs.
4. The C platform functions with stage 4. The native ones with stage 6.

## To rule

1. **Headless `wb`:** add pure-Rust codec crates (a JPEG decoder and encoder, and a PNG reader)? Recommended. The alternatives: our own codecs (much code to own), or headless refuses JPEG (a script cannot test a photo page).
2. **C export:** vendor the single-header `stb_image` and `stb_image_write`? Recommended: nothing to install, and the same pixels on every OS. The alternative is linking each system's libraries (libjpeg-turbo, libpng), which is faster and needs them present.

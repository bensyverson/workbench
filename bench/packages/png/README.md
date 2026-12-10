# png: decode and encode PNG files, in Bench

`use png { decode, encode, Image }`. A PNG's `Bytes` in, width, height and RGBA `Bytes` out (four bytes a pixel, row by row from the top left, straight alpha: the layout the `image` node draws), and the way back. A bad file is a failure value, never a trap. Written entirely in Bench, so it gives the same pixels on every engine.

`png` is built into the checker like `view` and `shade` (`crates/bench-check/src/builtin.rs`): `use png` needs no `packages/` folder, in `wb`, in the page and in an artifact. The five files below are its text, each under its own path; a folder named `png` holding other files is refused (A078). After editing a file here, `wb package hash bench/packages/png` refills the manifest; the checker holds the new text at its next build.

```
use png { decode, encode, Image }
file photo: Bytes = "photo.png"

fn invert() -> Bytes fails {
  let picture = try decode(photo)
  let flipped = picture.rgba.map((b) => 255 - b)       // alpha too: a sketch, not a filter
  return try encode(Image(width: picture.width, height: picture.height, rgba: flipped))
}
```

## API

| Name | Does |
|---|---|
| `decode(file: Bytes) -> Image fails` | the whole decode in one call |
| `begin(file)`, `advance(&d, work)`, `isDone(d)`, `progress(d)`, `image(d)` | the same decode as a `Decoder` value, advanced a bounded amount per call |
| `encode(image: Image) -> Bytes fails` | RGBA to a PNG file |
| `Image { width, height, rgba }`, `Decoder`, `MAX_PIXELS` | the types and the size limit (67,108,864 pixels) |
| `zlibInflate(data, size)`, `zlibCompress(data)`, `crc32(data)`, `adler32(data)` | the pieces, exported because they are useful alone |

Failures are `String`s that say what is wrong ("a chunk of the PNG fails its CRC check", "interlaced (Adam7) PNGs are not supported").

**Decoded:** every color type (gray, RGB, palette, gray with alpha, RGBA) at every depth PNG allows (1, 2, 4, 8, 16), the five row filters, `tRNS` (a palette's alphas, a gray or RGB color key), several IDAT chunks, stored, fixed and dynamic deflate blocks. Every chunk's CRC-32 and the zlib Adler-32 are checked. **Refused, with a failure value:** interlaced (Adam7) images, images over `MAX_PIXELS`, an unknown critical chunk, a zlib stream with a preset dictionary. **Ignored:** every ancillary chunk but `tRNS` (gamma, color profile, text, ...). A 16-bit sample becomes its high byte.

**Encoded:** 8-bit RGBA (color type 6), every row filtered with Up, the data compressed by `zlibCompress`: **one fixed-Huffman deflate block** with greedy LZ77 matches (a hash of three bytes, 32 KiB window). Valid, read by every decoder (checked with Node's zlib and macOS ImageIO, 2026-12-09); larger than a dynamic-Huffman encoder's file. Costs about three steps a pixel and is not sliceable: a picture over about a megapixel does not encode in one default call.

## Files

`checksum.bench` (CRC-32 four bytes a step, Adler-32), `inflate.bench` (the zlib decoder as a resumable state machine), `decode.bench` (chunks, filters, color conversion, the `Decoder`), `deflate.bench` and `encode.bench`. Only what `export` marks is the package's API; `pub` names are shared among these files.

## A large picture

A call's default budget is 10,000,000 steps. Measured with `wb bench run` on `bench/tests/png/big/big.bench` (made by `node scripts/png-fixtures/make.mjs big bench/tests/png/big`; see [scripts/png-fixtures](../../../scripts/png-fixtures/README.md)), 2026-12-09, M5 Pro under load, wb built `--release`:

| 1024x1024 picture | file | steps (all engines alike) | fits 10M? | wasm | tree | LIR | IR |
|---|---|---|---|---|---|---|---|
| `photo.png`: RGB, five filters cycling, dynamic Huffman | 0.89 MB | 6.23 M | yes | 0.8 s | 3.4 s | 9.1 s | 11.9 s |
| `noise.png`: RGBA, 4 bits of noise, Paeth every row | 2.7 MB | 13.32 M | no (traps `steps`) | 2.2 s (with `--steps 20000000`) | | | |

```sh
node scripts/png-fixtures/make.mjs big bench/tests/png/big
wb bench run bench/tests/png/big/big.bench decodePhoto --engine wasm          # also: tree, lir, ir
wb bench run bench/tests/png/big/big.bench decodeNoise --engine wasm --steps 20000000
```

The step counts were found by bisecting `--steps` (to within 1,000) on wasm and confirmed equal on the IR and LIR at the boundary (`6231000` passes, `6229000` traps, on both). Wall times are `time` of one run, user plus system, while the machine's load average was above 20: read them as an order of magnitude.

What the steps are spent on, per picture: one step per compressed symbol (a match costs about three more), one per pixel to convert (none for RGBA at 8 bits, which is one copy a row), one per byte for the Sub, Average and Paeth filters (one per four for Up, none for None), one per four bytes of the file for the CRCs, and one per 16 bytes for the Adler-32. A photographic RGBA picture of a megapixel is therefore near or past one call's budget; a 4-megapixel one is several calls.

### Slicing it across steps

Keep the `Decoder` in a Program's state and advance it each step:

```
state { d: Decoder? }            // sketch: begin it in `init` or when a file arrives
let started = try begin(file)    // CRCs and joins the chunks: about file size / 4 steps (684,000 for noise.png)
try advance(&d, 3000000)         // each call; stop when isDone(d), then image(d)
```

`work` is meant to count steps, and undercounts: on `noise.png` a call of `advance(&d, 3000000)` took 4.9 M and 6.0 M steps (the first and second slice), so up to about 2 times `work`. `begin` is one call of its own (a quarter of the file's size in steps); the inflater's closing Adler-32 check, a quarter of the *output's* size, falls into the slice that ends the data, and is charged to it. `progress(d)` goes from 0.0 to 1.0 for a progress bar. A failure is final: do not advance a `Decoder` after one.

## Tests

[`bench/tests/png/tests.bench`](../../tests/png/tests.bench) has the checks; `crates/wb-cli/tests/it/png_package.rs` runs each on the tree walker, the IR, the LIR and wasm, and wants every list empty. The reference PNGs and their expected pixels are made by [scripts/png-fixtures](../../../scripts/png-fixtures/README.md) from Node's zlib and the PNG specification, not by this package. The encoder's golden file (`bench/tests/png/golden/`) was made by the encoder, then read back by Node's zlib (every CRC, the Adler-32, the inflated size) and by macOS `sips -s format bmp`, whose pixels matched byte for byte.

## Traps

- **`use "decode.bench"` from a test file says the file "is not part of a package"** → test through `use png { ... }` (a program under `bench/` finds `packages/png` above it); only `export` names are visible that way, which is why the checksums and zlib are exported.
- **`wb bench format` rewrites these files** (collapses short blocks, one list item a line) → the kit packages are not kept in its layout; do not run it over them. (confirmed 2026-12-09)

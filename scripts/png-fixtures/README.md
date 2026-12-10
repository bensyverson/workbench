# scripts/png-fixtures: the `png` package's reference PNGs

The `png` kit package ([bench/packages/png](../../bench/packages/png/README.md)) is checked against PNG files it did not make and pixels it did not compute. This script makes them.

```sh
node scripts/png-fixtures/make.mjs fixtures          # bench/tests/png/fixtures/*.png, *.rgba and bench/tests/png/fixtures.bench
node scripts/png-fixtures/make.mjs big bench/tests/png/big   # the 1024x1024 timing pictures and big.bench (not committed)
```

## What `fixtures` writes

Each `<name>.png` has a `<name>.rgba`, the 4-byte-a-pixel pixels a decoder must give. Both come from this script alone: the PNG from Node's `zlib` (`deflateSync`, `crc32`) and the script's own chunk writer and row filters, the pixels from the PNG specification's rules (a sample below 8 bits scales by 255 over its maximum, a 16-bit sample keeps its high byte, `tRNS` makes the matching pixels clear). `fixtures.bench` is generated too: a `file` constant for each, and `fixture(name)` returning a name's PNG, width, height and pixels.

| Names | What they cover |
|---|---|
| `gray1` `gray2` `gray4` `gray8` `gray16` | color type 0, every depth |
| `rgb8` `rgb16` | color type 2 |
| `pal1` `pal2` `pal4` `pal8` | color type 3, every depth |
| `graya8` `graya16` | color type 4 |
| `rgba8` `rgba16` | color type 6 |
| `pal4-trns` `gray8-key` `rgb8-key` | a palette's `tRNS` alphas; the transparent color of a gray and an RGB image |
| `rgb8-filter0` to `rgb8-filter4` | each row filter alone, on 3-byte pixels |
| `rgb8-paeth-ties` `rgb8-average-odd` | samples of 0 to 3, so Paeth's ties and Average's odd sums happen |
| `rgba8-stored` | a stored deflate block |
| `rgba8-split` | the data split over four IDAT chunks |
| `rgb8-fixed-matches` | fixed-Huffman block with length and distance codes |
| `rgb8-dynamic` | a dynamic-Huffman block, written by zlib at level 9 |

Every other fixture cycles the five filters down its rows (row `y` uses filter `y % 5`), so each color type meets every filter at its own bytes-per-pixel. The tiny pictures are 13 by 9, so a row ends mid-byte at depths 1, 2 and 4. zlib writes a stored block for data this small even when told to use fixed codes, so for those the script writes the fixed-Huffman block itself (literals only: `fixedLiterals`); it refuses to write a file whose first block is not the kind its mode names.

How the expected pixels were checked against a decoder that is not ours: macOS `sips -s format bmp` decoded `rgb8-filter4`, `gray2`, `pal4-trns` and `rgba16`, and all four matched `.rgba` byte for byte (2026-12-09).

## What `big` writes

`photo.png` (1024x1024 RGB, a gradient with texture, the five filters cycling, dynamic Huffman) and `noise.png` (1024x1024 RGBA, four bits of seeded noise in every sample, Paeth on every row: close to the worst case for a decoder), and `big.bench`, which decodes each. The package README gives the measurements and the commands. They are 0.9 MB and 2.7 MB, so they go in `bench/tests/png/big/`, which Git ignores.

## Traps

- **`wb bench run` on `big.bench` says it cannot find package `png`** → keep the folder under `bench/` (the default above): `use png` finds `packages/png` beside the program or in a folder above it. (confirmed 2026-12-09)

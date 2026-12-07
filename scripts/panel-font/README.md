# panel-font: the bitmap font of a panel's picture

`make-font.js` writes [kit/panel/font.js](../../kit/panel/font.js): a subset (1927 glyphs; Latin, Greek, Cyrillic, punctuation, currency, arrows, math, box drawing, blocks) of X11 misc-fixed `10x20.bdf`.

**Provenance.** The font is public domain; its `COPYRIGHT` line reads "Public domain font.  Share and enjoy." It comes from Markus Kuhn's ucs-fonts package, <https://www.cl.cam.ac.uk/~mgk25/ucs-fonts.html>. The generator refuses a BDF file that does not say it is public domain.

**To generate it again**, unpack the font into an empty folder, outside the repo:

```sh
curl -sSfLO https://www.cl.cam.ac.uk/~mgk25/download/ucs-fonts.tar.gz   # sha256 702fd1cdef9123e1871622a897727977c0933a420c50c94198f5bb22de8f0f8a
tar -xzf ucs-fonts.tar.gz 10x20.bdf                                     # sha256 3c302599929cf4c4ad6a867d11b12d53b2260e02bebb96c8c53f93797f027fa6
node scripts/panel-font/make-font.js <folder>/10x20.bdf
```

`make-font.test.js` checks without the BDF file that `font.js` is what the generator writes from the same glyphs, so a change to the generator's template is made in `font.js` too.

`make-rust-font.js` writes [crates/wb-panel/src/font.rs](../../crates/wb-panel/src/font.rs), the same glyphs for the Rust picture, from `kit/panel/font.js` (no BDF file needed; `--check` exits 1 when the Rust file is stale). Regenerate it after `make-font.js`; `make-font.test.js` fails until you do.

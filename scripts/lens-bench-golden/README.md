# lens-bench-golden

Prints, as JSON, what the JS reference of Lens Bench (`examples/gallery/lens-bench/lensbench/optics`) gives for the
plots of the double Gauss (f/2) and the triplet (f/3.5), full frame, at infinity: spot RMS and geometric radius for
the d line and for F, d, C; geometric MTF samples (0 to 100 lp/mm, and to 200) with the diffraction limit; ray fans per
field point and wavelength; longitudinal spherical aberration; field curvature and distortion.

```
node scripts/lens-bench-golden/plots.mjs > crates/wb-core/tests/it/lens_bench_plots_golden.json
```

`crates/wb-core/tests/it/lens_bench_plots.rs` reads the file and holds the Bench plots (`aberr.bench`) to it within
1e-6. Rerun it only when the JS reference changes; the lenses are written in the script as the starting designs'
numbers (by catalog code, as the JS catalog keys glasses).

## Traps

- **The golden's triplet gives a stand-in crown and the spot RMS differs** → the JS catalog is keyed by six-digit code; name a glass by its code (`620603`), not `SK16`. (confirmed 2026-12-07)

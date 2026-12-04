# math-oracle: the exact reference for bench-math

`ieee754.cc` and `shim/src/base/ieee754.h` are V8 14.6.202.34's own files, unchanged (BSD-3-Clause and fdlibm's Sun notice; see `crates/bench-math/LICENSE-V8`). The other files under `shim/` are not V8 code: they stand in for the four V8 headers `ieee754.cc` includes. `oracle.cc` is a small driver: it reads the seeded sample, runs V8's functions (and its legacy fdlibm `pow`), and writes hex bit goldens. `hypot`, `round`, `sign`, `min` and `max` are transcribed from V8's `math.tq` and builtins into the driver.

Build with `build.sh` (system `clang++`, `-O2 -ffp-contract=off`, so no fused multiply-add on any CPU), then run `oracle <args-dir> <golden-dir>`. The full recipe is in [scripts/parity/README.md](../README.md), "bench-math".

## Traps

- **The oracle disagrees with Rust by a last bit after a toolchain change** → check the build line still has `-ffp-contract=off`; clang's default fuses on arm64. (confirmed 2026-12-04)
- **Updating to a newer V8** → current V8 main replaces most of `ieee754.cc` with LLVM libc calls; take the file at the tag `node -p process.versions.v8` reports. (confirmed 2026-12-04)

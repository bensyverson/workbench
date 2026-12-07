# wasm-size

Attributes the page core's wasm (`wb_wasm.wasm`) to functions, with no tool to install (twiggy and cargo-bloat are not on this machine). It reads the wasm's own sections and its name section, so it needs a **named** build (the release profile has `strip = "symbols"`, which drops the name section: see Traps; the `wasm-dev` profile keeps it).

## Usage

```
cargo build --release --target wasm32-unknown-unknown -p wb-wasm --config 'profile.release.strip="debuginfo"' --target-dir <scratch dir>

node scripts/wasm-size/wasm-size.mjs <named.wasm> [--top N] [--group DEPTH]   # code bytes by name prefix
node scripts/wasm-size/wasm-size.mjs <named.wasm> --grep <regex> [--top N]     # the biggest functions matching
node scripts/wasm-size/wasm-size.mjs <new.wasm> --fndiff <old.wasm> [--top N]  # functions whose size changed
node scripts/wasm-size/dups.mjs <named.wasm> [--top N]                         # one name instantiated in several crates
scripts/wasm-size/at-commit.sh <commit> <scratch worktree> <out dir>           # build a commit, print its gzipped size, keep the wasm
```

`--config 'profile.release.strip="debuginfo"'` is Cargo's old release default (names kept); `"none"` also keeps linker extras and is 380 KB larger. A named build is about 93 KB larger gzipped than the shipped one (2,152,288 against 2,059,104, 2026-12-07); compare gzipped sizes only between builds of the same kind.

## Reading it

- Sizes are raw code bytes of each function body, not gzipped (the gzip figure is `gzip -9 -c <wasm> | wc -c`, the number in `crates/wb-wasm/SIZE`). Raw code shrinks about 2.8x to 3x gzipped, less for repeated copies a 32 KB window cannot see.
- Rust's v0 symbols hide the generic arguments: `--group` groups by the leading path, and the crate in a name is the one that *instantiated* it. `--fndiff` normalizes the per-crate hashes so a changed crate's functions still pair.
- `dups.mjs` finds the same generic instantiated by several crates (release builds do not share generics). Calibrated 2026-12-07: it found `Interp<NoTrace>::step` four times, 29.5 KB each; the fix (plain `execute` and `init_constants` in bench-ir) took 53 KB gzipped off the core.

## Traps

- **`wasm-size.mjs` says every function is `func[N]`** → the wasm has no name section: `Cargo.toml` strips it from the release profile; rebuild with the `--config` above, or read a `wasm-dev` build. (confirmed 2026-12-07)
- **A `--fndiff` between two builds lists every function twice, once negative** → the crate hashes differ and the normalizer missed a form; pair the names by eye with `--grep`. (confirmed 2026-12-07)

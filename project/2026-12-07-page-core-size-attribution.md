# The page core's growth, attributed and cut (leaf 77ezaR, 2026-12-07)

The page core (`cargo build --release --target wasm32-unknown-unknown -p wb-wasm`, then `gzip -9 -c target/wasm32-unknown-unknown/release/wb_wasm.wasm | wc -c`) was 2,225,542 bytes at `2c045f48`, past Ben's 2.2 MB point (a goal, not a line). Tool: `scripts/wasm-size/` (reads the wasm's name section; no twiggy). Every landing below was built on its own (`scripts/wasm-size/at-commit.sh <commit> <scratch worktree> <out dir>`, a named build, so each figure is about 96 KB above the shipped kind: the differences are what count).

## Attribution

| Landing | Gzipped before | after | change | Where the code went (`wasm-size.mjs <new> --fndiff <old>`) |
|---|---|---|---|---|
| `08ef0d29` key routing | 2,151,532 (`46375ee9`) | 2,176,511 | +24,979 | 60 KB raw code, almost all `wb_ui::keys`: `KeyState::press` 9.6 KB, `key_map` 6.5 KB (the override check's `format!` and an error message the page never reaches), and the collections they pull in: `BTreeMap<usize, Field>` (insert, a sort from `collect()`), `BTreeMap<(usize, KeyTarget), BTreeSet<String>>` (entry, remove, rebalancing, search), `BTreeSet<&str>` (a sort) and `Live::key_table`'s `BTreeSet<&String>` (a sort). About 8 distinct sort and B-tree instantiations for a handful of entries. |
| `34e623f7` the debugger (not this leaf) | 2,176,511 | 2,177,391 | +880 | small: the debugger's one call evidently does not link into the page (not checked by symbol) |
| `e92b6b29` the timeline | 2,177,391 | 2,195,761 | +18,370 | 47 KB raw: two stable `sort_by_key` instantiations in `wb-run`'s `timeline.rs` (about 21 KB raw with their driftsort and small-sort helpers), `Run::restore` 4.7 KB, `take_after` 2.4 KB, `rewind` 2.2 KB, `RunPane::draw` 2.6 KB, `History::move_to` 1.4 KB |
| `6c1286e2` the chrome panes | 2,195,761 | 2,203,225 | +7,464 | (not asked; spread over wb-core's chrome) |
| `2c045f48` the workbench file in the page | 2,203,225 | 2,225,543 | +22,318 | 56 KB raw over 118 functions, no outlier: `Live::open_in` 4.3 KB, `WorkbenchRun::start_source` 3.8 KB, `LiveBench::show` 3.4 KB, `LiveBench::{redraw,open,frame,retext,step}` about 10 KB, drop glue of `Run`, `Composed`, `live_bench::Inner` 8.5 KB, `compose_text`, `workbench_layout`, `tree_node`, `read_cell`/`write_cell` about 6 KB, `run_cli` +2.5 KB |

Net: the three landings the brief named are +25.0, +18.4 and +22.3 KB (+65.7 KB); key routing was five times its estimate because a data-driven key map written with maps and sets instantiates a lot of std for a few entries.

## What the whole core holds (named build at the final tree, raw code bytes by defining crate)

bench_lir 886 K, core (std's generics, instantiated) 697 K, bench_check 595 K, bench_ir 517 K, wb_core 291 K, bench_syntax 291 K, wb_run 289 K, alloc 283 K, wb_ui 280 K, wb_panel 222 K, wb_commands 193 K, bench_eval 161 K, wb_workbench 122 K, hashbrown 116 K. Command: `node scripts/wasm-size/wasm-size.mjs` over the named build; the crate column is the one that defines the type or function (a generic is charged to the type's crate), so `core` and `alloc` are other crates' instantiations of std.

## Cuts

Each measured on the tree before it (all release, `gzip -9 -c`).

| Cut | Gzipped before | after | change |
|---|---|---|---|
| 1. Key routing without maps: `KeyState` keeps `held` as a sorted `Vec` (binary search insert, so `release` keeps its (control, target) order) and `values` as a `Vec<Option<Field>>`; `declared_key_map` (what the page calls: it has no host override) keeps `key_map`'s override check and message out of the page; `table_of` drops a `BTreeSet` of keys that a `BTreeMap`'s keys already are. Interfaces unchanged (`key_map`, `KeyState::new/owned/press/release`); `declared_key_map` is new. | 2,225,542 | 2,210,081 | -15,461 |
| 2. No name section: `strip = "symbols"` in `[profile.release]` of `Cargo.toml`, and `strip = "none"` in `[profile.wasm-dev]` so the gate's builds and the web tests' stack traces keep names (checked: release wasm `names 0`, wasm-dev `names 955,229`). The page never reads the names (a panic goes through the hook's own message), and the file the page ships is the release build's output. Measured first as a global `--strip-all` rustflag (-95,970); the profile form, final tree: 2,152,288 named (`--config 'profile.release.strip="debuginfo"'`) to 2,059,104 stripped (-93,184). It also strips native release binaries' symbols (wb-cli). | 2,210,081 | 2,114,111 | -95,970 |
| 3. One `Interp<NoTrace>::step`: bench-ir gets inherent `execute` and `init_constants` on `Interp<NoTrace>` (`#[inline(never)]`, calling the `Engine` and generic ones inside bench-ir), so bench-wasm, bench-lir, wb-commands and wb-run call a compiled-once function. A generic method called from another crate is instantiated there and a release build shares none: four 29.5 KB copies of `step`. Callers are unchanged (an inherent method shadows the trait's); the generic `init_constants` became the private `init_all_constants`. | 2,114,111 | 2,060,780 | -53,331 |
| 4. The timeline's two stable sorts became one `sort_unstable_by_key` over positions with the instant and the position as the key (a stable sort by instant, exactly), through `&dyn Fn`. | 2,060,780 | 2,059,312 | -1,468 |

Total 2,225,542 to 2,059,104 (`SIZE`), -166,438 (-7.5%), now 140 KB under the 2.2 MB point. `npm test` (711, 0 fail), `cargo test --workspace` (4,960 passed, 0 failed), clippy and fmt pass.

## Left on the table (follow-ups, not done)

- **Duplicate instantiations** (`node scripts/wasm-size/dups.mjs`): drop glue for `Checked` is held four times (18 KB raw beyond the largest), `Parsed` three, `Run` twice, `HashMap<_, _>::hash_one` and `join` several times; the same trick (one non-generic owner in the defining crate) would save perhaps 5 to 10 KB gzipped, but each needs an API change in a crate another agent is in.
- **`wb_commands` (193 KB raw)**: the page links `run_cli`, so every verb rides along (`preview_verb` 16 KB, `bench`, `fmt`, `check`). Page-reachable verbs are a behavior question, so none was cut; `wb gpu` was already gated (`Y2ahBm`).
- **Debug formatting**: 428 `Debug::fmt` functions, 54 KB raw (about 10 KB gzipped); most are reached through `{e:?}` in error strings. Replacing them with `Display` messages changes text, so not done.
- **`opt-level = "s"` for the page's wasm** would shrink the whole core further (unmeasured here); it trades the run's speed, so it is a decision, not a cut.
- **wb-ui's `Cow<[Control]>`** in `KeyState` (borrowed and owned) was a suspect; it measured under 1 KB, left.
- **The workbench run's +22 KB** has no outlier; its drop glue (`Run`, `Composed`, `live_bench::Inner`, 8.5 KB raw) and `Live::open_in` are the largest. It follows the debugger and `state63`'s rebuild work in `wb-run`, so left alone.

## Traps this leaves

- The release wasm has no function names now (the `wasm-dev` build keeps them). To attribute size, build with `--config 'profile.release.strip="debuginfo"'` as in `scripts/wasm-size/README.md`; a named build is about 93 KB gzipped larger, so never compare it with `SIZE`.
- A plain `Interp` run from a new crate must use `execute`/`init_constants` on `Interp<NoTrace>`; going through `&mut dyn Engine` or a generic `E: Engine` instantiates a fresh 30 KB copy of `step` in that crate.

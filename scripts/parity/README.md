# scripts/parity: JS references as goldens for the Rust crates

While the JS kit and the Rust core both exist, a JS reference is the oracle: this script runs it over a small corpus and writes its answers as JSON under `crates/<crate>/tests/golden/`, and a Rust test reads them ([the plan](../../project/2026-12-04-rust-core-migration-plan.md), "Parity while both exist"). The goldens are committed. Regenerating one is a deliberate act with a diff to read; when the JS reference retires, its goldens stay as fixtures.

```sh
node scripts/parity/parity.js            # write every golden
node scripts/parity/parity.js rng        # one job
node scripts/parity/parity.js --check    # compare, write nothing, exit 1 if a golden is stale
cargo test -p wb-base --test parity      # the Rust side
```

## Jobs

| Job | JS reference | Golden | Read by |
|---|---|---|---|
| `canonical` | `canonical` and `sha256` from [kit/build](../../kit/build/README.md), over 11 inputs (key sorting by UTF-16 unit, number layouts, escapes, non-finite numbers, nested values) | `crates/wb-base/tests/golden/canonical.json`: `[{ name, input, canonical, sha256 }]` | `crates/wb-base/tests/parity.rs` |
| `rng` | `random` (mulberry32) from `scripts/bench-port/checker/random.js`, 16 draws for each of 5 seeds | `crates/wb-base/tests/golden/rng.json`: `[{ seed, next: [u32 ...] }]` | `crates/wb-base/tests/parity.rs` |

## Adding a job

1. Add an entry to `JOBS` in `parity.js`: the golden's path and a `make()` that returns plain JSON data from the JS reference.
2. Write the Rust test first and watch it fail, then generate the golden and commit it with the code.
3. Keep a golden's inputs as text the Rust side reads itself (a `parse` call on the `input` field, say), so the test checks the reader as well as the writer.

## Traps

- **A golden changes in a diff you did not expect** → the JS reference changed, or the corpus did. Read the diff before committing; the Rust test failing afterward is the signal, not the fix. (confirmed 2026-12-04)
- **`input` fields are JavaScript literals evaluated with `new Function`** → keep them to JSON plus `NaN`, `Infinity` and `-Infinity`, which both readers accept; the script is trusted input, never point it at outside text. (confirmed 2026-12-04)

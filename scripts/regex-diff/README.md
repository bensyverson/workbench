# regex-diff: the regex package against V8

Proves `bench/packages/regex/` against node's `RegExp` (with `u`). The oracle is ECMAScript's own
search loop, V8's sticky matcher tried at each code point, with indices converted to code points.

    node scripts/regex-diff/regex-diff.mjs [--seed <n>] [--count <n>] [--engine tree|ir|lir]
    WB_SEED=<n> node scripts/regex-diff/regex-diff.mjs    # replays a failure
    node scripts/regex-diff/corpus.mjs [--check]          # rewrites bench/tests/regex/tests.bench

- `regex-diff.mjs` generates seeded patterns and inputs and compares find (match and captures),
  `findAll` and `replace`. It builds `wb` with cargo unless `WB_BIN` names one.
- `regex-diff.test.mjs` is the `npm test` sample: seed 20261214, 1,000 cases, about 2 s. It also
  fails when the corpus file is not what `corpus.mjs` writes.
- `prerelease/regex-diff.prerelease.js` is the large run: seed 42, 100,000 cases, about 7 s alone
  (`time node scripts/regex-diff/regex-diff.mjs --seed 42 --count 100000`, M5 Pro, 2026-12-14).
- `corpus.mjs` holds the hand cases and writes their V8 answers; the Bench file runs on all five
  engines from `crates/wb-cli/tests/it/regex_package.rs`.

## Traps

- **V8's plain `exec` misses or shortens an end-anchored match after astral characters, and can
  disagree with `matchAll`** -> compare with the sticky loop, never `exec`. (confirmed 2026-12-14)
- **A generator that nests repeated groups deeper hangs node in V8's backtracking** -> keep two
  levels of groups and inputs of 12 characters. (confirmed 2026-12-14)

# suite-times

Where the JS fast suite's time goes. Runs `npm test`'s file set with node's junit reporter and prints the slowest test files (the sum of their tests' own times) and the slowest single tests.

```
node scripts/suite-times/suite-times.js [--top 25]
node scripts/suite-times/suite-times.js --xml <junit.xml> --top 40   # read a report already written
```

Tests run in parallel across files, so the suite's wall time is bounded by the sum of all test times divided by the cores, and by the longest file. Cut the sum first (move long seeded runs, sweeps and trial-harness checks to `prerelease/`), then the longest files.

## Traps

- **Times read high and the suite goes over 30 s while other agents build Rust** → compare the sum of test times or `/usr/bin/time -p npm test` user+sys, not wall time, and note the load (`uptime`). (confirmed 2026-12-05)
- **A file named `test-*.js` anywhere is run by `npm test` as a test** → don't name a tool script `test-<x>.js`. (confirmed 2026-12-05)

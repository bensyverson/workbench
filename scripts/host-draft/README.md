# host-draft

**Superseded by [bench/HOST.md](../../bench/HOST.md) (2026-12-09, leaf `vAHIpE`).** The spec lives there now, with the paper dogfood's changes: no `max` on `.file`, outcomes routed by port, `Decode`/`Encode`/`Picture` cut to stage 6 and `lower`/`upper` to stage 5, the `HD<nn>` codes registered as A092 to A101. This folder stays as the record the paper dogfood ran against and `check.sh` still checks the draft as written; do not edit it to follow the spec.

The draft of Chapter 2's built-in `host` package, for the paper dogfood of stage 0 ([the converge](../../project/2026-12-08-chapter-2-converge.md), leaf `bm5FMJ`; the legs are leaf `fiULHu`). Fresh Sonnet and Haiku legs write four Programs against it (a CSV explorer of the person's own file, a habit tracker with date and `persist`, a photo filter, a CHIP-8 machine loading a ROM) and report what they guessed; [dogfooding.md](../../project/dogfooding.md) says how to read them. Nothing here is built: the draft is Bench text and rules, and `check.sh` checks a Program against it with today's checker plus a small checker of the draft's own rules.

It lives in `scripts/`, not `project/`, because `check.sh` is a tool the legs and the main thread re-run; the dogfood's prompts, tasks and legs join this folder in the next leaf, as in the other dogfood folders.

## Files

| Path | What | Legs read it |
|---|---|---|
| `HOST.md` | the rules: by use, the four kinds, each capability with placeholder snippets, the core and `view` additions (`persist`, `i64`/`u64`, `Bytes` accessors, `file <c>: Bytes`, `.file`, `pick`, `drop`, `image`), the rules table with what checks each, headless defaults | yes |
| `host.bench` | the package as Bench text, a doc comment on every name: `Blob`, `File`, `WallTime`, `Refusal`, the requests `Save`, `Decode`, `Encode` and their outcome unions, `Picture`, the calls `lower` and `upper` | yes |
| `RUN-VERBS.md` | `wb run`'s fixture verbs (`pick`, `drop`, `now`, `respond`, `deny`), flags (`--store`, `--out`, `--now`, `--deny`), rows and `expect` subjects | yes |
| `ALT-HOST-BLOCK.md` | the alternative declaration, a `host` block beside `ui` (fable's take), **friction data only**: Ben ruled declaration by use, and `check.sh` does not check it | yes, as the brief says |
| `check.sh <program.bench>...` | the legs' check (below) | they run it |
| `host-check.mjs`, `lib/` | the checker check.sh runs: `scan.mjs` (masking comments and strings, brackets), `rules.mjs` (HD01 to HD10 and the capability set), `desugar.mjs` (the draft in today's Bench) | no |
| `stub/plus.bench` | today's-Bench stand-ins for the `Bytes` accessors, `Bytes(count:)` and `image` | no |
| `reference/good.bench`, `reference/bad.bench`, `reference/header.bin` | the known-good sample (every draft feature once) and the known-bad one (each rule broken once, marked) | **no**: they would color the legs' Programs |
| `host-check.test.mjs` | node tests of the rules (one mutation of the good sample per rule), the capability set and the desugaring; no `wb` | no |

## What check.sh checks

`check.sh <program.bench>...`, for each file: prints `uses: <capabilities>`, the set [host.by-use] derives; then

1. **The draft's rules** (HOST.md, "The rules"), which today's checker cannot see: HD01 to HD03 `persist`, HD04 `WallTime`, HD05 the `.file` Control and its input, HD06 `pick` and `drop`, HD07 and HD08 requests and outcomes, HD09 no `Blob(…)`, HD10 `file <c>: Bytes`.
2. **`wb bench check`** on a temporary copy of the Program's folder, every `.bench` in it written in today's Bench: `use host` becomes the draft's `host.bench` (as a file), `i64` becomes `f64` and `u64` `u32`, `persist` and `pick`/`drop` attributes become spaces, `.file(…)` becomes `.record`, the accessors, `Bytes(count:)` and `image` come from `stub/plus.bench` through a `use` added as line 2, `file <c>: Bytes` becomes an empty constant. Findings are moved back to the Program's own lines. A finding the draft lifts is printed `accepted (<rule>)` and does not fail: today, A072 on two outcome unions' shared `.done` ([host.outcome-port]).

Exit 0 when nothing is wrong, 1 on any finding, 2 on usage. `$WB` picks the binary; else `target/release/wb` (or debug) of this checkout, then of the main one.

**What the stand-ins cannot catch.** A mix of `i64` with `f64`, or of `u64` with `u32`, passes (they are one type to the stand-in), and `i64` bit operators are refused as `f64`'s; a finding on such a line says so. A setter called on a receiver more complex than a dotted path with indexes is not rewritten. `use view` without braces and `view.image(…)` are not rewritten. None of it runs: a trap, a budget, a log entry or an outcome is the run's, and the legs' reports are the data.

## Checking the checker

```
node --test scripts/host-draft/host-check.test.mjs
scripts/host-draft/check.sh scripts/host-draft/reference/good.bench    # exit 0
scripts/host-draft/check.sh scripts/host-draft/reference/bad.bench     # exit 1: HD01 to HD07, HD09, HD10, and two wb findings
```

The `.mjs` files are outside `npm run typecheck`'s `scripts/**/*.js`; they check clean under the same flags: `tsc --ignoreConfig --noEmit --allowJs --checkJs --strict --noUnusedLocals --noUnusedParameters --noImplicitReturns --target es2024 --module nodenext --moduleResolution nodenext --types node scripts/host-draft/host-check.mjs scripts/host-draft/host-check.test.mjs`.

## Choices this draft made that the converge did not settle

Each is the draft's, for the dogfood to break: the names `asBytes`, `window`, `asText` (`text` would clash with `view`'s), `localMs`, `localDay`; outcome fields named `request` (`for` is a keyword); `Refusal`'s three members; the `Decode` and `Encode` effects (opus left image decode as "a host effect"; `fit` and `quality` are new); `pick` as an `on:` gesture beside `drop`, and `drop` as its own attribute; `.file`'s `multiple`; `persist` refused on a `Blob` and with `out`; HD07 (a request needs its outcome input); [host.outcome-port] (an outcome input is one input, not one per case); a headless `Save` done by default (opus: every request refused); the headless default date; `f64(<i64>)` trapping unless exact; `image`'s fourth argument and unsmoothed scaling; `fill` and `setBytes` (opus: `copy(from:, at:)`); the `drop` and `--store`/`--out` verbs and flags beside the four the brief named.

## Traps

- **check.sh says "no wb found" in a worktree** → a worktree has no `target/`; it falls back to the main checkout's, else set `WB=<path to wb>`. (confirmed 2026-12-09)

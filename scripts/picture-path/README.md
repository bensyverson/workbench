# scripts/picture-path: what is left of the older picture path

> **Frozen 2026-11-30** (leaf `im0eJC`): `lists.js` names files of `kit/compose`, which is now deleted whole; the lists are the record of what the picture path was. These tools have no tests and are no longer rechecked. The last commit before the deletion is `03a9097`.


> **Done 2026-11-29** (leaf `XEmBZJ`): the path is deleted. The tools stay, because the deletion plan's figures name them and `sweep.js` is how the claim is rechecked; they are not maintained past that. `sweep.js` shows 0 files retiring whole and still lists living files that match a pattern: refusal tips and tests that name a retired word, and unrelated uses of the same words. Each is explained in [the plan](../../project/2026-11-29-view-is-the-web-deletion-plan.md) ("What the sweep still lists"), so `--check` exits 1 by design. `lists.js` never named four files that were deleted with the path (a kit/define test and fixture, a kit/package test and its PNG reader).

Counting tools for [the deletion plan](../../project/2026-11-29-view-is-the-web-deletion-plan.md): the kit's older picture path (a Dialect's Draw output, the glue's layers, the host's canvas stage) is being deleted, and each step of that plan checks itself with these. They read the tree and change nothing. Run them from the repo root.

| File | Does |
|---|---|
| `sweep.js` | lists the files that retire whole and still exist, by group, with line counts; then counts every other file that still names the path, by group (`draw`, `layers`, `profile`, `canvas stage`, `pointer`, `UI stage`, `tile layout`) and by kind (code, tests, docs) |
| `tests-by-file.js` | a `node:test` reporter: one row per test file, `<pass>\t<fail>\t<file>`, then a total row |
| `broken.js` | from a baseline run and one or more runs with a fault planted, lists the test files that break, with their baseline test counts |
| `lists.js` | the whole-file list, as data: the plan's deletion list. Edit it when the plan's list changes |

```sh
node scripts/picture-path/sweep.js            # the summary
node scripts/picture-path/sweep.js --refs     # and every file, with its hits per group
node scripts/picture-path/sweep.js --check    # exit 1 while anything is left

# tests per file (the suite's own command, with this reporter)
node --import ./kit/test/verify-lowering.js --test --test-reporter=./scripts/picture-path/tests-by-file.js > <baseline.tsv>
node scripts/picture-path/broken.js <baseline.tsv> <planted.tsv> [<planted.tsv> …]
```

Exit codes: 0 done (for `--check`, nothing is left), 1 `--check` found something, 2 a bad invocation, 4 an input file is missing or the baseline is not green.

## Reading it

- **A matching line is not a line to delete.** `sweep.js` counts lines that match a pattern (`REFS` in the file). It says where the path is named, so a step can show its group went to zero; it does not size the work.
- **Records are never counted**: `project/`, every `scripts/<tool>/runs/` and `massaged/` folder, and the `m0-probe` pages. A trial harness that is frozen by the plan joins that list (`RECORD` in `sweep.js`) in the change that freezes it, or `--check` can never pass.
- **Some folders use the same words for their own things** and are skipped (`UNRELATED` in `sweep.js`): the DMG Dialect's `draw` slot, a random draw, the IR's `place`, the CPU tier's `profile`. Read on 2026-11-29. Four comment lines in those folders do name the path and are not counted: `kit/ir/types.js:104`, `kit/ir/verify.js:617`, `kit/lower/expr.js:770` and `:935` (`grep -nE "draw list|Draw point" kit/ir/*.js kit/lower/*.js`).
- **The reporter was calibrated against the runner's own total**: 3,913 tests in 455 files at `aac1c0c`, equal to the `# tests` line of `--test-reporter=tap`. A file that throws while it loads is one failure, so compare files and their baseline counts, not failure counts.

## Records

At `aac1c0c`, 2026-11-29, Node 26.

`node scripts/picture-path/sweep.js`:

| Retires whole | Code | Tests |
|---|---|---|
| kit/draw | 10 files, 1,079 lines | 9 files, 747 lines |
| kit/define (Draw ports) | 2 files, 263 lines | 3 files, 274 lines |
| kit/run (lists, layers) | 2 files, 311 lines | 6 files, 663 lines |
| kit/compose (Draw, layers) | 2 files, 332 lines | 2 files, 325 lines |
| kit/page (pointer, images) | 2 files, 119 lines | 3 files, 206 lines |
| kit/page/host (canvas stage) | 4 files, 328 lines | 4 files, 301 lines |
| kit/seam (the Draw kind) | none whole | 1 file, 52 lines |

| Named elsewhere | Code (files, lines) | Tests | Docs |
|---|---|---|---|
| draw | 58, 238 | 28, 109 | 32, 143 |
| layers | 17, 53 | 4, 7 | 4, 11 |
| profile | 14, 46 | 7, 30 | 8, 24 |
| canvas stage | 13, 52 | 18, 68 | 3, 17 |
| pointer | 16, 54 | 5, 19 | 4, 4 |
| UI stage | 19, 38 | 18, 49 | 14, 19 |
| tile layout | 20, 33 | 19, 86 | 7, 14 |

"Code" here includes the fixtures of trial harnesses under `scripts/`, which are not records. `--refs` lists 195 files in all.

**Two planted faults**, each alone on a clean tree, the suite run through the reporter, the file restored with `git checkout -- <file>`:

1. *The Draw seam is refused.* In `kit/seam/seam.js`, as the first line inside `if (t === "Draw") {`: `throw new SeamSyntax("probe");`
2. *A UI's `stage` is refused.* In `kit/define/ui/validate.js`, as the first line inside `if ("stage" in decl) {`: `add("U012", ["stage"], "probe", "probe");`

`node scripts/picture-path/broken.js <baseline.tsv> <fault 1.tsv> <fault 2.tsv>`: the files that retire whole hold 152 tests in 28 files (18 of the 28 fail under a fault; the other 10 pass under both, so they never parse a Draw seam or declare a `stage`). Elsewhere, 54 files holding 556 tests have at least one failure: kit/define 14 files (127 tests), kit/page 9 (75), kit/page/host 7 (59), kit/compose 4 (39), kit/package 3 (29), kit/run 2 (17), and under `scripts/`: ui-trial 1 (53), seams-trial 5 (45), pkg-trial 2 (36), m4-trial 3 (35), lens-trial 2 (26), draw-trial 2 (15). Fault 1 alone breaks 60 files holding 459 tests; fault 2 alone 36 files holding 391.

**A third fault, for the version question** (the plan's decision on `KIT_VERSION`): `KIT_VERSION` set to `"0.6"` in `kit/define/version.js` and nothing else changed. `node scripts/picture-path/broken.js <baseline.tsv> <fault 3.tsv>`: 39 files holding 372 tests have a failure: kit/page/host 14 files (134 tests), and under `scripts/`: seams-trial 8 (68), pkg-trial 2 (36), m4-trial 3 (35), camera-trial 2 (33), lens-trial 3 (32), workbench-trial 3 (16), draw-trial 2 (15); kit/package 1 (2) and kit/define 1 (1). Every manifest that says `"kit": "0.5"` is then K003: 70 manifests (`grep -rhoE '"kit": *"[0-9.]+"' --include=wb-package.json examples scripts kit | sort | uniq -c`; 26 more say 0.4). 42 of the 70 are records under a `runs/` or `massaged/` folder (the same command's `-l` form, piped to `grep -cE '/(runs|massaged)/'`).

Not planted: a fault for the tile layout words, for the `pointer` input kind alone, or for the canvas context. The sweep's counts are the only evidence for those.

## Traps

- **A dated correction or a test that names a deleted identifier keeps `sweep.js` counting the file** → say what was deleted in words, and pin a surface by the members that stay (git history holds the old names). (confirmed 2026-11-29)

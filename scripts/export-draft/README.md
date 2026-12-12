# export-draft

Hand-written draft headers of `wb export c` (stage 4 of Chapter 2), for the paper dogfood: fresh legs write `main.c` against a header before the generator exists ([the design](../../project/2026-12-12-c-export-design.md), leaf `Sp3dpQ`; the dogfood is leaf `05G0Bk`). Nothing here is built: the stubs answer in the right shapes only.

The paper dogfood ran (four blind legs, 2026-12-12); `csv.h`, `habits.h`, `wb.h` and `wb_cli.h` were revised from [its findings](../../project/2026-12-12-stage-4-paper-dogfood-findings.md), and the design doc marks each revision. The comments in them were written by hand from the Programs; the header leaf can write only what a Program's own comments say.

`wb.h` and `wb_cli.h` here are the paper dogfood's copies: the shipped ones are `crates/bench-export/c/wb.h` and `c/wb_cli.h`, which a change edits (copy it back here only to rerun `check.sh`). The generated headers are `crates/bench-export/tests/headers/`.

## Files

| Path | What | Legs read it |
|---|---|---|
| `wb.h` | shared by every export: `wb_status`, `wb_trap`, `wb_text`, `wb_Blob`, `wb_WallTime`, `wb_outcome`, the host table `wb_host`, `wb_options` | yes |
| `wb_cli.h` | the CLI platform's helpers: a host over files, a store file and a save folder; the clock | yes |
| `csv.h`, `habits.h` | the CSV explorer and the habit tracker, the paper dogfood's two tasks | yes, one per task |
| `photo.h` | the photo filter (`Bytes`, `Blob`, `Save`); refused by today's decision, see the design | no |
| `town.h`, `stage.h`, `b.h` | checks beyond the founding examples: epidemic (no step), lens-bench's scene (a value input, an event output, a demand clock), bench-export's every-kind test source (maps, sets, unions, boxes) | no |
| `stub/` | a stub library per header (`<p>_stub.c`) and `stub.h` | no |
| `use/` | a main per header that calls every function once and prints each | no |
| `reference/csvx.c` | the CSV explorer as a command-line tool, against `csv.h` and `wb_cli.h` | **no**: a worked example colors what legs write |
| `check.sh` | the check below | no |

## What check.sh checks

`scripts/export-draft/check.sh` (`$CC`, default `cc`), for each header: it compiles with its main under `-std=c11 -Wall -Wextra -Werror -pedantic -fsyntax-only`, included twice; it builds with its stub and runs; and every function the header declares is named in the run's output (prototypes found by a `sed` over the header, one per line start). Then `reference/csvx.c` compiles and holds no cast to a type and no handle member (`at_`). Exit 0 when all hold, 1 otherwise. A mutation (an unused prototype, a cast) makes it fail; checked 2026-12-12.

**What it cannot catch:** whether a stub's answers match what the real run would answer (they are made up), and a prototype split before its name.

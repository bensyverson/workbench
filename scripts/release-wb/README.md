# release-wb

Builds the tree that goes into `bensyverson/wb` (the docs a model reads to build a workbench; see [the bootstrap design](../../project/2026-12-08-wb-bootstrap-design.md), "The repo"). The assembly and the binary's build exist; tagging, binaries, `install.sh` and the upload are later leaves.

| File | What |
|---|---|
| `build.sh` | builds the wasm core, then `wb` (release), always in that order, and prints the binary's path. A release `wb` also refuses a core built from other sources (`crates/wb-cli/README.md`, "A core is stamped"), so skipping the first step fails loudly |
| `assemble.sh <out-dir>` | writes into a missing or empty folder: `SKILL.md` (from `guide/SKILL.md`), `guide/` (`start.md`, `places/`, `topics/`, `skeleton/`; not `guide/README.md`, which is for writers), `reference/` (copies of `kit/bench/` LANGUAGE, MODULES, VIEWS, WORKBENCH, VIEW-CODES, BOOK), `README.md` (one paragraph and the agent paragraph) and `VERSION` (the workspace version plus `+<git short hash>`) |

`GUIDE_DIR=<folder>` points the script at another guide (the trial's tests use a stub); `WB_VERSION=<text>` fixes the VERSION.

A part of the guide that does not exist yet is a warning on stderr, not an error. A link written `kit/bench/<FILE>.md` (with any `../` before it) is rewritten to the path from that file's folder to `reference/<FILE>.md`. Links from the references to `project/` or elsewhere in the repo stay as written and the script counts them: the tree is read with no repo behind it.

## Traps

- **A model reading the assembled tree meets a link to `../../project/…` inside a reference** → the copies are never edited here; the count the script prints is the size of that gap. (confirmed 2026-12-08)

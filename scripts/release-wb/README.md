# release-wb

Builds the release of `wb` and the tree that goes into `bensyverson/wb` (the docs a model reads to build a workbench; see [the bootstrap design](../../project/2026-12-08-wb-bootstrap-design.md), "The repo"). Assembly, the four binaries, `install.sh`, the empty page and a gated publish step exist. **Nothing here publishes unless `publish.sh` gets `--publish`** (Ben approves that).

| File | What |
|---|---|
| `build.sh` | builds the wasm core, then `wb` (release) for this machine, always in that order, and prints the binary's path. A release `wb` also refuses a core built from other sources (`crates/wb-cli/README.md`, "A core is stamped"), so skipping the first step fails loudly |
| `build-all.sh <assets-dir>` | the core once, then `wb` for `darwin-arm64`, `darwin-x86_64`, `linux-x86_64`, `linux-arm64` (assets `wb-<os>-<arch>`), then `SHA256SUMS` and `workbench.html` (the page with its documents emptied: `wb bundle` has no form for no files, so the script bundles `guide/skeleton` and replaces the `#wb-docs` JSON with `[]`). Linux is static musl linked with the toolchain's own `rust-lld`, so `rustup target add x86_64-apple-darwin x86_64-unknown-linux-musl aarch64-unknown-linux-musl` is the only setup: no zig, Docker or cross. `WB_TARGETS="<asset> ..."` restricts; a failed target is listed and the exit is 1 |
| `assemble.sh <out-dir>` | writes into a missing or empty folder: `SETUP.md` (from `guide/SETUP.md`: the playbook the README tells an agent to `curl` whole; after its opening paragraph the script adds where every relative path is fetched from, `raw.githubusercontent.com/bensyverson/wb/v<VERSION>/<path>` (`main` for a dev VERSION), and the skeleton's files, since a reader with no clone cannot fetch a folder), `guide/` (`start.md`, `places/`, `topics/`, `skeleton/`; not `guide/README.md`, which is for writers), `reference/` (copies of `kit/bench/` LANGUAGE, MODULES, VIEWS, WORKBENCH, VIEW-CODES, BOOK), `README.md` (one paragraph, the agent paragraph, the install line), `COMMIT` (the HEAD it was run at, from `commit.sh`: `<sha>+dirty` when `git status --porcelain` is not empty, because a binary built dirty and then `git checkout .` would pass for a clean one; `publish.sh --publish` refuses a `+dirty` stage or assets, one from another commit, or a HEAD no remote branch holds; `WB_SRC_REPO` names another checkout to stamp, as the tests do with a fixture repo, since the suite runs in a dirty dev tree), `VERSION` (the workspace version plus `+<git short hash>`; a release sets `WB_VERSION=<x.y.z>`), `install.sh`. No skill and no plugin (bootstrap Fork 2, session 71) |
| `install.sh.in` | the installer template; `assemble.sh` writes it as `install.sh` pinned to VERSION. It maps `uname` to an asset (an x86_64 shell on Apple silicon, i.e. under Rosetta, gets the arm64 build, by `sysctl -n hw.optional.arm64`; the whole body is in `main "$@"` on the last line, so a truncated `curl | sh` runs nothing), downloads `SHA256SUMS` and the asset from `$WB_RELEASE_BASE` (default the GitHub release `v<VERSION>` of bensyverson/wb; `file://` works), refuses a checksum mismatch, installs to `$WB_INSTALL_DIR` (default `~/.local/bin`) and prints how to reach it. `--print-asset` prints the asset and stops |
| `publish.sh --stage <tree> --assets <dir> [--publish]` | a dry run unless `--publish`: it checks the inputs (a clean VERSION with no `+`, all assets, every sum, every asset listed in SHA256SUMS, and the host's `wb --version` equal to `wb <VERSION>`) and prints each command (its commit checks too, as warnings a real run would refuse: `COMMIT` of the stage and the assets, a clean tree, HEAD pushed; the pushed check reads the checkout's local remote-tracking refs and does not fetch, so `git fetch` first if you just pushed): clone bensyverson/wb, replace its tree, commit, tag `v<VERSION>`, push, tag this repo `wb-v<VERSION>` and push it, then `gh release create` with the four binaries, `workbench.html`, `SHA256SUMS` and `install.sh`. `WB_REPO` and `WB_SRC_REPO` redirect it (the tests do) |
| `homebrew.sh <version> [--tap <dir>] [--assets <dir>] [--write \| --publish]` | writes `Formula/wb.rb` in the `bensyverson/tap` checkout (default: `homebrew-tap` beside the *main* checkout, found through `git rev-parse --git-common-dir`, so a worktree finds it) from the release's `SHA256SUMS` (`--assets <dir>`, else `gh release download v<version>`): a formula (no `version` line: Homebrew reads it from the `releases/download/v<version>/` url, and `brew audit --strict` calls an explicit one redundant; a test pins the url to Homebrew's own pattern) that installs the four prebuilt binaries (`brew install bensyverson/tap/wb`; no source build, because `wb` needs the wasm32 Rust target Homebrew's rust lacks). It refuses a sums file missing an asset. A dry run (default) prints the formula and README diff and the tap's git commands and changes nothing; `--write` writes the files and runs no git; `--publish` writes, then `git add`, `commit` (`Adds wb <v>` or `Bumps wb to <v>`) and `push origin main`, refusing a dirty tap or one not on main. For a new formula only it adds the README's install line and table row (once). `WB_REPO` redirects the release repo |

`GUIDE_DIR=<folder>` points `assemble.sh` at another guide (the tests use a stub); `WB_VERSION=<text>` fixes the VERSION.

A part of the guide that does not exist yet is a warning on stderr, not an error. A link written `kit/bench/<FILE>.md` (with any `../` before it) is rewritten to the path from that file's folder to `reference/<FILE>.md`. Links from the references to `project/` or elsewhere in the repo stay as written and the script counts them: the tree is read with no repo behind it.

## Releasing

```
WB_VERSION=0.1.0 scripts/release-wb/assemble.sh <stage>
scripts/release-wb/build-all.sh <assets>
scripts/release-wb/publish.sh --stage <stage> --assets <assets>             # dry run
scripts/release-wb/publish.sh --stage <stage> --assets <assets> --publish   # real: needs Ben's yes
scripts/release-wb/homebrew.sh <x.y.z> --publish                            # after the release exists: the tap's formula
```

The Linux binaries shipped are CI's, so they are the ones proved on Linux: `.github/workflows/release-check.yml` (run by hand only, when cutting a release, never on a push: `gh workflow run release-check.yml -f version=<x.y.z>`) builds each Linux asset on its own architecture (`ubuntu-latest`, `ubuntu-24.04-arm`), installs it with `/bin/sh` (dash) in an empty environment, checks `wb --version` and bundles and checks the guide's skeleton, and uploads `wb-linux-<arch>`. The macOS binaries and `workbench.html` come from `WB_TARGETS="darwin-arm64 darwin-x86_64" build-all.sh <assets>` on a Mac, then `install.sh` from them there (the dry run proof below; `arch -x86_64` runs the Intel one under Rosetta). Put CI's two binaries in `<assets>` (`gh run download <run-id> -D <dir>`; they come without the execute bit, which `install.sh` sets), then rewrite the sums: `(cd <assets> && shasum -a 256 wb-* workbench.html > SHA256SUMS)`. CI and the Mac must build the same commit, the one `publish.sh` tags (HEAD, clean). GitHub's macOS arm64 runners could not be had on 2026-12-08, which is why the Mac builds its own.

The release is a clean `x.y.z` (tag `v<x.y.z>`; a `+hash` VERSION is a dev tree). The docs and the binary pin it together (bootstrap Fork 3). `build-all.sh` takes about 4 minutes cold.

## Dry run proof (2026-12-08; `test/release.test.js` covers the pieces)

Assets from `build-all.sh`, the tree from `WB_VERSION=0.1.0 assemble.sh`, then a fresh shell (`env -i`, minimal PATH, a temp HOME) with the assets folder standing in for the release:

```
$ env -i PATH=/usr/bin:/bin HOME=<temp> WB_RELEASE_BASE=file://<assets> sh stage/install.sh
installed wb 0.1.0 (wb-darwin-arm64) to <temp>/.local/bin/wb
<temp>/.local/bin is not on your PATH. For this shell:  export PATH="<temp>/.local/bin:$PATH"
$ wb --version
wb 0.1.0
core: release (7805482 bytes)
$ cd <copy of stage/guide/skeleton> && wb bundle program.bench --out page.html
wrote page.html (4351835 bytes: core 7805482 bytes, 3 files)
$ wb bench check program.bench
ok program.bench
```

`publish.sh` without `--publish` printed its eleven commands and ran none. The Linux binaries are static ELF (`file`), built and not run here (no Linux host or Docker): run one on Linux before the first release.

## Traps

- **A model reading the assembled tree meets a link to `../../project/…` inside a reference** → the copies are never edited here; the count the script prints is the size of that gap. (confirmed 2026-12-08)
- **A Linux target fails to link with `ld: unknown options: --as-needed`** → macOS's linker was used; link with the toolchain's `rust-lld` through `CARGO_TARGET_<TRIPLE>_LINKER` (`build-all.sh` does). (confirmed 2026-12-08)
- **`publish.sh` dry run says ok but `--publish` refused** → it did not run the commit and pushed checks before (they now warn in the dry run too); a `branch -r --contains` answer is as old as the last `git fetch`. (confirmed 2026-12-08)

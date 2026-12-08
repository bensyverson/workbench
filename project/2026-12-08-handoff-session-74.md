# Handoff: session 74 (2026-12-08)

Start with `job orient`, then this doc. It is current only if nothing was committed after the commit that adds it.

## Headline

**wb is released and installable three ways, and every model builds a workbench from the release alone.** v0.1.0, then v0.1.1 (https://github.com/bensyverson/wb/releases/tag/v0.1.1): `curl … install.sh | sh`, `brew install bensyverson/tap/wb` (prebuilt binaries; tap `8fa738d`), or a source build. The end-to-end trial (arm `e`: an empty folder, network to GitHub only) gave four working epidemic explorers, Sonnet, Haiku, DeepSeek and Qwen 35B, in 1.5 to 4.5 minutes at difficulty 2 ([findings](2026-12-08-e2e-release-trial-findings.md)). Ben passed the page on his M1 Air ([findings](2026-12-08-m1-page-pass-findings.md)). **Next: read the two chapter 2 design takes and converge with Ben; then close v1.**

## What landed (0d70694f..HEAD)

| Commit | What |
|---|---|
| cd864e60, e0bb4762 | `.github/workflows/release-check.yml`: each Linux binary built and proved on its own runner (`ubuntu-latest`, `ubuntu-24.04-arm`), shipped as built; **manual only** (Ben: no CI on push; memory `ci-only-on-release`). GitHub's macOS arm64 runners could not be had, so the Mac builds the macOS assets. `build-all.sh` maps the host to its asset by OS and arch |
| 56cc4db8, 0b00b11d | review fixes (session 73's commits, container `fsXvEW`): the agent's `run` refuses `record`/`shot`/`ask`; `expect audio=` refuses a non-numeric bound; `publish.sh` checks every asset is in the sums and the host binary's version; `assemble.sh` tells SETUP.md's reader where files are fetched from |
| fb7f7bdb | guide-trial arm `e` (`Fi5QTz`) |
| 34f81537 | 0.1.1: `install.sh` works in a sandbox (`mktemp` in the install dir); `expect text=<pub let>`; the build-key golden pins its own kit string |
| 3153d63b | `scripts/release-wb/homebrew.sh` (dry run, `--write`, `--publish`); the limits thought experiment |
| 91f7da80 | the chapter 2 brief, the M1 pass, the limits doc's artifact-host correction |

All reviewed except 34f81537 (small), 3153d63b's `homebrew.sh` (read by the integrator) and the workflow: review them with the next batch.

## Releasing now

`scripts/release-wb/README.md` "Releasing": bump `Cargo.toml`'s version and commit; `gh workflow run release-check.yml -f version=<v>`; on the Mac `WB_TARGETS="darwin-arm64 darwin-x86_64" build-all.sh`, assemble, install-test; download CI's two Linux binaries, rewrite `SHA256SUMS`; `publish.sh` (HEAD must be the commit both built, the tree clean); then `homebrew.sh <v> --write`, `brew audit --strict`, install, test, and commit just `Formula/wb.rb` (the tap has Ben's untracked files, so `--publish` refuses it). Assets kept in `~/wb-release/<v>/`. The Intel macOS binary has never run (no Rosetta here).

## Decisions for Ben to check

- **CI builds Linux; the Mac builds macOS**, since macOS runners were unavailable. Alternative: wait for macOS capacity and build all in CI.
- **The bensyverson/wb repo's template files** (unfilled `AGENTS.md`, `CLAUDE.md`, `project/` from its Nov 24 init) were replaced by the docs tree at v0.1.0; they remain in its history.
- **Notarization**: not done; brew and `curl | sh` do not quarantine. Only a browser download of the binary would be blocked.
- **The gallery is trimmed for v1** (Ben): Lens Bench, fields, FM synth, playground, plus the epidemic explorer as the non-game entry. The others are kept (tag their JS before `r5jDw0` deletes it).

## Next, in order

1. **Chapter 2 converge.** Two takes on [the brief](2026-12-08-chapter-2-brief.md) were running at handoff: `project/2026-12-09-chapter-2-design-fable.md` (Fable high) and `-opus.md` (Opus xhigh). Read both (if a file is missing, the take did not finish: rerun it from the brief), compare, recommend, and take the decision to Ben; then plan chapter 2 in `job` (planning.md).
2. **Close v1**: the Book pane (`cAtiGX`, the half of `AdtNby` that was closed unfiled), the guide teaching the book (`ypfWEI`), the Program picker (`Z6tc9c`), declaring `downloads`/`sample` on a published workbench (`8vGG9N`), the trimmed gallery republished (`yTD4yq`, note), then the JS kit's retirement (`r5jDw0`, unblocked once the gallery is trimmed).
3. **Ben's open choices**: the limits wording for `guide/start.md` and `wb help limits` (the doc proposes ~60 words; the first read is at its gate, about 5 tokens left).
4. Filed this session: `Da2HBw` (pane reads hidden tabs), `DqUeI7` (hit testing and transforms), `eqhES9` (judge degraded runs), `Mv3Gyf` (release hardening: Rosetta, HEAD check, main wrapper), guide gaps from the E2E trial (filed under `16Hu0V`).

## Lessons

- **A leaf closed with a "Left:" note must have that remainder filed** as its own leaf at close: `AdtNby`'s Book pane vanished from the plan that way, and I told Ben the book was built.
- **The Claude.ai artifact host has declared capabilities** (`db`, `room`, `mcp`, `assets`, `dictation`, `tts`, `downloads`, `sample`): a page must declare each it uses (`declare_capabilities`).
- **Hook timing**: about 100 s of `cargo test` per commit; four commits stalled behind it this session.

## Prerelease at wrap-up

`npm run test:prerelease` exit 0 (after 91f7da80): test:kit 5,270 (5,243 pass, 27 skipped, 0 fail); prerelease JS 710 (710 pass); Rust ignored tests 41 pass, 0 fail.

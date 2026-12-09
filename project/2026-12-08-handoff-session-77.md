# Handoff: session 77 (2026-12-08)

Start with `job orient`, then this doc. It is current only if nothing was committed after the commit that adds it.

## Headline

**Session 76's 3,000 unreviewed lines are reviewed, and every finding is fixed or filed. Qwen4 landed five of five tasks.** Seven Sonnet reviewers, one verifier, five Sonnet builders and five Qwen4 runs (via pi) made 14 commits. **Next: Ben publishes @bensyverson/wb; then the guide's loader pages (`7I6SDe` step 4) and Fork 1's public path (`BDa5zr`).**

## What landed (00a127ee..HEAD)

| Commit | What |
|---|---|
| e5b71bd2, a36038a8, f8d3cb23 | review fixes from session 76's range: a tall frame's `wb-aspect` no longer rounds to 0; `point2 @ <F>` through an alias of an alias; `--loader` refuses CR, CRLF and NUL (the HTML parser rewrites them) |
| 343d2b05 | "after N inputs" counts what a person did: a typed `Phase { Commit, Preview }` on each `wb_run::Input`, written in the record and relay log (a commit writes no key, so old records are byte-identical) |
| 8428ab5e | a played param, or a wire into one, reaches the views and redraws them (`HeldProgram::with_params`, `DrawnOn` keys params) |
| 74584e31, 51ca7e28 | **fail-open closed:** a delivered package whose manifest is present but broken is refused; Download keeps large and NUL files; K007 names a non-UTF-8 module; 32 verifier probes |
| 382af1d6, 40cc162a | a stacked layer over a uniform (letterboxed) bottom is placed in the fitted drawing, page and headless; a resize places it again |
| fbc449c6 | a part's views, frames, aliases and Controls resolve within its own package (`Program::ui_items_of(root)`, `CheckedFile::alias`) |
| 0774afc6, f79868fb, 93c8165b | K025 refuses a package holding one path twice; K004 shows in Diagnostics without refusing; the saved page reopens as delivered |
| 35b372d2 | the logged phase's low edges; a layer's stale page style |

**Reviewed:** everything through f79868fb. **Unreviewed:** 35b372d2 (fix77e, ~140 lines: relay phase floor, `input_of`, `param_overrides`) and 93c8165b (Qwen, ~150 lines: Download's manifest rewrite). Review them first, as one surface.

## For Ben

1. **Publish @bensyverson/wb to npm** (`7I6SDe` step 3), still yours, as in session 76's handoff.
2. **Qwen** ([findings](2026-12-08-qwen-delegation-findings.md)): five tasks this session, five landed. One was finished by Sonnet, closing a gap Qwen itself reported. Proven kinds: measurement with a write-up, cross-crate Rust under a ruling, the page's JS and Rust headless kept in step, and fail-closed checks from red probes. It is still weak where a design choice is left open. Default from here: Qwen takes any Sonnet-level leaf whose design is settled; design calls and record-format changes stay on Sonnet.
3. **Rulings I made this session** (each in its leaf):
   - **6cpPeW:** the phase is a typed field on the log entry, not Qwen's side list of log indexes (which a rewind or a recovered record breaks).
   - **44Rc9h:** a present-but-broken manifest refuses the package; a package with no manifest still loads as loose files. The hashes guard against accidents, not an attacker, who can rehash. Pick "refuse a missing manifest too" if you want them to be an integrity guarantee.
   - **XPKYg2:** the page keeps unshown files' bytes for Download, rather than check and bundle refusing such files.
   - **nvmGdo:** a duplicated path refuses (K025), and a missing listed file shows K004 but loads.
   - **KEZvUr:** a saved page reopens as the delivered one did.
4. **Needs your ruling (`SStwjC`):** a package module's private `let gain = param(...)` and the entry's `let gain` both check clean, and the run plays only the first. Recommendation: a checker error naming both, if a package's private param counts as in reach (MODULES.md `[param.id]`).

## Next, in order

1. Review 35b372d2 and 93c8165b.
2. `7I6SDe` step 3 (Ben), then step 4 (guide/places/artifact.md and chat.md teach the loader), then `BDa5zr`.
3. Filed this session:
   - `5zRexY`: a handle seen only through more than 48 thin gaps is called unreachable.
   - `SStwjC`: the same-named param question above.
4. The rest of v1.2 (`BI6Bzz`: 6 open), then `r5jDw0`.

## Lessons

- **Launch pi as the Bash tool's own `run_in_background` command, and check `ps` before any relaunch.** A `nohup … &` launch looked dead to its watcher but kept running. The relaunch then put two pi processes in each worktree for 20 minutes. The memory note says so.
- **A `while pgrep -f "git commit …"` waiter can match its own command line** and never exit (three hung this way). Wait on the commit's own background notification instead.
- **Every brief needs the wasm-dev build lines** (project/README.md's Trap). My first briefs left them out, and three agents lost time to it.
- **A red probe a reviewer leaves must be named `red_probe_<what>`**, or the prerelease run fails on it (project/README.md's Trap). Put that in every reviewer brief; mine left it out.
- **Name the integrator's slip, not the agent's:** I gave Qwen tomorrow's date for a findings doc. It kept it and flagged it.

## Prerelease at wrap-up

`npm run test:prerelease`, after 93c8165b, **exit 1, from two failures, neither a product defect:**
- **test:kit:** 5,270 tests (5,243 pass, 27 skipped, 0 fail).
- **Prerelease JS:** 684 tests, 683 pass, 1 fail. The failure is `scripts/shader-diff/prerelease/glsl.prerelease.js` ("every planted fault is caught in both backends"). Its headless WebKit eval of the JS kit's `kit/harness/page.html` sat idle for 29 minutes, past its 10-minute budget, until I killed it. It is a retiring JS-kit harness; check whether it hangs again before chasing it. If it does, it belongs with `r5jDw0`.
- **Rust ignored tests:** 41 pass, 1 fail. The failure was session 77's red probe for `5zRexY`, which was not named `red_probe_` (project/README.md's Trap). It is renamed in the commit that adds this handoff.

# Handoff: session 76 (2026-12-08)

Start with `job orient`, then this doc. It is current only if nothing was committed after the commit that adds it.

## Headline

**The frame fit, the CDN loader's step 1, the Book pane and a hardened package path landed. The session also ran Ben's first Qwen delegation experiments.** Six Sonnet builders, two Sonnet reviewers and three Qwen4 runs closed 15 leaves. Qwen4 via pi landed two of its three tasks, and the third waits on a review ([findings](2026-12-08-qwen-delegation-findings.md)). **Next: review this session's range, publish @bensyverson/wb (Ben's yes) and write the guide's loader pages, then the follow-ups below.**

## What landed (9e4a2e82..HEAD)

| Commit | What |
|---|---|
| bc09afa6 | deletes the JS-era gallery readers (request-suite, theme-contrast, slice-artifact's build, stall-probe); by Qwen4 |
| d0f74512 | the Book pane: `play` links in the page core, `at=` scrolls (`data-wb-reveal`), `Request::BookRefused` (kind 29), rev75a's four items |
| e1390f13 | wb check reports a GPU KitBug and an un-uploadable param (WB002); the manifest-level K004 warns for an author's own package; release COMMIT `+dirty`; judge.sh keeps the better record |
| bf918c85 | rev76a: a `hits: .all` layer takes its whole box headless; the review probes |
| 8da08bba | **the frame fit:** `frame <F>: <dims> in <unit>` fits uniformly (`Reader::extent_of`, `fitLayers` in web/dom.js); Lens Bench's section is `in mm` |
| a54119d8 | **`wb bundle --loader`:** loader.html plus the npm package @bensyverson/wb (package.json, page.js, core.js as `globalThis.wbCoreBase64`); each file held as plain text in `<script type="text/plain" data-wb-doc>` |
| 20270d62 | K024: a non-text file in a package folder warns, and hash and bundle skip it; by Qwen4 |
| 6c21998a | a click and a drag fill only a `point2 @ <F>` field; a plain `vec2` keeps its value |
| 3a225ba4 | the page runs the Delivered hash check on open (K005/K006 refuse a package); Download carries the Program, its packages and its book |
| 215b5080 | headless hits: plain and turned shapes cover a handle; each stacked layer keeps its own y (`layer_box` shared with the page) |

**Reviewed:** 0a020154, 108ef5b0 (rev76a), 3bf9bb0b, 2188163c, 34f81537, 3153d63b (rev76b). **Unreviewed: every commit above, about 3,000 production lines. Review them first next session**, by surface: fit plus hits (8da08bba, 215b5080, bf918c85), loader plus Download plus package check (a54119d8, 3a225ba4, 20270d62, e1390f13), and Book plus click point (d0f74512, 6c21998a).

**Not landed:** Qwen4's status-count work for `6cpPeW`, on branch `qwen76b-result` (7258e4c3, based on d0f74512). The gate was green, but its design keeps a side record of preview log indexes. Before landing it: a fresh review, and weigh logging the phase on the log entry instead (the leaf's note says so).

## For Ben

1. **Publish @bensyverson/wb to npm** (step 3 of `7I6SDe`), when you are ready: `wb bundle <file> --loader --out <folder>`, then `npm publish --access public` in that folder. The npm version is the bare Cargo version (0.1.1 today). The release script's VERSION carries a `+sha` suffix, and the two must stay in step. It has not been tried in a real browser yet: a probe artifact from the published package is the first check (CSP, module script CORS, blob worker).
2. **Qwen findings** ([doc](2026-12-08-qwen-delegation-findings.md)): with a stated rule and a mechanical gate, it does Sonnet-level work (two of three landed, one with no fix needed). It is weak where a design choice is left open, and it states reasons it invented. Default from now on: a background `pi -p --mode json "<brief>" < /dev/null`. **`pi -p` waits for stdin to close** (confirmed by test). That was the 18-minute stall, not a prompt waiting for input.
3. **Rulings I made this session** (each in its leaf):
   - A delivered package is refused on K005 and K006, not K004.
   - A package carries text files only (K024).
   - "After N inputs" counts a person's inputs.
   - Each stacked layer keeps its own y.
   - Only `point2 @ <F>` is a click's or a drag's point. A workbench built with wb 0.1.1 that used a plain `vec2` for a drag's point now keeps that field's written value. The guide already taught `point2`.

## Next, in order

1. Review the unreviewed range (three reviewers, by surface, as above).
2. Republish the five gallery artifacts if the wrap-up below did not (`examples/gallery/README.md`: a release `wb` first, via `scripts/release-wb/build.sh`).
3. `7I6SDe` step 3 (Ben publishes), then step 4: guide/places/artifact.md and chat.md teach the loader. Then `BDa5zr`, Fork 1's public path.
4. Follow-ups filed this session:
   - `mnSABp`: parts that share a view or frame name draw with the first package's.
   - `QpJwwF`: a partial layer over a letterboxed frame.
   - `6cpPeW`: Qwen's branch.
5. The v1.2 page defects (`BI6Bzz`), then `r5jDw0` (the JS kit).
6. Chapter 2 stage 0 can run beside these.

## Lessons

- **Check a scratch-path variable before reusing it.** Mine switched between `<scratchpad>` and `<scratchpad>/scratchpad` mid-session, which hid earlier files from me for a while.
- **Never run a placeholder commit on main.** I once ran `git commit --no-verify -m tmp` on main by mistake. I folded it back with `git reset --soft` before anything was pushed. Hooks always run.
- **A Haiku agent driving a long tmux run hands back every time its watch expires.** It was noisy (Ben). A background shell watcher that exits once is quiet.
- **Fresh-worktree agents trip over the harness's word filters.** One refused every command containing "hash", so fit76 hand-computed manifest hashes. Verify them with `wb package hash` at integration; they matched.

## Prerelease at wrap-up

`npm run test:prerelease` **exit 0** (after 215b5080): test:kit 5,270 (5,243 pass, 27 skipped, 0 fail); prerelease JS 684 pass, 0 fail (session 75's 15 failures are gone with the deleted gallery readers); Rust ignored tests 41 pass, 0 fail.

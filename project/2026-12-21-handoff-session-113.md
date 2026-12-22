# Handoff, session 113 (2026-12-21)

Commits `0c6fdd6e`, `1de98082`, `aff0c9ae`, `826b3550` and this one, all pushed. Prerelease: `npm run test:prerelease` on `826b3550` **exited 0** in 486 s (js 467, rust 486, doc 26), with other projects building on the machine for part of it. Session 112's run took 1,052 s and failed.

## Start here

Nothing is in flight. In the order I would take them:

1. **`7sW4n5`, before anything makes a real request.** An edit that restarts a run repeats its `Started` write, and the page has no performer half yet. My ruling is in the leaf. Two reviews. It blocks slices 2 and 6 of stage 8a.
2. **`RlpcJ2`, slice 2: ask a model.** The first real call. Its last criterion needs Ben, in a real artifact.
3. **`pQVZNO`, the prerelease suite,** again. It passes in about half the time, and is not yet "a few minutes". The slow tail is now named in the leaf's last note: the 300-frame dish replayed on one core, three times by the JS macOS check (tree) and once by `wb-cli`'s test, where the cost is the wasm engine in a debug `wb` (7 times slower than in release). Two fixes are listed there.
4. **`ApoLVo`**, what is left of rung 4c: the Sonnet leg Ben chose (below; run it while nothing else does), Opus's readback, the speed check, the prism's spread, a marble count, and `check-tracer.js` reporting a timeout as "no surface".
5. `yCjs5e` (`roots` at very different scales; attempt on the local branch `wip/roots-tiny-roots`), `9H3fyr` (rungs 5 and 6), `UJIVsO` (audio on macOS).

## Landed

- **The prerelease suite** (`0c6fdd6e`). About 99% of the six corpus builds' time was the tree interpreter replaying the same logs six times; they now share it (`oracle_memo`). The only thing moved to the release tier: frames 61 to 300 of the dish on the tree engine, in `wb-cli`'s test. The JS macOS check still replays all 300.
- **Fetch, made safe before anything performs one** (`826b3550`, `UK2Wfo`). Two reviews found three critical and five major faults in the first version. Their probes are now tests.
- **Guide and checker friction** (`aff0c9ae`, `5avxOo`). Real bugs among it: `.indexed()` had no GPU form, and a package's example that uses a second package failed in a page.
- **Package notices** (`1de98082`; `uU1Bpx` and `4VVU9L` closed). A blind Sonnet leg, told nothing of licenses, kept the MIT text, the source and "modified: yes" in its page: 128 s, difficulty 2 of 5. One leg, one model.

## Decisions I made, and when to pick the other

| Decision | Instead, if |
|---|---|
| Every replaced run worker recovers, also for a Program that fetches nothing (before, only a timeout did) | a crash should start the Program fresh |
| Where recovery fails, or the editor core restarts, a Program that fetches waits on the card | a possible repeated write is better than a prompt |
| An edit that adds an endpoint waits for *Run anyway*, in every page, though none can call out yet | the card is noise until a page can fetch |
| A write waits up to 10 s for the store to confirm, then fails with the reason | it should go ahead without the values |
| `<T>? = none` is accepted on a builder field, as on a record | the shorter form should be the only one |
| The page's Download does not repeat the lines about skipped links | a skipped link ever hides a license (today that stops the bundle) |

## Ben's rulings at the end of the session

- **`JCiqAm`, closed:** `wb` makes its live calls with the system's `curl`, "fine for now". Incoming connections are the server design's question (`U11m15`). The starting recommendation he agreed with: listen with Rust's standard library, on this machine only by default; choose between a small strict HTTP/1.1 reader and a parsing crate in the design; leave HTTPS to a proxy or tunnel in front.
- **Rung 4c:** no Sonnet leg on the older guide. Instead, one Sonnet 5.6 leg on the current guide, on a quiet machine with a 90-minute limit, to see whether it can finish (`ApoLVo`'s last note).
- Qwen is still on hold.

## Worth knowing

- **No check sees a framed view cut off by its pane.** The `numerals` page's big number was, and `wb preview` passed. Only the screenshot shows it. Not filed as a leaf.
- **Release builds:** the page core first (`cargo build --release --target wasm32-unknown-unknown -p wb-wasm`), then `wb-cli`; `scripts/release-wb/build.sh` does both.
- **A new sweep against the tree interpreter** should use `oracle_memo` and `split` (`crates/bench-export/tests/it/`).
- **A fixer's gaps, named by it:** `rungaveup` in `web/boot.js` has a test on the core's side only; the tolerant comparison of a hidden endpoint has none.
- The `guideline` worktree and the old local branches are still there, untouched.

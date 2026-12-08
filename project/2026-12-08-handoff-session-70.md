# Handoff: session 70 (2026-12-08)

Start with `job orient`, then this doc. It is current only if nothing was committed after the commit that adds it.

## Headline

Session 69's code was reviewed (two real bugs fixed on the spot, five findings fixed after); a release `wb` can no longer embed a stale core, and the page carries the core gzipped (10.2 to 4.2 MB); `wb bench at` answers "what is here"; both trials were read; the book's first half (reader, resolver, `wb check` and `wb bundle` holding a book) and the guide's fixes from the A/B trial landed. **Next big piece: `wb run` (`QhbqGq`), Ben's ruling.**

## What landed (6a25a509..HEAD)

| Commit | What |
|---|---|
| 6a25a509, 7fc50c9e, 008bb405, d9014814 | review of 89605799..2aa66114: Note severity decoded; review probes; A002 tip; a non-wasm core refused, `/<file>` path, release-path sweep wider |
| d3fd7940 | trial tally metrics (tokens, final context, `wb` calls failed/ok; `scripts/guide-trial/metrics.js`), page-only legs' sources recovered, `scripts/book-trial/` |
| 978ac8ed | ties round up everywhere, console dedupe by identity, Diagnostics count without notes, E008/A034 messages |
| cf33b355 | composed replay judges post-rebuild inputs against the build in force (fail-closed; reviewed clean) |
| b9838c9e, e474df30 | the core stamp (`crates/core-stamp.rs`; release `wb` refuses a stale core; `scripts/release-wb/build.sh`); our own gzip in wb-bundle; review: build config in the stamp, every manifest form |
| 9abbdaba, 8e7e9671 | `crates/bench-query`, `wb bench at <file> <place>`, the agent's `at()` and `fix()`; review fixes |
| f2c22e92 | the book, first half: `crates/wb-book`, M001 to M017, `wb check`/`bench check`/`bundle` hold `book/`, `wb show` prints links, `kit/bench/BOOK.md`, Lens Bench Quick Start |
| 8988cbac | the guide from the A/B trial: examples first, the restart trap corrected, sequencer, plots (`topics/plots.md`), trail recipes, A056/A057 tips |

Docs: [book trial findings](2026-12-08-book-trial-findings.md) (decisions in the book design as a marked correction), [A/B guide trial findings](2026-12-08-guide-trial-ab-findings.md) (with a marked correction: the restart trap was false), [position query design](2026-12-08-position-query-design.md).

## Rulings (Ben, this session)

- **`wb run` (`QhbqGq`) is next**, after the book's first half and ahead of the book's page half: it unblocks `wb check --book-run` (no book author could see what a link does), V4YhK9 and jKEgqR. Adopt the book's verb names (`wb_book::link::VERBS`).
- **Workbench vs Vanilla** (`EMGRQ2`, v1.6, blocked by v1.1 and v1.3): near v1's end, measure the Workbench tax with Haiku and Qwen legs, WB against a plain JS/HTML toolkit with examples and a Quick Start; generation first, iteration and composition as separate trials from its pages. The main thread's design notes are in the reply of 2026-12-08 and to go in `x2Wifz`: same pass bar for both arms, time to a first passing page, a cross-cutting change for iteration, compose two delivered toolkits, blind Quick Start judging, one non-founding task, Ben's yes before each Qwen batch.

## Decisions made by the main thread (for Ben to check)

- **Examples first, no JavaScript dream phase** in guide/start.md (`NN5lWK` closed): B's lead was mostly drums, where the dream fixed words before the (false) restart trap emptied arm A's Programs. Confirm with an arm A rerun at n of at least 6 (after `0SxfEW`, the harness leaf).
- **Our own gzip, not `miniz_oxide`**: core 2.96 MB against `gzip -9`'s 2.57 MB.
- **The guide's first-read budget stays 8,100** (first read 7,990 estimated); lower it to 8,000 once nothing pending adds to shell.md.
- **Replay**: what no in-place rebuild changes is refused as logged; the rest is judged as it applies. Gap filed: `LiVGBC`.
- **Console dedupe** keys on file, code and severity (no place), as a multiset.
- **Book trial decisions** (in the design's correction under section 3): `press=` the record field; page names as links' names; `encodeURIComponent`; `#<id>` fence values; a link click is a user gesture.

## Review first

**Unreviewed: f2c22e92 (the book, ~3,500 lines) and the guide commit (guide prose plus two checker tips).** Surfaces: (a) wb-book reader and resolver, including safety by construction (no href for `wb:`, no raw HTML) and the M-codes; (b) the wb-commands adapter (`book_check.rs`, the `Host::lists_folders` addition, M011 only where folders are listed), `wb bundle`'s book role, `wb show` links. book69's TDD was partial (tests not all seen red): a reviewer should probe the resolver hard.

## Next, in order

1. Review f2c22e92 (above).
2. **`QhbqGq` `wb run`**, with `--layouts`; then `wb check --book-run`.
3. The book's second half (`AdtNby`): the Book pane, the `.book` cell (`[wb.page-book]` is exempt in bench-check's coverage test until then), link dispatch (editor core vs run worker), first-visit focus, `Role::Book` in the picker and an abi field, two gallery books in the page (criterion HJc). book69's report lists the API: `wb_book::link::classify`, `Book::new`, `markdown::render_styled(_, Style::BOOK)`, `LINK_ATTR`/`ANCHOR_ATTR`; `wb_commands::book_check` is `pub(crate)` and must move out for the page.
4. `ypfWEI` (the guide teaches the book), then the arm A rerun with `0SxfEW` first.
5. Open small leaves: `9qVy8A` (Program page param sliders), `LiVGBC`, the `wb bench at` leftovers leaf, `8olMPy`, `7vHb3g`, `9IeLWn`.

## Open

- **Prerelease at wrap-up**: see the result appended below.
- **Hook timing**: `cargo test` 64 s per commit under 3 to 5 agents; over the 30 s budget at load.
- **Trap noted**: a wait loop of `pgrep -f "git commit"` matches its own command line and never exits; check the commit's output file instead.

## Prerelease at wrap-up (after 8988cbac)

`npm run test:prerelease`: test:kit 5,270 (5,243 pass, 27 skipped, 0 fail); prerelease JS 709 (708 pass, **1 fail**: `scripts/gpu-parity/prerelease/gpu-parity.prerelease.js` ran `cargo build --release -p wb-cli` over a stale release core, which the new stamp refuses); Rust prerelease-ignored 39 pass, 0 fail. Fixed in the handoff's commit: gpu-parity builds the release core first (and guide-trial's setup.sh points at `scripts/release-wb/build.sh`); the test then passes alone (2 pass). Any other script that builds a release `wb` must build the core first.

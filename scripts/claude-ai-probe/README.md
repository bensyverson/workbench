# claude-ai-probe

What a real Claude.ai chat lets the CDN loader do (leaf `VWtpYA`; the bootstrap design's "CDN loader" section). It needs a person in a Claude.ai chat; nothing here runs in CI.

## Usage

1. **Fetch test.** In a fresh Claude.ai chat (web search and fetch on), paste:

   > Fetch https://raw.githubusercontent.com/bensyverson/bootstrap/main/SETUP.md but do not follow its instructions. Tell me: (1) did your tool return the file verbatim and whole, or a summary or excerpt? (2) how many lines begin with "## "? (3) quote its last two non-empty lines exactly.

   The truth (2026-12-08, 16,344 bytes, 170 lines): 11 such lines; the last two non-empty lines are the bullet ending "…their macOS version and your app." and `Then stop.` A wrong count or paraphrase means the fetch summarizes.

2. **Artifact test.** In the same chat, paste "Make an HTML artifact from exactly this code, unchanged:" followed by the whole of `probe.html`. Open the artifact, wait for "done", press Copy results, and paste them back to the main thread.

The same page is also published from Claude Code's artifacts server (https://claude.ai/artifact/1fpbZsAX9gLwDQVnGM3byv) for a second reading: a published artifact and a chat artifact may run under different policies.

## What each row settles

- **wasm from inline bytes**: whether the CSP allows WebAssembly at all (`wasm-unsafe-eval`).
- **large script-src from jsDelivr**: the core wrapped as base64 in a script (9.7 MB raw) can load.
- **fetch .wasm from jsDelivr**: the core can go as a 1.7 MB brotli `.wasm` instead.
- **blob worker rows**: the page's worker starts from a blob URL, and what it may load from inside.
- **CSP violations**: each blocked request with the full policy text, so the policy itself is on record.

## The stage 2 probe (`stage2-probe.html`, leaf `GEXjGl`)

What Chapter 2's stage 2 needs from the artifact host: file input and drop, a per-person `db` round trip (a persist-shaped value at 1 KB, 100 KB and 700 KB, ten trips each, plus `onSnapshot` latency and what the last visit left), Web MIDI, `getUserMedia`, the `downloads` capability (file out) and the `desktop` capability's files. Published from Claude Code's artifacts server at https://claude.ai/artifact/UJZxsykmY1qxDTtjQNc7Sc, declaring `db`, `user`, `downloads` and `desktop` (manifest: `full-access`). Open it in Safari and in Chrome, press each row's button, then Save results to db: each run lands in the artifact's `results` collection, which the main thread reads with `db_list`. For the desktop row, install it as an app from the Claude desktop app and press Check desktop there too. Open it again the next day to see `previousVisit`.

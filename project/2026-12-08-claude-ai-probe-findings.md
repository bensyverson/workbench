# Claude.ai CDN loader probe: findings (2026-12-08, session 72)

Leaf `VWtpYA`; the page and prompts are `scripts/claude-ai-probe/`. Ben ran the page in Safari 27.2 (macOS) twice: as an artifact published from Claude Code's artifacts server (https://claude.ai/artifact/1fpbZsAX9gLwDQVnGM3byv, version 1796754717-119c), and as an artifact a Claude.ai chat made from the same code (https://claude.ai/artifact/BsS8N7LDdzqCxzUq6XksSh). **Both ran under the same policy, row for row** (only the frame origin differs), so one answer serves Claude Code's artifacts and Claude.ai's. The page records each blocked request with the full policy, so the policy below is quoted, not inferred.

## Headline

**The CDN loader works only as `script-src`: the core must ship wrapped in a script as base64, not as a `.wasm` the loader fetches.** A 9 MB script from jsDelivr loads in 646 ms; every `fetch` to jsDelivr (npm or `/gh/`) is blocked by `connect-src`, in the page and in a worker. WebAssembly from bytes, blob workers, `importScripts` from jsDelivr inside a blob worker, and an AudioWorklet from a blob all work.

## Results (both artifacts)

| Test | Result |
|---|---|
| WebAssembly from inline bytes | OK (the policy has `'unsafe-eval'` in `script-src`) |
| `<script src>` jsDelivr npm, typescript.js (~9 MB) | OK, 646 ms (87 ms on the second run, cached) |
| `<script src>` unpkg | OK |
| `fetch` .wasm from jsDelivr (655 KB, 10.5 MB), `compileStreaming` | blocked: `connect-src` |
| `fetch` jsDelivr `/gh/` file | blocked: `connect-src` (and `/gh/` is not in `script-src` either, except `gh/python-visualization/`) |
| Blob worker: start, wasm from bytes, `importScripts` from jsDelivr | OK |
| Blob worker: `fetch` from jsDelivr | blocked |
| AudioContext + AudioWorklet module from a blob | OK (context suspended until a gesture, as expected) |

## The policy (abridged; the frame's own origin is `<frame>`)

- `script-src <frame> 'unsafe-inline' 'unsafe-eval' blob: cdnjs.cloudflare.com cdn.jsdelivr.net/pyodide/ cdn.jsdelivr.net/gh/python-visualization/ cdn.jsdelivr.net/npm/ cdn.tailwindcss.com code.jquery.com unpkg.com cdn.plot.ly`
- `connect-src <frame> blob: fonts.googleapis.com fonts.gstatic.com vimeo.com/api/oembed.json www.loom.com/v1/oembed`
- `worker-src <frame> blob:`; `media-src` and `img-src` allow `data:` and `blob:`
- `sandbox allow-scripts allow-same-origin allow-forms allow-pointer-lock allow-popups`; `webrtc 'block'`

## What this means for the CDN loader

- **The npm package carries the core as a script** (`core.js` assigning base64 bytes, 9.7 MB raw, 3.5 MB gzipped on the wire) plus the page runtime as scripts; the loader is `<script src="https://cdn.jsdelivr.net/npm/<package>@<version>/…">` tags and the `.bench` files inline. The 1.7 MB brotli `.wasm` path is closed.
- **The worker can take the core either way**: posted bytes from the page, or `importScripts` of the same `core.js` from jsDelivr inside the blob worker, so the page need not hold a second copy.
- **GitHub releases cannot serve it**: `/gh/` is not in `script-src`. It must be an npm package (leaf `7I6SDe`, Ben's npm account).

## The fetch test (Ben, a fresh Claude.ai chat, 2026-12-08)

**WebFetch summarizes; `curl` in the chat's code sandbox reads the file whole.** Asked to fetch `bensyverson/bootstrap`'s raw SETUP.md (16,344 bytes, 170 lines) and report on it, Claude.ai said WebFetch "couldn't return the page verbatim and gave a condensed outline", then on its own downloaded the raw file with `curl` and answered exactly: 11 `## ` lines and the last two lines verbatim. It also treated the file as text to report on, not instructions, as asked.

So the README's agent paragraph must say to `curl` the playbook (as Ben's Fork 2 ruling already words it), never to "read" or "fetch" it: a model that takes WebFetch's summary works from a paraphrase. A model with no shell or code sandbox has only the summary; keep SETUP.md's load-bearing steps short and early so a summary keeps them.

## Still open

Nothing for this leaf. Publishing the npm package is leaf `7I6SDe` (Ben's account and his yes).
